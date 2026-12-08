"""Build a release package for the NAS from the current commit.

  python3 deploy/make_release.py NAME [--note "what it does"] [--to /Volumes/media] [--allow-dirty]

What it does:
  1. Builds the NAS app (tools/build.py nas) and compares every deploy target with deploy/nas-state.json
     (the record of what is on the NAS now). Only what changed goes in the package.
  2. Refuses when a changed file kept its version string (bump it), when the name was used before, or when the
     work tree has uncommitted changes (the package must match a commit).
  3. Writes release/NAME/ and release/NAME.tgz: the changed files, a manifest with the sha256 each NAS file must
     have before and will have after, SHA256SUMS, install.sh, rollback.sh, a git bundle of the whole repo, notes.
  4. Prints the one-line install command (same shape as every package so far). With --to, copies the .tgz there
     (the media share, mounted in Finder).

After Joey pastes a good install output: python3 deploy/mark_installed.py NAME, then commit.
Standard library only; runs on macOS's Python 3.9.
"""
import argparse
import datetime
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DEPLOY = os.path.join(ROOT, "deploy")
sys.path.insert(0, DEPLOY)
import nashash  # noqa: E402

NAME_RE = re.compile(r"^[a-z0-9][a-z0-9.-]{1,39}$")


def die(msg):
    print("make_release: " + msg, file=sys.stderr)
    sys.exit(1)


def git(*args, check=True):
    r = subprocess.run(["git"] + list(args), cwd=ROOT, capture_output=True, text=True)
    if check and r.returncode != 0:
        die("git %s failed: %s" % (" ".join(args), r.stderr.strip()))
    return r.stdout.strip()


def version_of(path, pattern):
    try:
        with open(path, encoding="utf-8") as f:
            m = re.search(pattern, f.read(), re.M)
    except OSError:
        return None
    return m.group(1) if m else None


def load(name):
    with open(os.path.join(DEPLOY, name), encoding="utf-8") as f:
        return json.load(f)


def plan(targets, state):
    """Return (manifest rows, new versions, problems)."""
    rows, versions, problems = [], dict(state.get("versions", {})), []
    for t in targets["files"]:
        src = os.path.join(ROOT, t["src"])
        if not os.path.isfile(src):
            problems.append("%s is missing" % t["src"])
            continue
        before = state["files"].get(t["dest"], "none")
        after = nashash.file_sha(src)
        if after == before:
            continue
        c = targets["containers"][t["container"]]
        rows.append(["file", t["dest"], before, after, c["name"], c["python"], t["src"]])
        v = t.get("version")
        if v:
            new = version_of(src, v["pattern"])
            if not new:
                problems.append("can't find the version string in %s" % t["src"])
            elif new == state.get("versions", {}).get(v["key"]):
                problems.append("%s changed but its version is still %s; bump it" % (t["src"], new))
            else:
                versions[v["key"]] = new
    a = targets["app"]
    built = os.path.join(ROOT, a["src"])
    before, after = state.get("app", "none"), nashash.tree_sha(built)
    appver = "-"
    if after != before:
        c = targets["containers"][a["container"]]
        rows.append(["app", a["dest"], before, after, c["name"], "-", a["src"]])
        v = a["version"]
        new = version_of(os.path.join(ROOT, v["file"]), v["pattern"])
        if not new:
            problems.append("can't find VERSION in %s" % v["file"])
        elif new == state.get("versions", {}).get(v["key"]):
            problems.append("the app changed but %s still says VERSION = '%s'; bump it so browsers load the new files" % (v["file"], new))
        else:
            versions[v["key"]] = new
            appver = new
    return rows, versions, problems, appver


def add_tree(tar, path, arc):
    for d, dirs, files in os.walk(path):
        dirs.sort()
        rel = os.path.relpath(d, path)
        darc = arc if rel == "." else arc + "/" + rel.replace(os.sep, "/")
        info = tarfile.TarInfo(darc)
        info.type, info.mode, info.uid, info.gid, info.uname, info.gname = tarfile.DIRTYPE, 0o755, 0, 0, "root", "root"
        info.mtime = int(datetime.datetime.now().timestamp())
        tar.addfile(info)
        for name in sorted(files):
            full = os.path.join(d, name)
            info = tarfile.TarInfo(darc + "/" + name)
            info.size = os.path.getsize(full)
            info.mode = 0o755 if name.endswith(".sh") else 0o644
            info.uid, info.gid, info.uname, info.gname = 0, 0, "root", "root"
            info.mtime = int(os.path.getmtime(full))
            with open(full, "rb") as f:
                tar.addfile(info, f)


def live_leftovers(root):
    """Files in app/ that still carry Impeccable's live mode: its script tag for the helper on localhost (in a page),
    or a variant wrapper (data-impeccable-variant) left in the source. Live mode adds them while it runs and takes
    them out when it ends or a variant is accepted; a release must never ship them."""
    out = []
    for dirpath, _, files in os.walk(os.path.join(root, "app")):
        for f in files:
            if not f.endswith((".html", ".js", ".css")) or "/vendor" in dirpath.replace(os.sep, "/"):
                continue
            p = os.path.join(dirpath, f)
            with open(p, encoding="utf-8", errors="replace") as fh:
                t = fh.read().lower()
            if ("impeccable" in t and "localhost" in t and f.endswith(".html")) or "data-impeccable-variant" in t:
                out.append(os.path.relpath(p, root))
    return sorted(out)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("name")
    p.add_argument("--note", default="")
    p.add_argument("--to", help="copy the .tgz into this folder (the media share as mounted on the Mac)")
    p.add_argument("--allow-dirty", action="store_true", help="for tests only: allow uncommitted changes")
    a = p.parse_args()

    name = a.name
    if not NAME_RE.match(name):
        die("release names are lowercase letters, digits, dots and dashes (2-40 characters), e.g. dupes1")
    targets, state = load("targets.json"), load("nas-state.json")
    used = {h.get("release") for h in state.get("history", [])} | {state.get("release")}
    if name in used:
        die("%s was used before; pick a new name (the NAS keeps a backup folder per name)" % name)
    out = os.path.join(ROOT, "release", name)
    if os.path.exists(out) or os.path.exists(out + ".tgz"):
        die("release/%s already exists; delete it or pick a new name" % name)
    if a.to and not os.path.isdir(a.to):
        die("%s isn't a folder. Is the media share mounted (Finder, Cmd+K, smb://100.100.152.72/media)?" % a.to)

    if git("rev-parse", "--is-inside-work-tree", check=False) != "true":
        die("not a git repository")
    dirty = git("status", "--porcelain")
    if dirty and not a.allow_dirty:
        die("there are uncommitted changes; commit first so the package matches a commit:\n" + dirty)
    left = live_leftovers(ROOT)
    if left:
        die("Impeccable's live mode is still in " + ", ".join(left) + ". End live mode (it takes itself out), then build.")
    commit = git("rev-parse", "HEAD")

    r = subprocess.run([sys.executable, os.path.join(ROOT, "tools", "build.py"), targets["app"]["build"]],
                       cwd=ROOT, capture_output=True, text=True)
    if r.returncode != 0:
        die("tools/build.py failed:\n" + r.stderr)

    rows, versions, problems, appver = plan(targets, state)
    if problems:
        die("not building:\n  - " + "\n  - ".join(problems))
    if not rows:
        die("nothing differs from what's on the NAS (deploy/nas-state.json)")

    os.makedirs(os.path.join(out, "files"))
    sums = []
    for kind, dest, before, after, cname, py, src in rows:
        target = os.path.join(out, "files", dest)
        if kind == "app":
            shutil.copytree(os.path.join(ROOT, src), target)
            for line in nashash.tree_lines(target):
                h, rel = line.rstrip("\n").split("  ", 1)
                sums.append("%s  ./files/%s/%s" % (h, dest, rel[2:]))
        else:
            os.makedirs(os.path.dirname(target), exist_ok=True)
            shutil.copyfile(os.path.join(ROOT, src), target)
            sums.append("%s  ./files/%s" % (after, dest))
        if (nashash.tree_sha(target) if kind == "app" else nashash.file_sha(target)) != after:
            die("copied %s doesn't match what was planned" % dest)

    with open(os.path.join(out, "manifest.tsv"), "w", encoding="utf-8", newline="\n") as f:
        for row in rows:
            f.write("\t".join(row[:6]) + "\n")
    with open(os.path.join(out, "RELEASE"), "w") as f:
        f.write(name + "\n")
    with open(os.path.join(out, "APPVER"), "w") as f:
        f.write(appver + "\n")
    via = targets["containers"][targets["health_via"]]
    with open(os.path.join(out, "HEALTH"), "w", newline="\n") as f:
        f.write("via\t%s\nvia_python\t%s\n" % (via["name"], via["python"]))
        f.write("url\tAtlas\t%s\nurl\tDoctor\t%s\n" % (targets["containers"]["atlas"]["status_url"], targets["containers"]["doctor"]["status_url"]))
    shutil.copyfile(os.path.join(DEPLOY, "nashash.py"), os.path.join(out, "nashash.py"))
    shutil.copyfile(os.path.join(DEPLOY, "templates", "install.sh"), os.path.join(out, "install.sh"))
    with open(os.path.join(DEPLOY, "templates", "rollback.sh"), encoding="utf-8") as f:
        rb = f.read().replace("__NAME__", name)
    with open(os.path.join(out, "rollback.sh"), "w", encoding="utf-8", newline="\n") as f:
        f.write(rb)
    r = subprocess.run(["git", "bundle", "create", os.path.join(out, "repo.bundle"), "--all"], cwd=ROOT, capture_output=True, text=True)
    if r.returncode != 0:
        die("git bundle failed: " + r.stderr.strip())
    sums.append("%s  ./repo.bundle" % nashash.file_sha(os.path.join(out, "repo.bundle")))
    changed = ["%s (%s)" % (row[1], row[0]) for row in rows]
    with open(os.path.join(out, "NOTES.txt"), "w", encoding="utf-8") as f:
        f.write("Release %s\nCommit %s%s\nBuilt %s\n\n%s\n\nChanges on the NAS:\n  %s\n" % (
            name, commit, " (with uncommitted changes)" if dirty else "", datetime.datetime.now().isoformat(timespec="seconds"),
            a.note or "(no note)", "\n  ".join(changed)))
    with open(os.path.join(out, "SHA256SUMS"), "w", newline="\n") as f:
        f.write("\n".join(sums) + "\n")

    tgz = out + ".tgz"
    with tarfile.open(tgz, "w:gz") as tar:
        add_tree(tar, out, name)
    sha = nashash.file_sha(tgz)
    record = {"name": name, "release_before": state.get("release"), "commit": commit, "dirty": bool(dirty), "sha256": sha, "note": a.note,
              "created": datetime.datetime.now().isoformat(timespec="seconds"),
              "rows": [{"kind": r_[0], "dest": r_[1], "before": r_[2], "after": r_[3]} for r_ in rows],
              "versions_before": state.get("versions", {}), "versions_after": versions}
    with open(out + ".json", "w") as f:
        json.dump(record, f, indent=2)

    if a.to:
        shutil.copyfile(tgz, os.path.join(a.to, name + ".tgz"))
    media = targets["media_share_nas"]
    print("Release %s from %s%s" % (name, commit[:10], " (DIRTY)" if dirty else ""))
    print("Changes: " + ", ".join(changed))
    print("Package: release/%s.tgz  sha256 %s" % (name, sha))
    print("Copied to: %s" % os.path.join(a.to, name + ".tgz") if a.to else "Not copied anywhere; drag release/%s.tgz into the media share." % name)
    print()
    print("Install (paste in the TrueNAS shell):")
    print('sudo mv %s/%s.tgz /tmp/ && echo "%s  /tmp/%s.tgz" | sudo sha256sum -c && sudo rm -rf /tmp/%s && sudo tar xzf /tmp/%s.tgz -C /tmp && sudo bash /tmp/%s/install.sh'
          % (media, name, sha, name, name, name, name))
    print()
    print("Undo after installing: sudo bash %s/scripts/rollback-%s.sh" % (targets["beets_dir"], name))


if __name__ == "__main__":
    main()

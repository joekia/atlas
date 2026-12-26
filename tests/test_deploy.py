"""End-to-end test of the deploy tools on a fake NAS (no real NAS, no real docker).

  python3 tests/test_deploy.py

Copies the working tree to a temp folder, makes it a git repo, builds a fake NAS from it (beets scripts + the
Atlas app), then: release, install, reinstall refused, record, rollback (byte-identical), and the refusals that
must leave the NAS untouched (wrong base, parse failure, tampered package, rollback over a later change) and the
ones make_release must refuse (reused name, nothing changed, version not bumped, uncommitted changes).
Uses the fake docker in tests/fake and a tiny HTTP server standing in for Atlas and Doctor. Runs on macOS too.
"""
import http.server
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import threading

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "deploy"))
import nashash  # noqa: E402

PASSED, FAILED = [], []


def check(name, cond, detail=""):
    (PASSED if cond else FAILED).append(name)
    print(("  ok   " if cond else "  FAIL ") + name + ("" if cond or not detail else "\n         " + str(detail)[-1500:]))


def run(args, cwd, env=None, inp=None):
    r = subprocess.run(args, cwd=cwd, env=env, capture_output=True, text=True, input=inp)
    return r.returncode, r.stdout + r.stderr


class Fake(http.server.BaseHTTPRequestHandler):
    doctor_version = "?"
    app_version = "?"

    def do_GET(self):
        if self.path.endswith("/api/status"):
            body, ctype = json.dumps({"version": "0.6.7"}), "application/json"
        elif self.path.endswith("/doctor/api/state"):
            body, ctype = json.dumps({"version": Fake.doctor_version}), "application/json"
        else:
            body, ctype = '<script src="js/real.js?v=%s"></script>' % Fake.app_version, "text/html"
        data = body.encode()
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def log_message(self, *a):
        pass


def snapshot(beets, targets):
    out = {t["dest"]: nashash.file_sha(os.path.join(beets, t["dest"])) for t in targets["files"]}
    out[targets["app"]["dest"]] = nashash.tree_sha(os.path.join(beets, targets["app"]["dest"]))
    return out


def main():
    work = tempfile.mkdtemp(prefix="atlas-deploy-test-")
    try:
        return body(work)
    finally:
        shutil.rmtree(work, ignore_errors=True)


def body(work):
    repo = os.path.join(work, "repo")
    shutil.copytree(ROOT, repo, ignore=shutil.ignore_patterns(".git", "release", "dist-*", "__pycache__", "node_modules"))
    srv = http.server.HTTPServer(("127.0.0.1", 0), Fake)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    port = srv.server_address[1]

    g = lambda *a: run(["git"] + list(a), repo)
    g("init", "-q", "-b", "main")
    g("config", "user.email", "test@example.invalid")
    g("config", "user.name", "test")

    tpath = os.path.join(repo, "deploy", "targets.json")
    targets = json.load(open(tpath))
    targets["containers"]["atlas"]["status_url"] = "http://127.0.0.1:%d/api/status" % port
    targets["containers"]["doctor"]["status_url"] = "http://127.0.0.1:%d/doctor/api/state" % port
    json.dump(targets, open(tpath, "w"), indent=2)

    rc, out = run([sys.executable, "tools/build.py", "nas"], repo)
    check("app builds", rc == 0, out)
    beets = os.path.join(work, "nas", "beets")
    os.makedirs(os.path.join(beets, "scripts"))
    os.makedirs(os.path.join(beets, "atlas"))
    for t in targets["files"]:
        os.makedirs(os.path.dirname(os.path.join(beets, t["dest"])), exist_ok=True)
        shutil.copyfile(os.path.join(repo, t["src"]), os.path.join(beets, t["dest"]))
    shutil.copytree(os.path.join(repo, "dist-nas"), os.path.join(beets, targets["app"]["dest"]))

    def ver(src, pattern):
        return re.search(pattern, open(os.path.join(repo, src)).read(), re.M).group(1)
    versions = {t["version"]["key"]: ver(t["src"], t["version"]["pattern"]) for t in targets["files"] if t.get("version")}
    av = targets["app"]["version"]
    versions[av["key"]] = ver(av["file"], av["pattern"])
    state = {"release": "base", "installed": "2026-01-01", "versions": versions,
             "files": {t["dest"]: nashash.file_sha(os.path.join(repo, t["src"])) for t in targets["files"]},
             "app": nashash.tree_sha(os.path.join(repo, "dist-nas")), "history": [{"release": "contact1"}]}
    json.dump(state, open(os.path.join(repo, "deploy", "nas-state.json"), "w"), indent=2)
    with open(os.path.join(repo, ".gitignore"), "a") as f:
        f.write("\n")
    g("add", "-A")
    g("commit", "-q", "-m", "base")
    base = snapshot(beets, targets)
    base_bytes = {k: open(os.path.join(beets, k), "rb").read() for k in base if k.endswith((".py", ".dat"))}

    mr = lambda *a: run([sys.executable, "deploy/make_release.py"] + list(a), repo)
    rc, out = mr("rel1")
    check("refuses a release when nothing changed", rc != 0 and "nothing differs" in out, out)

    def edit(path, old, new):
        p = os.path.join(repo, path)
        s = open(p).read()
        assert old in s, (path, old)
        open(p, "w").write(s.replace(old, new, 1))

    inbox_ver = versions["inbox"]
    edit("doctor/doctor_inbox.py", 'INBOX_VERSION = "%s"' % inbox_ver, 'INBOX_VERSION = "%s"\nTEST_MARK = 1' % inbox_ver)
    g("commit", "-qam", "change without bump")
    rc, out = mr("rel1")
    check("refuses a changed file whose version wasn't bumped", rc != 0 and "bump it" in out, out)
    edit("doctor/doctor_inbox.py", 'INBOX_VERSION = "%s"' % inbox_ver, 'INBOX_VERSION = "%s-test"' % inbox_ver)
    edit("app/js/doctor.js", "'use strict';", "'use strict';\n/* test change */")
    g("commit", "-qam", "app change without bump")
    rc, out = mr("rel1")
    check("refuses an app change without a VERSION bump", rc != 0 and "VERSION" in out, out)
    edit("tools/build.py", "VERSION = '%s'" % versions["atlas_app"], "VERSION = '%s-test'" % versions["atlas_app"])
    # A data file, which is no Python and no text.
    open(os.path.join(repo, "server", "atlas_readings.dat"), "ab").write(b"\xff\x00\xfe")
    open(os.path.join(repo, "scratch.txt"), "w").write("x")
    rc, out = mr("rel1")
    check("refuses uncommitted changes", rc != 0 and "uncommitted" in out, out)
    os.remove(os.path.join(repo, "scratch.txt"))
    g("commit", "-qam", "bump app")
    rc, out = mr("contact1")
    check("refuses a name used before", rc != 0 and "used before" in out, out)
    media = os.path.join(work, "media")
    os.makedirs(media)
    rc, out = mr("rel1", "--note", "test release", "--to", media)
    check("builds rel1", rc == 0 and os.path.isfile(os.path.join(media, "rel1.tgz")), out)
    m = re.search(r'echo "([0-9a-f]{64})  /tmp/rel1.tgz" \| sudo sha256sum -c', out)
    check("prints the install command with the package sha256",
          bool(m) and m.group(1) == nashash.file_sha(os.path.join(media, "rel1.tgz")), out)
    check("install command has no '#'", "#" not in out.split("Install (paste in the TrueNAS shell):")[1], out)
    rec = json.load(open(os.path.join(repo, "release", "rel1.json")))
    check("release holds exactly the three changes", sorted(r["dest"] for r in rec["rows"]) == ["atlas/app6", "scripts/atlas_readings.dat", "scripts/doctor_inbox.py"], rec["rows"])

    def extract(tgz):
        tmp = os.path.join(work, "tmp")
        shutil.rmtree(tmp, ignore_errors=True)
        os.makedirs(tmp)
        with tarfile.open(tgz) as t:
            names = t.getnames()
            if hasattr(tarfile, "data_filter"):
                t.extractall(tmp, filter="data")
            else:
                t.extractall(tmp)
        return os.path.join(tmp, "rel1"), names
    pkg, names = extract(os.path.join(media, "rel1.tgz"))
    check("package unpacks into rel1/", all(n == "rel1" or n.startswith("rel1/") for n in names), names[:5])
    check("package files are owned by root", all(i.uid == 0 for i in tarfile.open(os.path.join(media, "rel1.tgz")).getmembers()))

    fake = os.path.join(ROOT, "tests", "fake")
    env = dict(os.environ, STEP_BEETS=beets, STEP_ALLOW_NONROOT="1", STEP_HEALTH_TRIES="3", STEP_PY3=sys.executable,
               FAKE_LOG=os.path.join(work, "docker.log"), PATH=fake + os.pathsep + os.environ["PATH"])
    Fake.doctor_version, Fake.app_version = "2.9", versions["atlas_app"] + "-test"

    def install(extra=None, pkgdir=None):
        e = dict(env, **(extra or {}))
        return run(["bash", os.path.join(pkgdir or pkg, "install.sh")], work, e)

    def rollback(extra=None):
        return run(["bash", os.path.join(beets, "scripts", "rollback-rel1.sh")], work, dict(env, **(extra or {})))

    def unchanged():
        return snapshot(beets, targets) == base and not os.path.exists(os.path.join(beets, "backups", "rel1"))

    rc, out = install({"FAKE_PARSE_FAIL": "1"})
    check("parse failure stops with nothing changed", rc != 0 and "couldn't read" in out and unchanged(), out)
    rc, out = install({"FAKE_RUNNING": "ix-navidrome-atlas-1"})
    check("a stopped container stops it with nothing changed", rc != 0 and "isn't running" in out and unchanged(), out)
    p = os.path.join(beets, "scripts", "doctor_inbox.py")
    open(p, "ab").write(b"\n")
    rc, out = install()
    check("wrong base stops it with nothing changed", rc != 0 and "isn't the version" in out
          and not os.path.exists(os.path.join(beets, "backups", "rel1")), out)
    open(p, "wb").write(base_bytes["scripts/doctor_inbox.py"])
    tampered = os.path.join(pkg, "files", "scripts", "doctor_inbox.py")
    good = open(tampered, "rb").read()
    open(tampered, "ab").write(b"\n")
    rc, out = install()
    check("tampered package stops it with nothing changed", rc != 0 and "checksums" in out and unchanged(), out)
    open(tampered, "wb").write(good)

    rc, out = install()
    after = snapshot(beets, targets)
    want = dict(base)
    for r in rec["rows"]:
        want[r["dest"]] = r["after"]
    check("install succeeds", rc == 0 and "Done: rel1" in out, out)
    check("NAS files are the new ones", after == want, (after, want))
    check("backup kept", os.path.isfile(os.path.join(beets, "backups", "rel1", "files", "scripts", "doctor_inbox.py")))
    check("rollback script saved", os.path.isfile(os.path.join(beets, "scripts", "rollback-rel1.sh")))
    check("repo bundle saved", os.path.isfile(os.path.join(beets, "repo-backups", "rel1.bundle")))
    rc2, out2 = run(["git", "bundle", "verify", os.path.join(beets, "repo-backups", "rel1.bundle")], repo)
    check("repo bundle is a valid git bundle", rc2 == 0, out2)
    log = open(env["FAKE_LOG"]).read()
    check("restarted Doctor and Atlas", "ix-navidrome-doctor-1" in log and "ix-navidrome-atlas-1" in log, log)
    check("reports both versions and the new app", "Doctor: 2.9" in out and "Atlas: 0.6.7" in out
          and "Atlas app: %s" % Fake.app_version in out, out)
    check("no staging folder left", not any(n.startswith(".stage") for n in os.listdir(os.path.join(beets, "scripts"))))

    rc, out = install()
    check("reinstall refused, nothing changed", rc == 0 and "already installed" in out and snapshot(beets, targets) == after, out)

    rc, out = run([sys.executable, "deploy/mark_installed.py", "rel1"], repo)
    st = json.load(open(os.path.join(repo, "deploy", "nas-state.json")))
    check("mark_installed records the new state", rc == 0 and st["release"] == "rel1" and st["files"]["scripts/doctor_inbox.py"] == want["scripts/doctor_inbox.py"]
          and st["app"] == want["atlas/app6"] and st["versions"]["inbox"] == inbox_ver + "-test", out)
    rc, out = mr("rel1")
    check("refuses to reuse rel1 after it's recorded", rc != 0, out)

    open(p, "ab").write(b"\n")
    rc, out = rollback()
    check("rollback refused after a later change, nothing changed", rc != 0 and "changed since" in out
          and os.path.isdir(os.path.join(beets, "backups", "rel1")), out)
    open(p, "wb").write(open(os.path.join(pkg, "files", "scripts", "doctor_inbox.py"), "rb").read())

    rc, out = rollback()
    check("rollback succeeds", rc == 0 and "Rolled back rel1" in out, out)
    check("rollback is byte-identical", snapshot(beets, targets) == base
          and open(p, "rb").read() == base_bytes["scripts/doctor_inbox.py"], snapshot(beets, targets))
    check("backup folder kept as rolled-back", any(n.startswith("rel1.rolled-back-") for n in os.listdir(os.path.join(beets, "backups"))))
    rc, out = run([sys.executable, "deploy/mark_installed.py", "rel1", "--rolled-back"], repo)
    st = json.load(open(os.path.join(repo, "deploy", "nas-state.json")))
    check("mark_installed --rolled-back restores the record", rc == 0 and st["release"] == "base"
          and st["files"] == state["files"] and st["app"] == state["app"] and st["versions"] == versions, out)

    rc, out = run([sys.executable, "deploy/fingerprint.py"], repo)
    cmd = out.strip()
    check("fingerprint command is read-only and has no '#'", rc == 0 and "#" not in cmd and " rm " not in cmd and " mv " not in cmd, cmd)
    if shutil.which("sha256sum"):
        inner = cmd[len("sudo bash -c '"):-1].replace(targets["beets_dir"], beets)
        rc, fp = run(["bash", "-c", inner], work)
        rc2, out2 = run([sys.executable, "deploy/fingerprint.py", "--compare"], repo, inp=fp)
        check("fingerprint of the fake NAS matches the record", rc == 0 and rc2 == 0, fp + out2)
    else:
        print("  skip fingerprint shell check (no sha256sum on this machine; it runs on the NAS)")

    srv.shutdown()
    print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
    return 1 if FAILED else 0


if __name__ == "__main__":
    sys.exit(main())

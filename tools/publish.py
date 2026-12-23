#!/usr/bin/env python3
"""Publishes the newest commit as an update for the installed app. Runs on the NAS, which holds the key.

    tools/publish.py --try            makes and signs it in a folder, and sends nothing
    tools/publish.py                  makes it and sends it to GitHub: the app has it seconds later
    tools/publish.py --title "..."    says what changed, where the commit's own first line would not do

GitHub's main must hold the same commit first: what the app shows is what is on GitHub. tools/mirror.py sees to
that, and this has it do a pass before anything else. The update goes on a branch of its own, `updates`: update.json, signed, and each page file under the name of what is in it. The app
checks all of it (engine/src/updates.rs).

When the Rust side has changed, a new app has to be built first, and the pages that go with it wait for it. Joey builds
it on the Mac (Dec 22, 2026: "go back to building local until we start spacing out development"), with the line this
prints. With --github, GitHub's Mac is asked for it instead (tools/github/mac-app.yml): this then waits for it, checks
it and publishes it too.

The key is ~/.config/atlas-desktop-client/update-key.pem. It is nowhere else. Without it no installed app takes
another update, and a new one has to be installed by hand (tools/package-mac.sh).
"""
import argparse, hashlib, importlib.util, io, json, os, plistlib, subprocess, sys, tempfile, time, zipfile

ROOT = os.path.realpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
HOME = os.path.expanduser("~")
COPY = os.path.join(HOME, "atlas-github")
KEY = os.path.join(HOME, ".config/atlas-desktop-client/update-key.pem")
FEED = os.path.join(HOME, ".cache/atlas-desktop-client/feed")
WHO = ["-c", "user.name=ATLAS updates", "-c", "user.email=updates@atlas.invalid"]

spec = importlib.util.spec_from_file_location("native_id", os.path.join(ROOT, "tools/native-id.py"))
native = importlib.util.module_from_spec(spec)
spec.loader.exec_module(native)


def stop(why):
    sys.exit(f"publish: {why}")


def run(*what, given=None, fails=False):
    done = subprocess.run(what, input=given, capture_output=True)
    if done.returncode and not fails:
        stop(f"{' '.join(what[:6])} ... failed: {done.stderr.decode().strip()}")
    return done.stdout if not done.returncode else None


def here(*what, **more):
    return run("git", "-c", f"safe.directory={ROOT}", "-C", ROOT, *what, **more)


def copy(*what, **more):
    return run("git", "-C", COPY, *what, **more)


def feed(*what, **more):
    return run("git", "-C", FEED, *what, **more)


def sum_of(held):
    return hashlib.sha256(held).hexdigest()


def sign(words):
    """The signature, checked with the public half that is in the app."""
    if os.stat(KEY).st_mode & 0o077:
        stop(f"others can read {KEY}. Make it yours alone: chmod 600")
    with tempfile.TemporaryDirectory() as work:
        said, signed, public = (os.path.join(work, name) for name in ("said", "signed", "public"))
        with open(said, "wb") as file:
            file.write(words)
        run("openssl", "pkeyutl", "-sign", "-rawin", "-inkey", KEY, "-in", said, "-out", signed)
        # An Ed25519 public key as openssl reads it: twelve fixed bytes, then the key.
        with open(public, "wb") as file:
            file.write(bytes.fromhex("302a300506032b6570032100" + here("show", "HEAD:app/update-key.pub").decode().strip()))
        run("openssl", "pkeyutl", "-verify", "-rawin", "-pubin", "-keyform", "DER", "-inkey", public, "-in", said, "-sigfile", signed)
        with open(signed, "rb") as file:
            return file.read().hex()


def last_update():
    held = feed("show", "origin/updates:update.json", fails=True)
    return json.loads(json.loads(held)["update"]) if held else None


def built(name):
    """The app GitHub built with this Rust side, once it is there. It is looked through before it is signed."""
    feed("fetch", "-q", "--depth=1", "origin", "+refs/heads/mac-build:refs/remotes/origin/mac-build", fails=True)
    about = feed("show", "origin/mac-build:build.json", fails=True)
    if not about:
        return None
    about = json.loads(about)
    path = f"ATLAS-{name}.zip"
    if about.get("native") != name or about.get("path") != path:
        return None
    held = feed("show", f"origin/mac-build:{path}")
    with zipfile.ZipFile(io.BytesIO(held)) as pack:
        names = pack.namelist()
        if any(not one.startswith("ATLAS.app/") or ".." in one.split("/") for one in names):
            stop(f"{path} holds something beside ATLAS.app")
        if any(one.external_attr >> 16 & 0o170000 == 0o120000 for one in pack.infolist()):
            stop(f"{path} holds a link")
        info = plistlib.loads(pack.read("ATLAS.app/Contents/Info.plist"))
        program = pack.read("ATLAS.app/Contents/MacOS/ATLAS")
    version = json.loads(here("show", "HEAD:app/tauri.conf.json"))["version"]
    if (info["CFBundleIdentifier"], info["CFBundleShortVersionString"]) != ("local.atlas.desktop", version):
        stop(f"{path} is {info['CFBundleIdentifier']} {info['CFBundleShortVersionString']}, not version {version} of this app")
    # A 64-bit program for Apple's chips, with this Rust side's name in it.
    if program[:8] != bytes.fromhex("cffaedfe0c000001") or name.encode() not in program:
        stop(f"the program in {path} was not built from this Rust side")
    return {"branch": "mac-build", "path": path, "sha256": sum_of(held)}


def make(commit, title, before, mac):
    names = here("ls-tree", "-r", "--name-only", "-z", commit, "--", "app/ui").decode().split("\0")
    pages = {name.removeprefix("app/ui/"): here("show", f"{commit}:{name}") for name in names if name and not os.path.basename(name).startswith(".")}
    update = {
        "app": "local.atlas.desktop", "format": 1, "number": before["number"] + 1 if before else 1,
        "made": time.strftime("%Y-%m-%dT%H:%M:%S%z")[:-2] + ":" + time.strftime("%z")[-2:],
        "commit": commit[:7], "title": title, "native": native.native_id(commit),
        "pages": {name: sum_of(held) for name, held in sorted(pages.items())}, "mac": mac,
    }
    words = json.dumps(update, ensure_ascii=False)
    return update, json.dumps({"update": words, "signature": sign(words.encode())}, ensure_ascii=False).encode(), pages


def put(folder, envelope, pages, keep):
    files = os.path.join(folder, "files")
    os.makedirs(files, exist_ok=True)
    wanted = {sum_of(held): held for held in pages.values()}
    for name in set(os.listdir(files)) - set(wanted) - keep:
        os.remove(os.path.join(files, name))
    for name, held in [*((os.path.join("files", name), held) for name, held in wanted.items()), ("update.json", envelope)]:
        with open(os.path.join(folder, name), "wb") as file:
            file.write(held)


def main():
    asked = argparse.ArgumentParser()
    asked.add_argument("--try", dest="only_try", metavar="FOLDER", nargs="?", const=os.path.join(HOME, ".cache/atlas-desktop-client/feed-try"))
    asked.add_argument("--title")
    asked.add_argument("--github", action="store_true", help="have GitHub's Mac build the app, and wait for it")
    asked = asked.parse_args()
    commit = here("rev-parse", "HEAD").decode().strip()
    title = asked.title or here("log", "-1", "--format=%s", "--", "app", "engine/src").decode().strip()
    if asked.only_try:
        update, envelope, pages = make(commit, title, None, None)
        put(asked.only_try, envelope, pages, set())
        with open(os.path.join(asked.only_try, "key.pub"), "wb") as file:
            file.write(here("show", f"{commit}:app/update-key.pub"))
        print(f"publish: {len(pages)} page files for the Rust side {update['native']}, signed, in {asked.only_try}. Nothing was sent.")
        return

    run(sys.executable, "-B", os.path.join(ROOT, "tools/mirror.py"))
    copy("fetch", "-q", "origin")
    if copy("rev-parse", "origin/main:atlas_desktop_client", fails=True) != here("rev-parse", "HEAD^{tree}"):
        stop("GitHub's main does not hold this commit. See tools/mirror.py --state.")
    if copy("show", "origin/main:.github/workflows/mac-app.yml", fails=True) != here("show", "HEAD:tools/github/mac-app.yml"):
        stop("GitHub's .github/workflows/mac-app.yml is not the one in tools/github. Put it there first.")
    if not os.path.isdir(os.path.join(FEED, ".git")):
        run("git", "init", "-q", "-b", "updates", FEED)
        feed("remote", "add", "origin", copy("remote", "get-url", "origin").decode().strip())
    feed("config", "core.sshCommand", copy("config", "core.sshCommand").decode().strip())

    waited = 0
    while True:
        exists = feed("ls-remote", "origin", "refs/heads/updates")
        if exists:
            feed("fetch", "-q", "origin", "+refs/heads/updates:refs/remotes/origin/updates")
            feed("reset", "-q", "--hard", "origin/updates")
        before = last_update() if exists else None
        name = native.native_id(commit)
        mac = built(name)
        update, envelope, pages = make(commit, title, before, mac)
        same = before and all(before[part] == update[part] for part in ("native", "pages", "mac"))
        if not same:
            # What the last update named stays for one more: an app may be fetching it at this moment.
            put(FEED, envelope, pages, set(before["pages"].values()) if before else set())
            feed("add", "-A")
            feed(*WHO, "commit", "-q", "-m", f"Update {update['number']}: {title}")
            feed("push", "-q", "origin", "HEAD:refs/heads/updates")
            feed("fetch", "-q", "origin", "+refs/heads/updates:refs/remotes/origin/updates")
            if feed("show", "origin/updates:update.json") != envelope:
                stop("GitHub does not hold what was sent")
            print(f"publish: update {update['number']} is out: {title}", flush=True)
        elif not waited:
            print("publish: nothing has changed since the last update", flush=True)
        if mac:
            return
        if not asked.github:
            print("publish: the Rust side has changed. Joey's app takes these pages once it is built on the Mac:", flush=True)
            print("  cd ~/Code/atlas_desktop_client && git pull --ff-only && tools/package-mac.sh --install", flush=True)
            return
        if not waited:
            wanted = copy("rev-parse", "origin/main").decode().strip()
            asked_for = (copy("ls-remote", "origin", "refs/heads/build-mac") or b"").decode().split()
            if asked_for[:1] == [wanted]:
                print("publish: GitHub was asked for this app before. If none is being built, press Run workflow in its Actions tab", flush=True)
            else:
                copy("push", "-q", "origin", f"{wanted}:refs/heads/build-mac")
            print("publish: the Rust side has changed. Waiting for GitHub to build the new app", flush=True)
        # GitHub's Macs are not always free, and one that is dropped while it waits says nothing here.
        if waited >= 90 * 60:
            stop("90 minutes, and no new app. See the Actions tab on GitHub. Run this again once it is built")
        time.sleep(30)
        waited += 30


if __name__ == "__main__":
    main()

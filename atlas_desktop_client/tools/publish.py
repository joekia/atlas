#!/usr/bin/env python3
"""Publishes the newest commit as an update for the installed app. Runs on the NAS, which holds the key.

    tools/publish.py --try            makes and signs it in a folder, and sends nothing
    tools/publish.py                  makes it and sends it to GitHub: the app has it seconds later
    tools/publish.py --title "..."    says what changed, where the commit's own first line would not do
    tools/publish.py --release 3      a release: its line is "Release 3: <name>", from the newest entry of app/ui/news.js

GitHub's main must hold the same commit first: what the app shows is what is on GitHub. tools/mirror.py sees to
that, and this has it do a pass before anything else. The update goes on a branch of its own, `updates`: update.json, signed, and each page file under the name of what is in it. The app
checks all of it (engine/src/updates.rs).

When the Rust side has changed, a new app has to be built first, and the pages that go with it wait for it. Joey builds
it on the Mac (Dec 22, 2026: "go back to building local until we start spacing out development"), with the line this
prints. With --github, GitHub's Mac is asked for it instead (tools/github/mac-app.yml): this then waits for it, checks
it and publishes it too. GitHub drops a build that waits too long for a Mac, and says nothing. With --again it is asked
once more for the same commit.

One publisher at a time: each turn of making and sending holds a lock, the waiting for GitHub's Mac does not. A session
can so publish a small fix meanwhile, and the one that waited then stops: its pages are older.

For tools/release.py: --commit sends nothing unless that is the newest commit still, and --switch FILE stops at the next
turn once the switch in that file is off. It ends with 3 when no new app came, and with 4 when it was switched off.

The key is ~/.config/atlas-desktop-client/update-key.pem. It is nowhere else. Without it no installed app takes
another update, and a new one has to be installed by hand (tools/package-mac.sh).
"""
import argparse, contextlib, fcntl, hashlib, importlib.util, io, json, os, plistlib, subprocess, sys, tempfile, time, zipfile

ROOT = os.path.realpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
HOME = os.path.expanduser("~")
COPY = os.path.join(HOME, "atlas-github")
KEY = os.path.join(HOME, ".config/atlas-desktop-client/update-key.pem")
FEED = os.path.join(HOME, ".cache/atlas-desktop-client/feed")
WHO = ["-c", "user.name=ATLAS updates", "-c", "user.email=updates@atlas.invalid"]
LOCK = os.path.join(HOME, ".cache/atlas-desktop-client/publish.lock")
EVERY, LONGEST = 30, 90 * 60        # seconds: how often it looks for the new app, and for how long
LIMIT = 300                         # seconds for one command. A dead connection would hang for hours, with the lock held
LEFT_BEHIND = 600                   # seconds: a git that is at work is done long before its lock file is this old
NO_MAC, SWITCHED_OFF = 3, 4
WAITING = "publish: the Rust side has changed. Waiting for GitHub to build the new app"

spec = importlib.util.spec_from_file_location("native_id", os.path.join(ROOT, "tools/native-id.py"))
native = importlib.util.module_from_spec(spec)
spec.loader.exec_module(native)


def stop(why, code=1):
    print(f"publish: {why}", file=sys.stderr, flush=True)
    sys.exit(code)


@contextlib.contextmanager
def alone():
    """Holds the lock. Another publisher's turn takes a minute at most, so this waits for it, but not for ever."""
    os.makedirs(os.path.dirname(LOCK), exist_ok=True)
    with open(LOCK, "w") as lock:
        for second in range(600):
            try:
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
                break
            except BlockingIOError:
                if not second:
                    print("publish: somebody else is publishing. Waiting for them", flush=True)
                time.sleep(1)
        else:
            stop("somebody else has been publishing for 10 minutes. Nothing was sent")
        clear_feed()
        yield


def clear_feed():
    """Takes away the lock files a killed git left in the feed's copy. Nobody else works in there, and with one of
    them there every later publish fails."""
    for folder, _, names in os.walk(os.path.join(FEED, ".git")):
        for name in names:
            path = os.path.join(folder, name)
            with contextlib.suppress(FileNotFoundError):
                if name.endswith(".lock") and time.time() - os.stat(path).st_mtime > LEFT_BEHIND:
                    os.remove(path)


def run(*what, given=None, fails=False):
    try:
        done = subprocess.run(what, input=given, capture_output=True, timeout=LIMIT)
    except subprocess.TimeoutExpired:
        if fails:
            return None
        stop(f"{' '.join(what[:6])} ... was not done after {LIMIT} seconds")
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


def read_news(words):
    """The releases in app/ui/news.js, newest first: lines of comment, then a list in plain JSON."""
    lines = words.split("\n")
    while lines and (not lines[0].strip() or lines[0].startswith("//")):
        lines.pop(0)
    told = "\n".join(lines).strip()
    if not (told.startswith("const NEWS = ") and told.endswith(";")):
        raise ValueError("it is not comments, then const NEWS = [...];")
    releases = json.loads(told.removeprefix("const NEWS = ")[:-1])
    if not isinstance(releases, list) or not all(isinstance(one, dict) and type(one.get("release")) is int and one.get("name") for one in releases):
        raise ValueError("it is not a list of releases, each with its number and its name")
    return releases


def newest_release(commit):
    """The newest entry of a commit's news.js, or None. A file that cannot be read is a ValueError."""
    held = here("show", f"{commit}:app/ui/news.js", fails=True)
    return next(iter(read_news(held.decode())), None) if held else None


def release_title(commit, number):
    try:
        newest = newest_release(commit)
    except ValueError as why:
        stop(f"app/ui/news.js cannot be read: {why}")
    if not newest:
        stop("app/ui/news.js has no release in it")
    if newest["release"] != number:
        stop(f"the newest entry in app/ui/news.js is release {newest['release']}, not release {number}")
    if not newest.get("date"):
        stop(f"release {number} has no date in app/ui/news.js. tools/release.py writes it on its day")
    return f"Release {number}: {newest['name']}"


def is_out(update, number):
    """Whether an update has this release in it and the app that goes with it."""
    try:
        newest = newest_release(update["commit"]) if update and update["mac"] else None
    except ValueError:
        return False
    return bool(newest and newest.get("date") and newest["release"] >= number)


def sign(words, commit):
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
            file.write(bytes.fromhex("302a300506032b6570032100" + here("show", f"{commit}:app/update-key.pub").decode().strip()))
        run("openssl", "pkeyutl", "-verify", "-rawin", "-pubin", "-keyform", "DER", "-inkey", public, "-in", said, "-sigfile", signed)
        with open(signed, "rb") as file:
            return file.read().hex()


def last_update():
    held = feed("show", "origin/updates:update.json", fails=True)
    return json.loads(json.loads(held)["update"]) if held else None


def built(name, commit, there):
    """The app GitHub built with this Rust side, once it is there. It is looked through before it is signed.
    `there`: the commit mac-build is at on GitHub, or None. It is fetched only when it is another one than before."""
    if not there:
        return None
    if (feed("rev-parse", "-q", "--verify", "refs/remotes/origin/mac-build", fails=True) or b"").decode().strip() != there:
        feed("fetch", "-q", "--depth=1", "origin", "+refs/heads/mac-build:refs/remotes/origin/mac-build")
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
    version = json.loads(here("show", f"{commit}:app/tauri.conf.json"))["version"]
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
    return update, json.dumps({"update": words, "signature": sign(words.encode(), commit)}, ensure_ascii=False).encode(), pages


def put(folder, envelope, pages, keep):
    files = os.path.join(folder, "files")
    os.makedirs(files, exist_ok=True)
    wanted = {sum_of(held): held for held in pages.values()}
    for name in set(os.listdir(files)) - set(wanted) - keep:
        os.remove(os.path.join(files, name))
    for name, held in [*((os.path.join("files", name), held) for name, held in wanted.items()), ("update.json", envelope)]:
        with open(os.path.join(folder, name), "wb") as file:
            file.write(held)


def get_ready(commit):
    """GitHub's main has to hold this commit, and its workflow has to be ours."""
    run(sys.executable, "-B", os.path.join(ROOT, "tools/mirror.py"))
    copy("fetch", "-q", "origin")
    if copy("rev-parse", "origin/main:atlas_desktop_client", fails=True) != here("rev-parse", f"{commit}^{{tree}}"):
        stop("GitHub's main does not hold this commit. See tools/mirror.py --state.")
    if copy("show", "origin/main:.github/workflows/mac-app.yml", fails=True) != here("show", f"{commit}:tools/github/mac-app.yml"):
        stop("GitHub's .github/workflows/mac-app.yml is not the one in tools/github. Put it there first.")
    if not os.path.isdir(os.path.join(FEED, ".git")):
        run("git", "init", "-q", "-b", "updates", FEED)
        feed("remote", "add", "origin", copy("remote", "get-url", "origin").decode().strip())
    feed("config", "core.sshCommand", copy("config", "core.sshCommand").decode().strip())


def still_on(switch):
    """tools/release.py's switch, read at each turn: whoever turns it off means the release under way too."""
    if switch:
        with open(switch) as file:
            if not json.load(file)["on"]:
                stop("the switch of tools/release.py is off", SWITCHED_OFF)


def turn(commit, title, release, last, switch=None):
    """Sends the update if GitHub does not have it yet. `last`: the newest one at this run's turn before, None at the
    first. Returns the newest one now, and whether the app that goes with it is there too."""
    there = dict(reversed(line.split("\t")) for line in feed("ls-remote", "origin", "refs/heads/updates", "refs/heads/mac-build").decode().splitlines())
    exists = "refs/heads/updates" in there
    if exists:
        feed("fetch", "-q", "origin", "+refs/heads/updates:refs/remotes/origin/updates")
        feed("reset", "-q", "--hard", "origin/updates")
    before = last_update() if exists else None
    if release and is_out(before, release):
        print(f"publish: release {release} is out, with update {before['number']}: {before['title']}", flush=True)
        return before, True
    # This waited, and somebody else published. Their pages are newer than these.
    if last and before != last and (not before or before["commit"] != commit[:7]):
        what = f"update {before['number']}, {before['title']}" if before else "the branch updates is gone"
        stop(f"somebody else was there meanwhile: {what}. Nothing older goes over it")
    mac = built(native.native_id(commit), commit, there.get("refs/heads/mac-build"))
    still_on(switch)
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
    elif not last:
        print("publish: nothing has changed since the last update", flush=True)
    return before if same else update, bool(mac)


def ask_for_app(again):
    """Moves the branch build-mac to GitHub's main, which has GitHub's Mac build it."""
    wanted = copy("rev-parse", "origin/main").decode().strip()
    asked_for = (copy("ls-remote", "origin", "refs/heads/build-mac") or b"").decode().split()
    if asked_for[:1] != [wanted]:
        copy("push", "-q", "origin", f"{wanted}:refs/heads/build-mac")
    elif again:
        # A push of what is there already starts nothing. So this one branch goes, and comes back.
        copy("push", "-q", "origin", ":refs/heads/build-mac")
        copy("push", "-q", "origin", f"{wanted}:refs/heads/build-mac")
    else:
        print("publish: GitHub was asked for this app before. If none is being built, press Run workflow in its Actions tab", flush=True)
    print(WAITING, flush=True)


def main():
    asked = argparse.ArgumentParser()
    asked.add_argument("--try", dest="only_try", metavar="FOLDER", nargs="?", const=os.path.join(HOME, ".cache/atlas-desktop-client/feed-try"))
    words = asked.add_mutually_exclusive_group()
    words.add_argument("--title")
    words.add_argument("--release", type=int, metavar="N", help="a release: its title comes from app/ui/news.js")
    asked.add_argument("--github", action="store_true", help="have GitHub's Mac build the app, and wait for it")
    asked.add_argument("--again", action="store_true", help="with --github: ask once more for a commit it was asked for before")
    asked.add_argument("--commit", help="send nothing unless this is still the newest commit")
    asked.add_argument("--switch", metavar="FILE", help="stop once the switch in this file of tools/release.py is off")
    parser, asked = asked, asked.parse_args()
    if asked.again and not asked.github:
        parser.error("--again goes with --github")

    def newest_commit():
        commit = here("rev-parse", "HEAD").decode().strip()
        if asked.commit and commit != asked.commit:
            stop(f"the newest commit is {commit[:7]} by now, and not {asked.commit[:7]}. Nothing was sent")
        if asked.release is not None:
            return commit, release_title(commit, asked.release)
        return commit, asked.title or here("log", "-1", "--format=%s", "--", "app", "engine/src").decode().strip()

    if asked.only_try:
        commit, title = newest_commit()
        update, envelope, pages = make(commit, title, None, None)
        put(asked.only_try, envelope, pages, set())
        with open(os.path.join(asked.only_try, "key.pub"), "wb") as file:
            file.write(here("show", f"{commit}:app/update-key.pub"))
        print(f"publish: {len(pages)} page files for the Rust side {update['native']}, signed, in {asked.only_try}. Nothing was sent.")
        return

    with alone():
        # Read under the lock: what was the newest commit before a wait for it may not be any more.
        commit, title = newest_commit()
        get_ready(commit)
        last, whole = turn(commit, title, asked.release, None, asked.switch)
        if not whole and asked.github:
            ask_for_app(asked.again)
    if whole:
        return
    if not asked.github:
        print("publish: the Rust side has changed. Joey's app takes these pages once it is built on the Mac:", flush=True)
        print("  cd ~/Code/atlas_desktop_client && git pull --ff-only && tools/package-mac.sh --install", flush=True)
        return
    # GitHub's Macs are not always free, and one that is dropped while it waits says nothing here.
    for _ in range(LONGEST // EVERY):
        time.sleep(EVERY)
        with alone():
            last, whole = turn(commit, title, asked.release, last, asked.switch)
        if whole:
            return
    stop("90 minutes, and no new app. See the Actions tab on GitHub. Run this again once it is built", NO_MAC)


if __name__ == "__main__":
    main()

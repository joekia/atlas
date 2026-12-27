#!/usr/bin/env python3
"""Publishes the newest commit as an update for the installed app. Runs on the NAS, which holds the key.

    tools/publish.py --ready          writes the next number, the version and today into the newest entry of the changelog
    tools/publish.py --try            makes and signs it in a folder, and sends nothing
    tools/publish.py                  makes it and sends it to GitHub: the app has it seconds later
    tools/publish.py --release 3      a release: sends nothing unless release 3 is the newest in app/ui/news.js

Every update is a drop with an entry in the changelog, app/ui/changes.js, which Settings shows at its top (Joey, Dec 25,
2026: "GOING FORWARD, ALL UPDATES WILL BE PRESENTED LIKE A DROP, WITH A CHANGELOG IN SETTINGS."). What is done is gathered
in one open entry on top, with "date": null. When it is to go out, --ready fills that in, it is committed, and this
sends it. Entries under it that are not out yet either go into it: what goes out together is one drop. Nothing is sent without it,
and the entry's name is what the app says after the update.

GitHub's main must hold the same commit first: what the app shows is what is on GitHub. tools/mirror.py sees to
that, and this has it do a pass before anything else. The update goes on a branch of its own, `updates`: update.json, signed, and each page file under the name of what is in it. The app
checks all of it (engine/src/updates.rs).

When the Rust side has changed, a new app has to be built first, and the pages that go with it wait for it. Joey builds
it on the Mac (Dec 22, 2026: "go back to building local until we start spacing out development"), with the line this
prints. With --github, GitHub's Mac is asked for it instead (tools/github/mac-app.yml): this then waits for it, checks
it and sends it with the pages, as one update with one number. Nothing is sent before. GitHub drops a build that waits too long for a Mac, and says nothing. With --again it is asked
once more for the same commit.

The app for Windows is built here on the NAS (Joey, Dec 26, 2026: "Yes, publish it"), from the commit that goes out, whenever
GitHub has none with its Rust side yet. It goes on the branch `windows-build`, and out in the same update. When it cannot be
built, this says so and the update goes out without it: the PC then says that a new version is being built, and waits. Run
this again, and only the app for Windows is still built and sent.

One publisher at a time: each turn of making and sending holds a lock, the waiting for GitHub's Mac does not, nor the
building for Windows. A session can so publish a small fix meanwhile, and the one that waited then stops: its pages are older.

For tools/release.py: --commit sends nothing unless that is the newest commit still, and --switch FILE stops at the next
turn once the switch in that file is off. It ends with 3 when no new app came, and with 4 when it was switched off.

The key is ~/.config/atlas-desktop-client/update-key.pem. It is nowhere else. Without it no installed app takes
another update, and a new one has to be installed by hand (tools/package-mac.sh).
"""
import argparse, contextlib, fcntl, functools, hashlib, importlib.util, io, itertools, json, os, plistlib, re, shutil, signal, subprocess, sys, tempfile, time, zipfile

ROOT = os.path.realpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
HOME = os.path.expanduser("~")
COPY = os.path.join(HOME, "atlas-github")
KEY = os.path.join(HOME, ".config/atlas-desktop-client/update-key.pem")
FEED = os.path.join(HOME, ".cache/atlas-desktop-client/feed")
WHO = ["-c", "user.name=ATLAS updates", "-c", "user.email=updates@atlas.invalid"]
LOCK = os.path.join(HOME, ".cache/atlas-desktop-client/publish.lock")
EVERY, LONGEST = 30, 90 * 60        # seconds: how often it looks for the new app, and for how long
LIMIT = 300                         # seconds for one command. A dead connection would hang for hours, with the lock held
FOR_WINDOWS = os.path.join(HOME, ".cache/atlas-publish")    # where the app for Windows is built
WINDOWS_TAKES = 45 * 60             # seconds. It takes a few minutes, after the check that is running on the NAS
DOCKER = ["sudo", "-n", "docker"]
LEFT_BEHIND = 600                   # seconds: a git that is at work is done long before its lock file is this old
NO_MAC, SWITCHED_OFF = 3, 4
FIRST = object()                    # what a run saw at its turn before, when it had none
WAITING = "publish: the Rust side has changed. Waiting for GitHub to build the new app"
NO_WINDOWS = "publish: NO APP FOR WINDOWS"

spec = importlib.util.spec_from_file_location("native_id", os.path.join(ROOT, "tools/native-id.py"))
native = importlib.util.module_from_spec(spec)
spec.loader.exec_module(native)


def stop(why, code=1):
    print(f"publish: {why}", file=sys.stderr, flush=True)
    sys.exit(code)


class NoWindows(Exception):
    """There is no app for Windows, and why. Nothing else waits for it."""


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


def read_list(words, name):
    """What a file of the pages holds that is lines of comment, then a list in plain JSON under this name."""
    lines = words.split("\n")
    while lines and (not lines[0].strip() or lines[0].startswith("//")):
        lines.pop(0)
    told = "\n".join(lines).strip()
    if not (told.startswith(f"const {name} = ") and told.endswith(";")):
        raise ValueError(f"it is not comments, then const {name} = [...];")
    return json.loads(told.removeprefix(f"const {name} = ")[:-1])


def read_news(words):
    """The releases in app/ui/news.js, newest first."""
    releases = read_list(words, "NEWS")
    if not isinstance(releases, list) or not all(isinstance(one, dict) and type(one.get("release")) is int and one.get("name") for one in releases):
        raise ValueError("it is not a list of releases, each with its number and its name")
    return releases


def read_changes(words):
    """The changelog, app/ui/changes.js, newest first. tools/check-pages.py looks closer."""
    changes = read_list(words, "CHANGES")
    if not isinstance(changes, list) or not all(isinstance(one, dict) and type(one.get("update")) is int and one.get("name") and one.get("new", []) + one.get("better", []) for one in changes):
        raise ValueError("it is not a list of updates, each with its number, its name and what is in it")
    return changes


def entered(words, number, version, day, news=None):
    """changes.js with its newest entry made ready to go out: this number, version and day. Every entry that is not out yet
    goes into that one, since they go out together. `news` is a release's own entry in news.js. A release leads: the drop has
    its name, and its lines come first."""
    changes = read_changes(words)
    # One with a day that did not go out is still waiting.
    waiting = list(itertools.takewhile(lambda one: one["date"] is None or one["update"] >= number, changes))
    left = len(waiting)
    if news and all(one.get("release") != news["release"] for one in waiting):
        waiting.insert(0, {"name": news["name"], "new": [news["line"]], "better": news["fixed"], "release": news["release"]})
    if not waiting:
        raise ValueError("its newest entry is out already. Write one on top for what goes out now")
    waiting.sort(key=lambda one: "release" not in one)
    entry = {**waiting[0], "update": number, "version": version, "date": day, **{part: [line for one in waiting for line in one[part]] for part in ("new", "better")}}
    said = lambda part: json.dumps(entry[part], ensure_ascii=False)
    lines = lambda part: "[" + ",".join(f"\n      {json.dumps(line, ensure_ascii=False)}" for line in entry[part]) + ("\n    ]" if entry[part] else "]")
    told = f"{{\n    \"update\": {number}, \"version\": {said('version')}, \"date\": {said('date')}, \"name\": {said('name')},\n    \"new\": {lines('new')},\n    \"better\": {lines('better')}"
    told += f",\n    \"release\": {entry['release']}\n  }}" if "release" in entry else "\n  }"
    top = rest = re.search(r"^const CHANGES = \[\s*", words, re.M).end()
    for _ in range(left):       # past each entry that went into it
        rest = json.JSONDecoder().raw_decode(words, re.compile(r"[\s,]*").match(words, rest).end())[1]
    done = words[:top] + told + ("" if left or not changes else ",\n  ") + words[rest:]
    if read_changes(done) != [entry, *changes[left:]]:
        raise ValueError("its newest entry could not be written")
    return done


def entry_of(commit):
    """The newest entry of a commit's changelog."""
    try:
        changes = read_changes(here("show", f"{commit}:app/ui/changes.js").decode())
    except ValueError as why:
        stop(f"app/ui/changes.js cannot be read: {why}")
    if not changes:
        stop("app/ui/changes.js has no update in it")
    return changes[0]


def has_entry(commit, update, before):
    """Stops unless the changelog says what goes out now. The changelog is one of the pages: with the same pages as before it is
    out already, and what goes out now is an app that comes after them."""
    if before and all(before[part] == update[part] for part in ("native", "pages")):
        return
    entry, version, number = entry_of(commit), version_of(commit), update["number"]
    if entry["update"] != number or not entry.get("date") or entry.get("version") != version:
        day = entry.get("date") or "no day"
        stop(f"the changelog is not ready. Its newest entry is update {entry['update']}, version {entry.get('version')}, {day}, and what goes out now is update {number}, version {version}. "
             "Write what is in it on top of app/ui/changes.js, run tools/publish.py --ready and commit that. Nothing was sent")


def version_of(commit):
    return json.loads(here("show", f"{commit}:app/tauri.conf.json"))["version"]


def newest_release(commit):
    """The newest entry of a commit's news.js, or None. A file that cannot be read is a ValueError."""
    held = here("show", f"{commit}:app/ui/news.js", fails=True)
    return next(iter(read_news(held.decode())), None) if held else None


def is_release(commit, number):
    """Stops unless this release is the newest one there, and has its day."""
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


def has_release(update, number):
    """Whether an update has the pages of this release in it."""
    try:
        newest = newest_release(update["commit"])
    except ValueError:
        return False
    return bool(newest and newest.get("date") and newest["release"] >= number)


def is_out(update, number):
    """Whether an update has this release in it and the app that goes with it."""
    return bool(update and update["mac"] and has_release(update, number))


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


def open_feed():
    """The copy of the branch `updates` that everything is sent from."""
    if not os.path.isdir(os.path.join(FEED, ".git")):
        run("git", "init", "-q", "-b", "updates", FEED)
        feed("remote", "add", "origin", copy("remote", "get-url", "origin").decode().strip())
    feed("config", "core.sshCommand", copy("config", "core.sshCommand").decode().strip())


def next_number():
    """The number the next update gets. Called with the lock held."""
    open_feed()
    if not feed("ls-remote", "origin", "refs/heads/updates"):
        return 1
    feed("fetch", "-q", "origin", "+refs/heads/updates:refs/remotes/origin/updates")
    return last_update()["number"] + 1


def last_update():
    held = feed("show", "origin/updates:update.json", fails=True)
    return json.loads(json.loads(held)["update"]) if held else None


def packed(branch, path, name, there):
    """The app on this branch of GitHub, when it is the one with this Rust side.
    `there`: the commit the branch is at on GitHub, or None. It is fetched only when it is another one than before."""
    if not there:
        return None
    if (feed("rev-parse", "-q", "--verify", f"refs/remotes/origin/{branch}", fails=True) or b"").decode().strip() != there:
        feed("fetch", "-q", "--depth=1", "origin", f"+refs/heads/{branch}:refs/remotes/origin/{branch}")
    about = feed("show", f"origin/{branch}:build.json", fails=True)
    if not about:
        return None
    about = json.loads(about)
    if about.get("native") != name or about.get("path") != path:
        return None
    return feed("show", f"origin/{branch}:{path}")


def built(name, commit, there):
    """The app GitHub built with this Rust side, once it is there. It is looked through before it is signed."""
    path = f"ATLAS-{name}.zip"
    held = packed("mac-build", path, name, there)
    if not held:
        return None
    with zipfile.ZipFile(io.BytesIO(held)) as pack:
        names = pack.namelist()
        if any(not one.startswith("ATLAS.app/") or ".." in one.split("/") for one in names):
            stop(f"{path} holds something beside ATLAS.app")
        if any(one.external_attr >> 16 & 0o170000 == 0o120000 for one in pack.infolist()):
            stop(f"{path} holds a link")
        info = plistlib.loads(pack.read("ATLAS.app/Contents/Info.plist"))
        program = pack.read("ATLAS.app/Contents/MacOS/ATLAS")
    version = version_of(commit)
    if (info["CFBundleIdentifier"], info["CFBundleShortVersionString"]) != ("local.atlas.desktop", version):
        stop(f"{path} is {info['CFBundleIdentifier']} {info['CFBundleShortVersionString']}, not version {version} of this app")
    # A 64-bit program for Apple's chips, with this Rust side's name in it.
    if program[:8] != bytes.fromhex("cffaedfe0c000001") or name.encode() not in program:
        stop(f"the program in {path} was not built from this Rust side")
    return {"branch": "mac-build", "path": path, "sha256": sum_of(held)}


# The app for Windows, which the NAS builds

@functools.lru_cache
def built_for_windows(name, version, there):
    """The app for Windows with this Rust side, once it is on GitHub. One that is not right counts as none, so that it is
    built again. `there`: the commit windows-build is at on GitHub, or None."""
    path = f"ATLAS-windows-{name}.zip"
    held = packed("windows-build", path, name, there)
    try:
        held and look_through(held, name, version)
    except NoWindows as why:
        print(f"publish: the app for Windows on GitHub is not right: {why}", flush=True)
        return None
    return {"branch": "windows-build", "path": path, "sha256": sum_of(held)} if held else None


def look_through(held, name, version):
    """The look before it is signed (tools/mingw/look.py): a program for a 64-bit PC, of this version and this Rust side, that
    needs nothing Windows does not have."""
    try:
        with zipfile.ZipFile(io.BytesIO(held)) as pack:
            inside = pack.infolist()
            if [one.filename for one in inside] != ["ATLAS.exe"] or inside[0].external_attr >> 16 & 0o170000 == 0o120000:
                raise NoWindows("it holds something beside ATLAS.exe")
            program = pack.read("ATLAS.exe")
    except zipfile.BadZipFile as why:
        raise NoWindows(f"it cannot be unpacked: {why}")
    with tempfile.TemporaryDirectory() as work:
        at = os.path.join(work, "ATLAS.exe")
        with open(at, "wb") as file:
            file.write(program)
        done = subprocess.run([sys.executable, "-B", os.path.join(ROOT, "tools/mingw/look.py"), at, name, version], capture_output=True, text=True, timeout=LIMIT)
    if done.returncode:
        raise NoWindows(" ".join((done.stderr or done.stdout).split())[:300] or "it was refused")


def end_build(work):
    """Whatever still builds in that folder. A container does not end with who started it: the tools give it a label."""
    with contextlib.suppress(subprocess.TimeoutExpired, OSError):
        left = subprocess.run([*DOCKER, "ps", "-q", "--filter", f"label=atlas={work}"], stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=60).stdout.split()
        if left:
            subprocess.run([*DOCKER, "kill", *left], stdin=subprocess.DEVNULL, capture_output=True, timeout=60)


def build_for_windows(commit, name):
    """Builds it from a clean checkout of this commit, and returns the zip. Everything cargo makes on the way is kept in a folder
    of its own: cargo goes by a file's time, and what another folder compiled a moment ago would pass for this."""
    work, kept, log = (os.path.join(FOR_WINDOWS, part) for part in ("work", "made", "said.txt"))
    os.makedirs(kept, exist_ok=True)
    for part in ("cargo", "rustup", "wine"):        # these can be shared
        shared, link = os.path.join(HOME, ".cache/atlas-desktop-client", part), os.path.join(kept, part)
        os.makedirs(shared, exist_ok=True)
        if not os.path.lexists(link):
            os.symlink(shared, link)

    def clear():
        here("worktree", "remove", "--force", "--force", work, fails=True)
        shutil.rmtree(work, ignore_errors=True)

    if os.path.lexists(work):       # one that was cut off, and may still be at work
        end_build(work)
    clear()
    try:
        if here("worktree", "add", "-q", "-f", "--detach", work, commit, fails=True) is None:
            raise NoWindows(f"{commit[:7]} could not be checked out in {work}")
        with tempfile.TemporaryDirectory(dir=FOR_WINDOWS) as out, open(log, "w") as said:
            zipped = os.path.join(out, "ATLAS.zip")
            building = subprocess.Popen(["bash", os.path.join(work, "tools/nas-build-windows.sh"), zipped], cwd=work, env={**os.environ, "ATLAS_CARGO_CACHE": kept},
                                        stdin=subprocess.DEVNULL, stdout=said, stderr=said, start_new_session=True)
            try:
                ended = building.wait(WINDOWS_TAKES)
            except subprocess.TimeoutExpired:
                raise NoWindows(f"it was not built after {WINDOWS_TAKES // 60} minutes. The NAS may be busy with other checks")
            finally:
                if building.poll() is None:
                    with contextlib.suppress(ProcessLookupError, PermissionError):
                        os.killpg(building.pid, signal.SIGTERM)
                    end_build(work)
            if ended:
                with open(log, errors="replace") as file:
                    last = [line.strip() for line in file if line.strip()][-1:]
                raise NoWindows(f"{last[0][:300] if last else 'it did not say why'} (all of it is in {log})")
            with open(zipped, "rb") as file:
                held = file.read()
        look_through(held, name, version_of(commit))
        return held
    finally:
        clear()


def put_for_windows(held, name):
    """Puts it on the branch windows-build. The one that the update on GitHub names stays beside it: until the next one is out,
    which can take days when no Mac is free, a PC may still be fetching that."""
    path = f"ATLAS-windows-{name}.zip"
    kept = lambda what: feed("hash-object", "-w", "--stdin", given=what).decode().strip()
    rows = f"100644 blob {kept(held)}\t{path}\n100644 blob {kept(json.dumps({'native': name, 'path': path}).encode())}\tbuild.json\n"
    out = ((last_update() or {}).get("windows") or {}).get("path")
    if out and out != path:
        rows += (feed("ls-tree", "origin/windows-build", "--", out, fails=True) or b"").decode()
    tree = feed("mktree", given=rows.encode()).decode().strip()
    made = feed(*WHO, "commit-tree", tree, "-m", f"ATLAS for Windows, {name}").decode().strip()
    if feed("push", "-q", "--force", "origin", f"{made}:refs/heads/windows-build", fails=True) is None:
        raise NoWindows("GitHub did not take it")


def bring_for_windows(commit):
    """Has the app for Windows on GitHub, if that can be done. Never stops anything: it says why not."""
    name = native.native_id(commit)
    print("publish: building ATLAS for Windows on the NAS", flush=True)
    os.makedirs(FOR_WINDOWS, exist_ok=True)
    with open(os.path.join(FOR_WINDOWS, "lock"), "w") as lock:
        try:
            try:
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                raise NoWindows("somebody else is building it just now")
            held = build_for_windows(commit, name)
            with alone():
                put_for_windows(held, name)
        except (NoWindows, OSError, subprocess.SubprocessError, SystemExit) as why:
            why = "a step on the way to GitHub failed" if isinstance(why, SystemExit) else why     # stop() has said which
            print(f"{NO_WINDOWS}: {why}. The PC waits for it. Run tools/publish.py again, without --release, to send it", flush=True)


def make(commit, title, before, mac, windows=None):
    names = here("ls-tree", "-r", "--name-only", "-z", commit, "--", "app/ui").decode().split("\0")
    pages = {name.removeprefix("app/ui/"): here("show", f"{commit}:{name}") for name in names if name and not os.path.basename(name).startswith(".")}
    update = {
        "app": "local.atlas.desktop", "format": 1, "number": before["number"] + 1 if before else 1,
        "made": time.strftime("%Y-%m-%dT%H:%M:%S%z")[:-2] + ":" + time.strftime("%z")[-2:],
        "commit": commit[:7], "title": title, "native": native.native_id(commit),
        "pages": {name: sum_of(held) for name, held in sorted(pages.items())}, "mac": mac, "windows": windows,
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
    open_feed()


def still_on(switch):
    """tools/release.py's switch, read at each turn: whoever turns it off means the release under way too."""
    if switch:
        with open(switch) as file:
            if not json.load(file)["on"]:
                stop("the switch of tools/release.py is off", SWITCHED_OFF)


def turn(commit, release, last, switch=None, waits_for=frozenset()):
    """Sends the update if GitHub does not have it yet. `last`: the newest one at this run's turn before, or FIRST.
    `waits_for`: the apps, "mac" and "windows", without which nothing is sent. Returns the newest one now, and which apps
    are not there."""
    there = dict(reversed(line.split("\t")) for line in feed("ls-remote", "origin", *(f"refs/heads/{name}" for name in ("updates", "mac-build", "windows-build"))).decode().splitlines())
    exists = "refs/heads/updates" in there
    if exists:
        feed("fetch", "-q", "origin", "+refs/heads/updates:refs/remotes/origin/updates")
        feed("reset", "-q", "--hard", "origin/updates")
    before = last_update() if exists else None
    if release and is_out(before, release):
        print(f"publish: release {release} is out, with update {before['number']}: {before['title']}", flush=True)
        return before, set()
    # This waited, and somebody else published. Their pages are newer than these.
    if last is not FIRST and before != last and (not before or before["commit"] != commit[:7]):
        what = f"update {before['number']}, {before['title']}" if before else "the branch updates is gone"
        stop(f"somebody else was there meanwhile: {what}. Nothing older goes over it")
    name = native.native_id(commit)
    mac = built(name, commit, there.get("refs/heads/mac-build"))
    windows = built_for_windows(name, version_of(commit), there.get("refs/heads/windows-build"))
    lacks = {what for what, app in (("mac", mac), ("windows", windows)) if not app}
    still_on(switch)
    title = entry_of(commit)["name"]
    update, envelope, pages = make(commit, title, before, mac, windows)
    same = before and all(before.get(part) == update[part] for part in ("native", "pages", "mac", "windows"))
    if not same:
        has_entry(commit, update, before)
        if lacks & waits_for:
            return before, lacks
        # What the last update named stays for one more: an app may be fetching it at this moment.
        put(FEED, envelope, pages, set(before["pages"].values()) if before else set())
        feed("add", "-A")
        feed(*WHO, "commit", "-q", "-m", f"Update {update['number']}: {title}")
        feed("push", "-q", "origin", "HEAD:refs/heads/updates")
        feed("fetch", "-q", "origin", "+refs/heads/updates:refs/remotes/origin/updates")
        if feed("show", "origin/updates:update.json") != envelope:
            stop("GitHub does not hold what was sent")
        print(f"publish: update {update['number']} is out: {title}", flush=True)
    elif last is FIRST and not lacks & waits_for:
        print("publish: nothing has changed since the last update", flush=True)
    return before if same else update, lacks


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
    asked.add_argument("--ready", action="store_true", help="write the next number, the version and today into the newest entry of app/ui/changes.js")
    asked.add_argument("--release", type=int, metavar="N", help="a release: the newest one in app/ui/news.js has to be this one")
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
            is_release(commit, asked.release)
        return commit

    if asked.ready:
        with alone():
            number = next_number()
        with open(os.path.join(ROOT, "app/tauri.conf.json")) as file:
            version = json.load(file)["version"]
        changes = os.path.join(ROOT, "app/ui/changes.js")
        with open(changes, encoding="utf-8") as file:
            words = file.read()
        try:
            words = entered(words, number, version, time.strftime("%Y-%m-%d"))
        except ValueError as why:
            stop(f"app/ui/changes.js: {why}")
        with open(changes, "w", encoding="utf-8") as file:
            file.write(words)
        print(f"publish: the changelog is ready for update {number}, version {version}: {read_changes(words)[0]['name']}. Commit app/ui/changes.js, then publish")
        return

    if asked.only_try:
        commit = newest_commit()
        update, envelope, pages = make(commit, entry_of(commit)["name"], None, None)
        put(asked.only_try, envelope, pages, set())
        with open(os.path.join(asked.only_try, "key.pub"), "wb") as file:
            file.write(here("show", f"{commit}:app/update-key.pub"))
        print(f"publish: {len(pages)} page files for the Rust side {update['native']}, signed, in {asked.only_try}. Nothing was sent.")
        return

    needs = {"mac"} if asked.github else set()
    with alone():
        # Read under the lock: what was the newest commit before a wait for it may not be any more.
        commit = newest_commit()
        get_ready(commit)
        last, lacks = turn(commit, asked.release, FIRST, asked.switch, needs | {"windows"})
        if lacks & needs:
            ask_for_app(asked.again)
    waits = LONGEST
    if "windows" in lacks:
        # GitHub's Mac is at work meanwhile.
        began = time.time()
        bring_for_windows(commit)
        waits -= time.time() - began
        with alone():
            last, lacks = turn(commit, asked.release, last, asked.switch, needs)
    if not asked.github:
        if "mac" in lacks:
            print("publish: the Rust side has changed. Joey's app takes these pages once it is built on the Mac:", flush=True)
            print("  cd ~/Code/atlas_desktop_client && git pull --ff-only && tools/package-mac.sh --install", flush=True)
        return
    # GitHub's Macs are not always free, and one that is dropped while it waits says nothing here.
    for _ in range(max(1, int(waits // EVERY))):
        if not lacks & needs:
            return
        time.sleep(EVERY)
        with alone():
            last, lacks = turn(commit, asked.release, last, asked.switch, needs)
    if not lacks & needs:
        return
    stop("90 minutes, and no new app. See the Actions tab on GitHub. Run this again once it is built", NO_MAC)


if __name__ == "__main__":
    main()

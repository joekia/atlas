#!/usr/bin/env python3
"""Publishes ATLAS for Windows: first as ATLAS Canary, for Joey to try, and then as ATLAS. Runs on the NAS, which holds the key.

    tools/publish.py --canary update-72    that branch goes to ATLAS Canary, which has it a minute later
    tools/publish.py --go 3           Joey said GO to Canary 3: that very commit goes out as the next update of ATLAS
    tools/publish.py --release 3      Friday's idea (tools/release.py): sends nothing unless release 3 is the newest in app/ui/news.js
    tools/publish.py --untried        a repair that cannot wait for a Canary: the newest commit goes out as it is
    tools/publish.py --ready          for --untried: writes the next number, the version and today into the newest entry of the changelog
    tools/publish.py --try            makes and signs an update in a folder, and sends nothing

The flow is Joey's (Dec 27, 2026; hub/WORKFLOW.md beside this repository). ATLAS Canary is a second app beside ATLAS, with an
orange icon and its own identifier, settings and sign-in (app/canary.conf.json). It has updates of its own, on a branch of its
own, `canary`, numbered by themselves: Canary 1, 2, 3. Neither app takes the other's (engine/src/updates.rs, `Channel`).
A GO is for the whole commit. Nothing that came after it goes along, and what gets a NO GO is put right before the next Canary.

What has no GO yet stays on its branch, out of main: on a Friday main goes out by itself, with all that is in it. After the GO the
branch comes into main, and then --go sends it. This sees to it that a Canary has all of main in it, that nothing goes out of main
while a Canary without a GO is in it, and that a GO does not take out of ATLAS what a Friday brought since.

Every update is a drop with an entry in the changelog, app/ui/changes.js, which Settings shows at its top (Joey, Dec 25,
2026: "GOING FORWARD, ALL UPDATES WILL BE PRESENTED LIKE A DROP, WITH A CHANGELOG IN SETTINGS."). What is done is gathered
in one open entry on top, with "date": null, and so a Canary shows it. --go writes the number and the day in as the update goes
out, and then into main's changelog, which is to be committed. Entries under it that are not out yet either go into it: what goes
out together is one drop. After a Canary is out, what is new gets an entry of its own on top.

GitHub's main must hold the same first: what the app shows is what is on GitHub. tools/mirror.py sees to that, and this has it do
a pass before anything else. An update is update.json, signed, and each page file under the name of what is in it. The app
checks all of it (engine/src/updates.rs).

The app is built here on the NAS (Joey, Dec 26, 2026: "Yes, publish it"), from the commit that goes out, whenever GitHub has none
with its Rust side yet. It goes on the branch `windows-build` or `canary-build`, and out with the pages, as one update. When it
cannot be built, nothing is sent.

The Mac's app in Swift (swift/) does not take these. The one before it, made with Tauri like the one for Windows, got its last
update on Dec 26, 2026, and GitHub's Mac is not asked to build it any more: its minutes cost money.

One publisher at a time: each turn of making and sending holds a lock, the building does not. A session can so publish a small
fix meanwhile, and the one that waited then stops: its pages are older.

For tools/release.py: --commit sends nothing unless that is the newest commit still, and --switch FILE stops at the next
turn once the switch in that file is off, and then this ends with 4.

The key is ~/.config/atlas-desktop-client/update-key.pem. It is nowhere else. Without it no installed app takes
another update, and a new one has to be installed by hand (docs/WINDOWS.md).
"""
import argparse, contextlib, fcntl, functools, hashlib, importlib.util, io, itertools, json, os, re, shutil, signal, subprocess, sys, tempfile, time, zipfile

ROOT = os.path.realpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
HOME = os.path.expanduser("~")
COPY = os.path.join(HOME, "atlas-github")
KEY = os.path.join(HOME, ".config/atlas-desktop-client/update-key.pem")
WHO = ["-c", "user.name=ATLAS updates", "-c", "user.email=updates@atlas.invalid"]
LOCK = os.path.join(HOME, ".cache/atlas-desktop-client/publish.lock")
LIMIT = 300                         # seconds for one command. A dead connection would hang for hours, with the lock held
FOR_WINDOWS = os.path.join(HOME, ".cache/atlas-publish")    # where the app for Windows is built
WINDOWS_TAKES = 45 * 60             # seconds. It takes a few minutes, after the check that is running on the NAS
DOCKER = ["sudo", "-n", "docker"]
LEFT_BEHIND = 600                   # seconds: a git that is at work is done long before its lock file is this old
SWITCHED_OFF = 4
FIRST = object()                    # what a run saw at its turn before, when it had none

spec = importlib.util.spec_from_file_location("native_id", os.path.join(ROOT, "tools/native-id.py"))
native = importlib.util.module_from_spec(spec)
spec.loader.exec_module(native)


class Channel:
    """One of the two apps, and where its updates are on GitHub. `feed` is the copy of its branch that they are sent from."""

    def __init__(self, called, app, branch, build, program, feed):
        self.called, self.app, self.branch, self.build, self.program = called, app, branch, build, program
        self.feed = os.path.join(HOME, ".cache/atlas-desktop-client", feed)

    def pack(self, name):
        return f"{self.program.removesuffix('.exe').replace(' ', '-')}-windows-{name}.zip"


RELEASE = Channel("update", "local.atlas.desktop", "updates", "windows-build", "ATLAS.exe", "feed")
CANARY = Channel("Canary", "local.atlas.canary", "canary", "canary-build", "ATLAS Canary.exe", "feed-canary")
to = RELEASE                        # the one this run sends to


def stop(why, code=1):
    print(f"publish: {why}", file=sys.stderr, flush=True)
    sys.exit(code)


class NoWindows(Exception):
    """There is no app for Windows, and why."""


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
    for folder, _, names in os.walk(os.path.join(to.feed, ".git")):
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
    return run("git", "-C", to.feed, *what, **more)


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
    """Stops unless the changelog says what goes out now. A Canary shows the entry while it is still open. The changelog is one of the
    pages: with the same pages as before it is out already, and what goes out now is an app that was built once more."""
    if before and all(before[part] == update[part] for part in ("native", "pages")):
        return
    entry, version, number = entry_of(commit), version_of(commit), update["number"]
    if to is CANARY:
        if entry.get("date"):
            stop(f"the changelog has nothing open: its newest entry, {entry['name']}, is out. Write what is new on top of app/ui/changes.js, with \"date\": null, and commit that. Nothing was sent")
        return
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
    return bool(update and update["windows"] and has_release(update, number))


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
    """The copy of the channel's branch that everything is sent from."""
    if not os.path.isdir(os.path.join(to.feed, ".git")):
        run("git", "init", "-q", "-b", to.branch, to.feed)
        feed("remote", "add", "origin", copy("remote", "get-url", "origin").decode().strip())
    feed("config", "core.sshCommand", copy("config", "core.sshCommand").decode().strip())


def fetched():
    """Whether GitHub has updates of this channel. The newest are in the copy then."""
    if not feed("ls-remote", "origin", f"refs/heads/{to.branch}"):
        return False
    feed("fetch", "-q", "origin", f"+refs/heads/{to.branch}:refs/remotes/origin/{to.branch}")
    return True


def next_number():
    """The number the next update gets. Called with the lock held."""
    open_feed()
    return last_update()["number"] + 1 if fetched() else 1


def last_update(at=None):
    """The newest update, or the one a commit of the channel's branch brought."""
    held = feed("show", f"{at or f'origin/{to.branch}'}:update.json", fails=True)
    return json.loads(json.loads(held)["update"]) if held else None


def canaries():
    """Every Canary that is out, the newest first."""
    global to
    was, to = to, CANARY
    try:
        open_feed()
        return [one for one in map(last_update, feed("rev-list", f"origin/{to.branch}").decode().split()) if one] if fetched() else []
    finally:
        to = was


def holds(commit, other):
    """Whether this commit has the other one in it."""
    return here("merge-base", "--is-ancestor", other, commit, fails=True) is not None


def tried(number):
    """The commit of a Canary that is out. It has to be in main."""
    canary = next((one for one in canaries() if one["number"] == number), None)
    if not canary:
        stop(f"there is no Canary {number} on GitHub. Nothing was sent")
    commit = (here("rev-parse", "-q", "--verify", f"{canary['commit']}^{{commit}}", fails=True) or b"").decode().strip()
    if not commit or not holds("HEAD", commit):
        stop(f"Canary {number} was made from {canary['commit']}, which is not in main. Bring its branch into main first. Nothing was sent")
    return commit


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


# The app, which the NAS builds

@functools.lru_cache
def built_for_windows(name, version, there):
    """The app for Windows with this Rust side, once it is on GitHub. One that is not right counts as none, so that it is
    built again. `there`: the commit its branch is at on GitHub, or None."""
    path = to.pack(name)
    held = packed(to.build, path, name, there)
    try:
        held and look_through(held, name, version)
    except NoWindows as why:
        print(f"publish: the app for Windows on GitHub is not right: {why}", flush=True)
        return None
    return {"branch": to.build, "path": path, "sha256": sum_of(held)} if held else None


def look_through(held, name, version):
    """The look before it is signed (tools/mingw/look.py): a program for a 64-bit PC, of this version and this Rust side, that
    needs nothing Windows does not have."""
    try:
        with zipfile.ZipFile(io.BytesIO(held)) as pack:
            inside = pack.infolist()
            if [one.filename for one in inside] != [to.program] or inside[0].external_attr >> 16 & 0o170000 == 0o120000:
                raise NoWindows(f"it holds something beside {to.program}")
            program = pack.read(to.program)
    except zipfile.BadZipFile as why:
        raise NoWindows(f"it cannot be unpacked: {why}")
    with tempfile.TemporaryDirectory() as work:
        at = os.path.join(work, to.program)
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
            building = subprocess.Popen(["bash", os.path.join(work, "tools/nas-build-windows.sh"), zipped], cwd=work, env={**os.environ, "ATLAS_CARGO_CACHE": kept, "ATLAS_CHANNEL": "canary" if to is CANARY else ""},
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
    """Puts it on its branch. The one that the update on GitHub names stays beside it: until the next one is out, a PC may still be
    fetching that."""
    path = to.pack(name)
    kept = lambda what: feed("hash-object", "-w", "--stdin", given=what).decode().strip()
    rows = f"100644 blob {kept(held)}\t{path}\n100644 blob {kept(json.dumps({'native': name, 'path': path}).encode())}\tbuild.json\n"
    out = ((last_update() or {}).get("windows") or {}).get("path")
    if out and out != path:
        rows += (feed("ls-tree", f"origin/{to.build}", "--", out, fails=True) or b"").decode()
    tree = feed("mktree", given=rows.encode()).decode().strip()
    made = feed(*WHO, "commit-tree", tree, "-m", f"{to.program.removesuffix('.exe')} for Windows, {name}").decode().strip()
    feed("push", "-q", "--force", "origin", f"{made}:refs/heads/{to.build}")


def bring_for_windows(commit):
    """Has the app on GitHub, or stops and says why not."""
    name = native.native_id(commit)
    print(f"publish: building {to.program.removesuffix('.exe')} for Windows on the NAS", flush=True)
    os.makedirs(FOR_WINDOWS, exist_ok=True)
    with open(os.path.join(FOR_WINDOWS, "lock"), "w") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            stop("somebody else is building the app for Windows just now. Nothing was sent")
        try:
            held = build_for_windows(commit, name)
        except (NoWindows, OSError, subprocess.SubprocessError) as why:
            stop(f"the app for Windows could not be built: {why}. Nothing was sent")
        with alone():
            put_for_windows(held, name)


def make(commit, title, before, windows, changes=None):
    """`changes`: the changelog with this update's number and day in it, where the commit has it open still."""
    names = here("ls-tree", "-r", "--name-only", "-z", commit, "--", "app/ui").decode().split("\0")
    pages = {name.removeprefix("app/ui/"): here("show", f"{commit}:{name}") for name in names if name and not os.path.basename(name).startswith(".")}
    if changes:
        pages["changes.js"] = changes.encode()
    update = {
        "app": to.app, "format": 1, "number": before["number"] + 1 if before else 1,
        "made": time.strftime("%Y-%m-%dT%H:%M:%S%z")[:-2] + ":" + time.strftime("%z")[-2:],
        "commit": commit[:7], "title": title, "version": version_of(commit), "native": native.native_id(commit),
        "pages": {name: sum_of(held) for name, held in sorted(pages.items())}, "mac": None, "windows": windows,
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


def get_ready():
    """GitHub's main has to hold what main holds here."""
    run(sys.executable, "-B", os.path.join(ROOT, "tools/mirror.py"))
    copy("fetch", "-q", "origin")
    if copy("rev-parse", "origin/main:atlas_desktop_client", fails=True) != here("rev-parse", "HEAD^{tree}"):
        stop("GitHub's main does not hold what main holds here. See tools/mirror.py --state.")
    open_feed()


def still_on(switch):
    """tools/release.py's switch, read at each turn: whoever turns it off means the release under way too."""
    if switch:
        with open(switch) as file:
            if not json.load(file)["on"]:
                stop("the switch of tools/release.py is off", SWITCHED_OFF)


def turn(commit, release, last, switch=None, going=False):
    """Sends the update if GitHub does not have it yet. `last`: the newest one at this run's turn before, or FIRST. `going`: Joey
    said GO to this commit, whose changelog is still open. Returns the newest one now, and whether the app for it is there: without
    it nothing is sent."""
    there = dict(reversed(line.split("\t")) for line in feed("ls-remote", "origin", *(f"refs/heads/{name}" for name in (to.branch, to.build))).decode().splitlines())
    exists = fetched()
    if exists:
        feed("reset", "-q", "--hard", f"origin/{to.branch}")
    before = last_update() if exists else None
    if release and is_out(before, release):
        print(f"publish: release {release} is out, with update {before['number']}: {before['title']}", flush=True)
        return before, True
    if going and before and before["commit"] == commit[:7]:
        print(f"publish: it is out, as update {before['number']}: {before['title']}", flush=True)
        return before, True
    if going and before and not holds(commit, before["commit"]):
        stop(f"update {before['number']}, {before['title']}, is newer than that Canary, which would take it out of ATLAS again. Bring main into its branch, and send that as the next Canary. Nothing was sent")
    if to is RELEASE and not going:
        for one in canaries():
            if holds(commit, one["commit"]) and not (before and holds(before["commit"], one["commit"])):
                stop(f"main has Canary {one['number']} in it, {one['title']}, and Joey has not said GO to that. Take it out of main, or send it with --go. Nothing was sent")
    # This waited, and somebody else published. Their pages are newer than these.
    if last is not FIRST and before != last and (not before or before["commit"] != commit[:7]):
        what = f"{to.called} {before['number']}, {before['title']}" if before else f"the branch {to.branch} is gone"
        stop(f"somebody else was there meanwhile: {what}. Nothing older goes over it")
    windows = built_for_windows(native.native_id(commit), version_of(commit), there.get(f"refs/heads/{to.build}"))
    still_on(switch)
    changes = numbered(commit, before["number"] + 1 if before else 1) if going else None
    title = read_changes(changes)[0]["name"] if changes else entry_of(commit)["name"]
    update, envelope, pages = make(commit, title, before, windows, changes)
    if before and all(before.get(part) == update[part] for part in ("native", "pages", "windows")):
        if last is FIRST:
            print(f"publish: nothing has changed since {to.called} {before['number']}", flush=True)
        return before, True
    if not changes:
        has_entry(commit, update, before)
    if not windows:
        return before, False
    # What the last update named stays for one more: an app may be fetching it at this moment.
    put(to.feed, envelope, pages, set(before["pages"].values()) if before else set())
    feed("add", "-A")
    feed(*WHO, "commit", "-q", "-m", f"{to.called.capitalize()} {update['number']}: {title}")
    feed("push", "-q", "origin", f"HEAD:refs/heads/{to.branch}")
    feed("fetch", "-q", "origin", f"+refs/heads/{to.branch}:refs/remotes/origin/{to.branch}")
    if feed("show", f"origin/{to.branch}:update.json") != envelope:
        stop("GitHub does not hold what was sent")
    print(f"publish: {to.called} {update['number']} is out: {title}", flush=True)
    if changes:
        into_main(commit, changes)
    return update, True


def numbered(commit, number):
    """The changelog of a commit Joey said GO to, with the number and the day of the update it becomes."""
    try:
        return entered(here("show", f"{commit}:app/ui/changes.js").decode(), number, version_of(commit), time.strftime("%Y-%m-%d"))
    except ValueError as why:
        stop(f"the changelog of {commit[:7]}: {why}")


def into_main(commit, changes):
    """Writes what went out into the changelog of main. What was put on top of it since the Canary stays there, and stays open."""
    path, list_of = os.path.join(ROOT, "app/ui/changes.js"), lambda words: re.split(r"^const CHANGES = \[\s*", words, maxsplit=1, flags=re.M)[1]
    with open(path, encoding="utf-8") as file:
        words = file.read()
    was = list_of(here("show", f"{commit}:app/ui/changes.js").decode())
    if not words.endswith(was):
        print("publish: WRITE THE CHANGELOG BY HAND. In main the entry that went out was changed since the Canary. Give it its number and day in app/ui/changes.js, and commit that", flush=True)
        return
    with open(path, "w", encoding="utf-8") as file:
        file.write(words.removesuffix(was) + list_of(changes))
    print("publish: its number and day are in app/ui/changes.js now. Commit that", flush=True)


def main():
    global to
    parser = argparse.ArgumentParser()
    way = parser.add_mutually_exclusive_group()
    way.add_argument("--canary", nargs="?", const="HEAD", metavar="BRANCH", help="the newest commit of this branch, or of main, to ATLAS Canary")
    way.add_argument("--go", type=int, metavar="N", help="the commit of Canary N, to ATLAS: Joey said GO to it")
    way.add_argument("--release", type=int, metavar="N", help="Friday's idea: the newest one in app/ui/news.js has to be this one")
    way.add_argument("--untried", action="store_true", help="the newest commit, to ATLAS, without a Canary before it")
    way.add_argument("--ready", action="store_true", help="write the next number, the version and today into the newest entry of app/ui/changes.js")
    parser.add_argument("--try", dest="only_try", metavar="FOLDER", nargs="?", const=os.path.join(HOME, ".cache/atlas-desktop-client/feed-try"))
    parser.add_argument("--commit", help="send nothing unless this is still the newest commit")
    parser.add_argument("--switch", metavar="FILE", help="stop once the switch in this file of tools/release.py is off")
    asked = parser.parse_args()
    if not (asked.canary or asked.go or asked.release is not None or asked.untried or asked.ready or asked.only_try):
        parser.error("say what goes out: --canary, or --go with the number of the Canary Joey said GO to")
    to = CANARY if asked.canary else RELEASE

    def newest_commit():
        commit = (here("rev-parse", "-q", "--verify", f"{asked.canary or 'HEAD'}^{{commit}}", fails=True) or b"").decode().strip()
        if not commit:
            stop(f"there is no branch {asked.canary}. Nothing was sent")
        if not holds(commit, "HEAD"):
            stop(f"main has something that {asked.canary} has not. Bring main into it first. Nothing was sent")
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
        print(f"publish: the changelog is ready for update {number}, version {version}: {read_changes(words)[0]['name']}. Commit app/ui/changes.js, then publish with --untried")
        return

    if asked.only_try:
        commit = newest_commit()
        update, envelope, pages = make(commit, entry_of(commit)["name"], None, None)
        put(asked.only_try, envelope, pages, set())
        with open(os.path.join(asked.only_try, "key.pub"), "wb") as file:
            file.write(here("show", f"{commit}:app/update-key.pub"))
        print(f"publish: {len(pages)} page files for the Rust side {update['native']}, signed, in {asked.only_try}. Nothing was sent.")
        return

    with alone():
        get_ready()
        # Read under the lock: what was the newest commit before a wait for it may not be any more.
        commit = tried(asked.go) if asked.go else newest_commit()
        last, there = turn(commit, asked.release, FIRST, asked.switch, asked.go)
    if not there:
        bring_for_windows(commit)
        with alone():
            last, there = turn(commit, asked.release, last, asked.switch, asked.go)
        if not there:
            stop("the app for Windows that was built is not on GitHub. Nothing was sent")


if __name__ == "__main__":
    main()

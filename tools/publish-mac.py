#!/usr/bin/env python3
"""Publishes the Mac's ATLAS, the one in Swift: first as ATLAS Canary, for Joey to try, and then as ATLAS. Runs on the NAS, which holds the key.

    tools/publish-mac.py --look COMMIT     looks through what the Mac built from that commit, and sends nothing
    tools/publish-mac.py --canary COMMIT   that build goes to ATLAS Canary on the Mac (a branch will do: its newest commit)
    tools/publish-mac.py --go 3            Joey said GO to Mac Canary 3: the ATLAS built with it, from the same commit, goes out

The flow is the one of tools/publish.py, whose lock, key and copies of GitHub's branches this uses. What differs:

- The Mac builds, not the NAS. swift/canary.sh leaves both apps, zipped, and build.json, written last, in the folder
  atlas-for-mac/<the full commit>/ beside this repository. Both come from one commit and one build.
- Nothing is built anew for a GO. The sum of ATLAS.zip is noted with the Canary, and only the zip with that sum goes out: what was built
  beside the app Joey tried, and nothing that was put there later.
- The app is whole: an update has no pages, and `native` is the full commit.
- The two channels are the Mac's own, `mac` and `mac-canary`, with numbers of their own: Mac Canary 1, Mac update 1. The apps lie on
  `mac-build` and `mac-canary-build`, as one commit without a past, so that old ones do not pile up on GitHub.

A Canary may be on a branch only. For a GO its commit has to be in main, as for Windows.

No update goes out without its entry in the changelog (Joey, Dec 25, 2026). The Mac's is swift/changes.js, written like app/ui/changes.js. The
app has it inside, and it can't be changed after the build. So the newest entry has "date": null, the version, and the number that ATLAS
gets with a GO. The app shows the day from the update.

Apple's signature can't be checked here. The app does that before it puts a new one in place.
"""
import argparse, importlib.util, io, json, os, plistlib, posixpath, re, stat, sys, time, zipfile

spec = importlib.util.spec_from_file_location("publish", os.path.join(os.path.dirname(os.path.abspath(__file__)), "publish.py"))
publish = importlib.util.module_from_spec(spec)
spec.loader.exec_module(publish)
stop, here, feed = publish.stop, publish.here, publish.feed

CHANGES = "swift/changes.js"
MOST_APP = 100 * 1024 * 1024        # the most the app fetches (engine/src/updates.rs), and the most GitHub takes
MOST_INSIDE = 1024 * 1024 * 1024
A_COMMIT = re.compile(r"[0-9a-f]{40}")


class Channel(publish.Channel):
    """`part`: what build.json calls this app."""

    def __init__(self, called, app, branch, name, part):
        super().__init__(called, app, branch, f"{branch}-build", f"{name}.app", f"feed-{branch}")
        self.name, self.part = name, part

    def pack(self, commit):
        return f"{self.name.replace(' ', '-')}-mac-{commit[:12]}.zip"


RELEASE = Channel("Mac update", "local.atlas.swift", "mac", "ATLAS", "atlas")
CANARY = Channel("Mac Canary", "local.atlas.swift.canary", "mac-canary", "ATLAS Canary", "canary")


class NotRight(Exception):
    """What the Mac left is not what it should be, and why."""


def handed_over():
    """The folder the Mac leaves its builds in. It is beside the repository, also when this runs in a worktree of it."""
    inside = here("rev-parse", "--path-format=absolute", "--git-common-dir").decode().strip()
    return os.path.join(os.path.dirname(os.path.dirname(inside)), "atlas-for-mac")


def commit_of(name):
    commit = (here("rev-parse", "-q", "--verify", "--end-of-options", f"{name}^{{commit}}", fails=True) or b"").decode().strip()
    if not commit:
        stop(f"there is no {name} on the NAS. Nothing was sent")
    if not here("for-each-ref", "--contains", commit, "--count=1", "refs/heads"):
        stop(f"{commit[:7]} is on no branch on the NAS. Nothing was sent")
    return commit


def read_build(commit):
    """What the Mac says it built: build.json, which it writes last."""
    try:
        with open(os.path.join(handed_over(), commit, "build.json"), "rb") as file:
            held = file.read(65536)
    except FileNotFoundError:
        raise NotRight(f"the Mac has not handed over a build of {commit[:7]}. swift/canary.sh does that")
    try:
        told = json.loads(held)
        right = told["commit"] == commit and all(told[one.part]["name"] == f"{one.name}.zip" and re.fullmatch("[0-9a-f]{64}", told[one.part]["sha256"]) and type(told[one.part]["size"]) is int for one in (RELEASE, CANARY))
    except (ValueError, KeyError, TypeError):
        right = False
    if not right:
        raise NotRight("its build.json does not say what it should")
    return told


def read_app(channel, commit, told):
    """One of the two zips, once it is the one build.json tells of and the app in it is right. Returns the zip and the app's version."""
    with open(os.path.join(handed_over(), commit, f"{channel.name}.zip"), "rb") as file:
        held = file.read(MOST_APP + 1)
    if len(held) > MOST_APP:
        raise NotRight(f"{channel.name}.zip is over {MOST_APP // 1024 // 1024} MB")
    if (len(held), publish.sum_of(held)) != (told[channel.part]["size"], told[channel.part]["sha256"]):
        raise NotRight(f"{channel.name}.zip is not the one its build.json tells of. It may not have arrived whole")
    return held, look_through(held, channel, commit)


def look_through(held, channel, commit):
    """An app for this Mac alone at the top, with nothing that leads out of it, of this channel and this commit, and signed by somebody."""
    top = channel.program
    try:
        with zipfile.ZipFile(io.BytesIO(held)) as pack:
            inside = {one.filename: one for one in pack.infolist()}
            if sum(one.file_size for one in inside.values()) > MOST_INSIDE:
                raise NotRight(f"{channel.name}.zip holds too much")
            for name, one in inside.items():
                kind = stat.S_IFMT(one.external_attr >> 16)
                if name.split("/")[0] != top or ".." in name.split("/") or "\\" in name:
                    raise NotRight(f"{channel.name}.zip holds something beside {top}: {name[:80]!r}")
                if kind == stat.S_IFLNK:
                    leads = pack.read(one).decode()
                    if leads.startswith("/") or posixpath.normpath(posixpath.join(posixpath.dirname(name), leads)).split("/")[0] != top:
                        raise NotRight(f"a link in {top} leads out of it: {name[:80]!r}")
                elif kind not in (0, stat.S_IFREG, stat.S_IFDIR):
                    raise NotRight(f"{top} holds something that is no file: {name[:80]!r}")

            def part(name):
                if f"{top}/Contents/{name}" not in inside:
                    raise NotRight(f"{top} has no {name}")
                return pack.read(f"{top}/Contents/{name}")

            about = plistlib.loads(part("Info.plist"))
            if about.get("CFBundleIdentifier") != channel.app:
                raise NotRight(f"{top} says it is {about.get('CFBundleIdentifier')}, and not {channel.app}")
            if about.get("ATLASCommit") != commit or part("Resources/commit.txt").decode().strip() != commit:
                raise NotRight(f"{top} was not built from {commit[:7]}")
            program = part(f"MacOS/{about.get('CFBundleExecutable')}")
            # A 64-bit program for Apple's own chips, or one for both kinds of Mac.
            if program[:8] != bytes.fromhex("cffaedfe0c000001") and program[:4] != bytes.fromhex("cafebabe"):
                raise NotRight(f"the program in {top} is not one for this Mac")
            part("_CodeSignature/CodeResources")
            return about.get("CFBundleShortVersionString")
    except (zipfile.BadZipFile, plistlib.InvalidFileException, UnicodeDecodeError, ValueError) as why:
        raise NotRight(f"{channel.name}.zip cannot be read: {why}")


def entry_of(commit, number, version):
    """The changelog's entry for what goes out."""
    held = here("show", f"{commit}:{CHANGES}", fails=True)
    if held is None:
        raise NotRight(f"it has no changelog, {CHANGES}")
    try:
        entry = next(iter(publish.read_changes(held.decode())), None)
    except ValueError as why:
        raise NotRight(f"{CHANGES} cannot be read: {why}")
    if not entry or entry.get("date"):
        raise NotRight(f"the changelog has nothing open. Write what is new on top of {CHANGES}, with \"date\": null")
    if entry["update"] != number or entry.get("version") != version:
        raise NotRight(f"the newest entry in {CHANGES} is update {entry['update']}, version {entry.get('version')}, and what would go out with a GO is update {number}, version {version}")
    return entry


def newest(channel):
    """The channel's newest update, or None when it has none yet. This run sends to that channel from here on."""
    publish.to = channel
    publish.open_feed()
    return publish.last_update() if publish.fetched() else None


def canary_of(number):
    """Mac Canary N, and the build.json that lay beside it when it went out."""
    if newest(CANARY):
        for at in feed("rev-list", f"origin/{CANARY.branch}").decode().split():
            update = publish.last_update(at)
            if update and update["number"] == number:
                return update, json.loads(feed("show", f"{at}:build.json"))
    stop(f"there is no Mac Canary {number} on GitHub. Nothing was sent")


def put_app(channel, held, commit, before):
    """Puts the zip on its branch. The one the update on GitHub names stays beside it: a Mac may still be fetching that."""
    path = channel.pack(commit)
    kept = lambda what: feed("hash-object", "-w", "--stdin", given=what).decode().strip()
    rows = f"100644 blob {kept(held)}\t{path}\n"
    out = before and before["mac"]["path"]
    if out and out != path and feed("ls-remote", "origin", f"refs/heads/{channel.build}"):
        feed("fetch", "-q", "--depth=1", "origin", f"+refs/heads/{channel.build}:refs/remotes/origin/{channel.build}")
        rows += (feed("ls-tree", f"origin/{channel.build}", "--", out, fails=True) or b"").decode()
    tree = feed("mktree", given=rows.encode()).decode().strip()
    made = feed(*publish.WHO, "commit-tree", tree, "-m", f"{channel.name} for the Mac, {commit[:7]}").decode().strip()
    feed("push", "-q", "--force", "origin", f"{made}:refs/heads/{channel.build}")
    return {"branch": channel.build, "path": path, "sha256": publish.sum_of(held)}


def send(channel, commit, held, told, title, version, before):
    """The app first, and then the update that names it. Without the first there is no second."""
    now = time.strftime("%z")
    made = time.strftime("%Y-%m-%dT%H:%M:%S") + now[:-2] + ":" + now[-2:]
    # An app takes an update for older than itself when its commit was written after the update was made.
    if int(here("show", "-s", "--format=%ct", commit)) > time.time():
        stop(f"{commit[:7]} was written later than it is now. The clock of the Mac or of the NAS is wrong. Nothing was sent")
    number = before["number"] + 1 if before else 1
    if before:
        feed("reset", "-q", "--hard", f"origin/{channel.branch}")
    update = {"app": channel.app, "format": 1, "number": number, "made": made, "commit": commit, "title": title, "version": version, "native": commit, "pages": {},
              "mac": put_app(channel, held, commit, before)}
    words = json.dumps(update, ensure_ascii=False)
    envelope = json.dumps({"update": words, "signature": publish.sign(words.encode(), commit)}, ensure_ascii=False).encode()
    for name, what in (("update.json", envelope), ("build.json", json.dumps(told).encode())):
        with open(os.path.join(channel.feed, name), "wb") as file:
            file.write(what)
    feed("add", "update.json", "build.json")
    feed(*publish.WHO, "commit", "-q", "-m", f"{channel.called} {number}: {title}")
    feed("push", "-q", "origin", f"HEAD:refs/heads/{channel.branch}")
    feed("fetch", "-q", "origin", f"+refs/heads/{channel.branch}:refs/remotes/origin/{channel.branch}")
    if feed("show", f"origin/{channel.branch}:update.json") != envelope:
        stop("GitHub does not hold what was sent")
    print(f"publish-mac: {channel.called} {number} is out: {title}", flush=True)


def look(commit, number):
    """Both apps and the changelog. A Canary has to have an ATLAS beside it that could go out."""
    told = read_build(commit)
    held, version = read_app(CANARY, commit, told)
    if read_app(RELEASE, commit, told)[1] != version:
        raise NotRight("its two apps are not of the same version")
    return told, held, entry_of(commit, number, version)["name"], version


def canary(commit, sends):
    out = newest(RELEASE)
    if out and not publish.holds(commit, out["commit"]):
        stop(f"Mac update {out['number']}, {out['title']}, is not in {commit[:7]}, which would take it out again. Nothing was sent")
    told, held, title, version = look(commit, out["number"] + 1 if out else 1)
    if not sends:
        print(f"publish-mac: the build of {commit[:7]} is right: {title}. Nothing was sent")
        return
    before = newest(CANARY)
    if before and before["commit"] == commit:
        print(f"publish-mac: it is out, as Mac Canary {before['number']}: {before['title']}")
        return
    send(CANARY, commit, held, told, title, version, before)


def go(number):
    update, told = canary_of(number)
    commit = update["commit"]
    if here("merge-base", "--is-ancestor", commit, "refs/heads/main", fails=True) is None:
        stop(f"Mac Canary {number} was made from {commit[:7]}, which is not in main. Bring its branch into main first. Nothing was sent")
    before = newest(RELEASE)
    if before and before["commit"] == commit:
        print(f"publish-mac: it is out, as Mac update {before['number']}: {before['title']}")
        return
    if before and not publish.holds(commit, before["commit"]):
        stop(f"Mac update {before['number']}, {before['title']}, is newer than that Canary, which would take it out of ATLAS again. Nothing was sent")
    held, version = read_app(RELEASE, commit, told)     # by the sums of the day of the Canary
    send(RELEASE, commit, held, told, entry_of(commit, before["number"] + 1 if before else 1, version)["name"], version, before)


def main():
    parser = argparse.ArgumentParser()
    way = parser.add_mutually_exclusive_group(required=True)
    way.add_argument("--look", metavar="COMMIT", help="look through the Mac's build of this commit, and send nothing")
    way.add_argument("--canary", metavar="COMMIT", help="the Mac's build of this commit, or of a branch's newest, to ATLAS Canary on the Mac")
    way.add_argument("--go", type=int, metavar="N", help="the ATLAS built with Mac Canary N: Joey said GO to it")
    asked = parser.parse_args()
    publish.to = RELEASE if asked.go is not None else CANARY
    with publish.alone():
        try:
            if asked.go is not None:
                publish.get_ready()
                go(asked.go)
            else:
                canary(commit_of(asked.look or asked.canary), sends=bool(asked.canary))
        except (NotRight, FileNotFoundError) as why:
            stop(f"{why}. Nothing was sent")


if __name__ == "__main__":
    main()

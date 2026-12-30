#!/usr/bin/env python3
"""Checks tools/publish-mac.py with small repositories, a pretend GitHub in a folder, a key made for this, and builds that hold
nothing real. Sends nothing, and takes a few seconds.

    python3 tools/check-publish-mac.py
"""
import contextlib, hashlib, importlib.util, io, json, os, plistlib, shutil, stat, subprocess, sys, zipfile

# The small repositories and the ways to work with them are those of tools/check-release.py: all of it that stands before its first check.
at = os.path.join(os.path.dirname(os.path.abspath(__file__)), "check-release.py")
__file__ = at
with open(at) as file:
    exec(compile(file.read().split("\nfirst_home()\n")[0], at, "exec"))

PROGRAM = bytes.fromhex("cffaedfe0c000001") + b"a program"
first_home()


def mac_drop(number, name, date=None, version="0.2.0"):
    return {"update": number, "version": version, "date": date, "name": name, "new": ["What is new."], "better": []}


def app(name, identifier, built, more=(), without=None, program=PROGRAM, version="0.2.0", extra=b""):
    """A zip as the Mac makes it. `more`: other things to put in, as (name, held, kind)."""
    top, made = f"{name}.app/Contents", io.BytesIO()
    about = {"CFBundleIdentifier": identifier, "ATLASCommit": built, "CFBundleExecutable": "ATLAS", "CFBundleShortVersionString": version}
    parts = {f"{top}/Info.plist": plistlib.dumps(about), f"{top}/Resources/commit.txt": built.encode() + b"\n", f"{top}/MacOS/ATLAS": program + extra, f"{top}/_CodeSignature/CodeResources": b"signed"}
    with zipfile.ZipFile(made, "w") as pack:
        for at, held in parts.items():
            if at != f"{top}/{without}":
                pack.writestr(at, held)
        for at, held, kind in more:
            one = zipfile.ZipInfo(at)
            one.external_attr = (kind | 0o755) << 16
            pack.writestr(one, held)
    return made.getvalue()


class Mac(Place):
    def __init__(self, name):
        super().__init__(name)
        shutil.copy(os.path.join(ROOT, "tools/publish-mac.py"), os.path.join(self.live, "tools/publish-mac.py"))
        git(self.live, "add", "tools/publish-mac.py")
        git(self.live, "commit", "-q", "-m", "The Mac's publisher")
        self.tool = self.load("publish-mac")
        git(self.live, "branch", "swift/first-run")

    def work(self, words, *drops, branch="swift/first-run"):
        """A commit on the Swift branch, with this changelog. main stays where it is."""
        git(self.live, "checkout", "-q", branch)
        made = commit(self.live, {"swift/a.swift": words, "swift/changes.js": changes(*drops)}, words)
        git(self.live, "checkout", "-q", "main")
        return made

    def hand_over(self, built, canary=None, atlas=None, told=None):
        folder = os.path.join(self.home, "nas/atlas-for-mac", built)
        os.makedirs(folder, exist_ok=True)
        zips = {"atlas": ("ATLAS.zip", atlas or app("ATLAS", "local.atlas.swift", built)), "canary": ("ATLAS Canary.zip", canary or app("ATLAS Canary", "local.atlas.swift.canary", built))}
        for name, held in zips.values():
            with open(os.path.join(folder, name), "wb") as file:
                file.write(held)
        about = {"commit": built, **{part: {"name": name, "sha256": hashlib.sha256(held).hexdigest(), "size": len(held)} for part, (name, held) in zips.items()}, **(told or {})}
        write(folder, "build.json", json.dumps(about))
        return folder

    def run(self, *what):
        said, code, before = io.StringIO(), 0, sys.argv
        sys.argv = ["publish-mac.py", *what]
        try:
            with contextlib.redirect_stdout(said), contextlib.redirect_stderr(said):
                self.tool.main()
        except SystemExit as end:
            code = end.code
        finally:
            sys.argv = before
        return code or 0, said.getvalue()

    def into_main(self):
        git(self.live, "merge", "-q", "--no-ff", "-m", "Joey said GO", "swift/first-run")

    def fetched(self, branch):
        """What an app would get: the zip its update names, by its sum."""
        about = self.update(branch)["mac"]
        held = subprocess.run(["git", "-C", self.github, "show", f"{about['branch']}:{about['path']}"], capture_output=True, check=True).stdout
        return held if hashlib.sha256(held).hexdigest() == about["sha256"] else None

    def branches(self):
        return git(self.github, "for-each-ref", "--format=%(refname:short)", "refs/heads").split()

    def refused(self, what, words, *asked):
        code, said = self.run(*asked)
        check(what, code == 1 and words in said and "Nothing was sent" in said and self.branches() == self.are, (code, said, self.branches()))


print("-- a Canary, a GO, and the next one")
the = Mac("flow")
one = the.work("one", mac_drop(1, "Updates by itself"))
the.are = the.branches()
the.refused("nothing goes out before the Mac handed over a build", "has not handed over a build", "--canary", one)
folder = the.hand_over(one)
code, said = the.run("--look", "swift/first-run")
check("--look finds it right, and sends nothing", code == 0 and "is right: Updates by itself. Nothing was sent" in said and the.branches() == the.are, said)
code, said = the.run("--canary", "swift/first-run")
canary = the.update("mac-canary")
check("it goes to ATLAS Canary, as Mac Canary 1", code == 0 and "Mac Canary 1 is out: Updates by itself" in said and canary["number"] == 1, said)
check("  the update is as the app reads it", {key: canary[key] for key in ("app", "format", "commit", "native", "pages", "title", "version")} == {"app": "local.atlas.swift.canary", "format": 1, "commit": one, "native": one, "pages": {}, "title": "Updates by itself", "version": "0.2.0"} and "windows" not in canary, canary)
check("  made has its offset", canary["made"][19] in "+-" and canary["made"][-3] == ":" and len(canary["made"]) == 25, canary["made"])
check("  the app is on a branch of its own, and whole", canary["mac"]["branch"] == "mac-canary-build" and the.fetched("mac-canary") == open(os.path.join(folder, "ATLAS Canary.zip"), "rb").read())
envelope = json.loads(git(the.github, "show", "mac-canary:update.json"))
write(the.home, "said", envelope["update"])
with open(os.path.join(the.home, "signed"), "wb") as file:
    file.write(bytes.fromhex(envelope["signature"]))
key = os.path.join(the.home, ".config/atlas-desktop-client/update-key.pem")
verified = subprocess.run(["openssl", "pkeyutl", "-verify", "-rawin", "-inkey", key, "-in", os.path.join(the.home, "said"), "-sigfile", os.path.join(the.home, "signed")], capture_output=True)
check("  and signed", verified.returncode == 0, verified.stderr)
check("nothing of Windows' was touched", set(the.branches()) - set(the.are) == {"mac-canary", "mac-canary-build"}, the.branches())
check("a second time it is out already", "it is out, as Mac Canary 1" in the.run("--canary", one)[1] and the.update("mac-canary")["number"] == 1)
the.are = the.branches()
the.refused("no GO for a commit that is not in main", "not in main", "--go", "1")
the.into_main()
the.refused("no GO for a Canary there never was", "there is no Mac Canary 7", "--go", "7")
right = open(os.path.join(folder, "ATLAS.zip"), "rb").read()
the.hand_over(one, atlas=app("ATLAS", "local.atlas.swift", one, extra=b", another one"))
the.refused("an ATLAS that was put there after the Canary does not go out, whatever build.json says now", "not the one its build.json tells of", "--go", "1")
the.hand_over(one, atlas=right)
code, said = the.run("--go", "1")
out = the.update("mac")
check("with a GO the ATLAS beside it goes out, as Mac update 1", code == 0 and out["number"] == 1 and out["app"] == "local.atlas.swift" and out["commit"] == one and the.fetched("mac") == right, said)
check("a second GO sends nothing", "it is out, as Mac update 1" in the.run("--go", "1")[1] and the.update("mac")["number"] == 1)

old = the.work("aside", mac_drop(2, "Aside"))
git(the.live, "branch", "aside", old)
two = the.work("two", mac_drop(2, "Second"), mac_drop(1, "Updates by itself", "2026-12-30"))
the.hand_over(two)
code, said = the.run("--canary", two)
check("the next is Mac Canary 2, and ATLAS stays where it is", code == 0 and the.update("mac-canary")["number"] == 2 and the.update("mac")["number"] == 1, said)
kept = git(the.github, "ls-tree", "--name-only", "mac-canary-build").split("\n")
check("  the app before it is there for who still fetches it", len(kept) == 2 and the.fetched("mac-canary"), kept)
three = the.work("three", mac_drop(2, "Third"))
the.hand_over(three)
the.run("--canary", three)
kept = git(the.github, "ls-tree", "--name-only", "mac-canary-build").split("\n")
check("  and the one before that is not", len(kept) == 2 and not any(one[:12] in name for name in kept), kept)
check("  the apps have no past on GitHub, the updates have", git(the.github, "rev-list", "--count", "mac-canary-build") == "1" and git(the.github, "rev-list", "--count", "mac-canary") == "3")
the.into_main()
code, said = the.run("--go", "3")
check("a GO to Mac Canary 3 is Mac update 2", code == 0 and the.update("mac")["number"] == 2 and the.update("mac")["title"] == "Third", said)
the.are = the.branches()
the.refused("a GO to an older Canary would take something out again", "is newer than that Canary", "--go", "2")

print("-- what is refused")
git(the.live, "checkout", "-q", "-b", "side", one)
side = the.work("side", mac_drop(3, "Side"), branch="side")
the.hand_over(side)
the.refused("a Canary without the newest update of ATLAS in it", "would take it out again", "--canary", side)
the.refused("a branch there is not", "there is no nowhere", "--canary", "nowhere")
git(the.live, "checkout", "-q", "--detach", "swift/first-run")
loose = commit(the.live, {"swift/a.swift": "loose"}, "Loose")
git(the.live, "checkout", "-q", "main")
the.refused("a commit on no branch", "is on no branch", "--canary", loose)
for what, words, drops in (("no open entry in the changelog", "has nothing open", [mac_drop(3, "Out", "2027-01-01")]), ("an entry with another number", "is update 4, version 0.2.0", [mac_drop(4, "Fourth")]),
                           ("an entry with another version", "version 0.3.0", [mac_drop(3, "Third", version="0.3.0")]), ("an empty changelog", "has nothing open", [])):
    built = the.work(what, *drops)
    the.hand_over(built)
    the.refused(what, words, "--canary", built)
four = the.work("four", mac_drop(3, "Fourth"))
name, link, plain = "ATLAS Canary", stat.S_IFLNK, stat.S_IFREG
make = lambda **how: app(name, how.pop("identifier", "local.atlas.swift.canary"), how.pop("built", four), **how)
for what, words, held in (
        ("ATLAS in the place of Canary", "and not local.atlas.swift.canary", make(identifier="local.atlas.swift")),
        ("an app from another commit", "was not built from", make(built=three)),
        ("something beside the app", "holds something beside", make(more=[("__MACOSX/a", b"", plain)])),
        ("a way out of the app", "holds something beside", make(more=[(f"{name}.app/../../a", b"", plain)])),
        ("a link that leads out", "leads out of it", make(more=[(f"{name}.app/Contents/a", b"../../a", link)])),
        ("a link to the Mac's own files", "leads out of it", make(more=[(f"{name}.app/Contents/a", b"/etc", link)])),
        ("something that is no file", "that is no file", make(more=[(f"{name}.app/Contents/a", b"", stat.S_IFIFO)])),
        ("an app nobody signed", "has no _CodeSignature/CodeResources", make(without="_CodeSignature/CodeResources")),
        ("an app without its commit", "has no Resources/commit.txt", make(without="Resources/commit.txt")),
        ("an app without a program", "has no MacOS/ATLAS", make(without="MacOS/ATLAS")),
        ("a program for another computer", "is not one for this Mac", make(program=b"MZ")),
        ("two apps of two versions", "not of the same version", make(version="0.3.0")),
        ("what is no zip", "cannot be read", b"no zip")):
    the.hand_over(four, canary=held)
    the.refused(what, words, "--canary", four)
folder = the.hand_over(four)
with open(os.path.join(folder, "ATLAS.zip"), "ab") as file:
    file.write(b"more")
the.refused("a zip that is not the one build.json tells of", "may not have arrived whole", "--canary", four)
the.hand_over(four, told={"commit": three})
the.refused("a build.json of another commit", "does not say what it should", "--canary", four)
write(folder, "build.json", "{")
the.refused("half a build.json", "does not say what it should", "--canary", four)
the.hand_over(four, canary=make(more=[(f"{name}.app/Contents/Frameworks/A", b"../MacOS/ATLAS", link)]))
code, said = the.run("--canary", four)
check("a link inside the app is as it should be", code == 0 and the.update("mac-canary")["number"] == 4, said)

print("check-publish-mac: all good" if not bad else f"check-publish-mac: {bad} wrong")
sys.exit(bool(bad))

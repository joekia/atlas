#!/usr/bin/env python3
"""Checks tools/release.py and tools/publish.py with small repositories, a pretend GitHub in a folder, a key made for
this and a home folder of its own. Sends nothing, installs nothing, and takes well under a minute.

    python3 tools/check-release.py
"""
import atexit, contextlib, datetime, fcntl, hashlib, importlib.util, io, json, os, plistlib, shutil, signal, subprocess, sys, tempfile, time, types, zipfile

sys.dont_write_bytecode = True
ROOT = os.path.realpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
TMP = os.path.realpath(tempfile.mkdtemp(prefix="check-release-"))
atexit.register(shutil.rmtree, TMP, True)
WHO = ["-c", "user.name=T", "-c", "user.email=t@example.org", "-c", "init.defaultBranch=main", "-c", "protocol.file.allow=always"]
FRI, SAT, NEXT = "2027-01-01", "2027-01-02", "2027-01-08"
bad = 0

os.environ["PYTHONDONTWRITEBYTECODE"] = "1"
# A pretend docker: it writes down what it was asked, and names the containers in the file beside it once. It is run
# through sh, because /tmp on the NAS holds no programs.
DOCKER = os.path.join(TMP, "docker")
with open(DOCKER, "w") as file:
    file.write('echo "$*" >> "$0.asked"\n[ "$1" != ps ] || { cat "$0.there" 2>/dev/null; rm -f "$0.there"; }\n')


# A pretend build of the app for Windows, and a pretend look at it. It writes down what was in the engine it was built from.
# With a file in its home it fails, hangs, or packs something that is not right.
BUILD_WINDOWS = """HERE="$(cd "$(dirname "$0")/.." && pwd)"
[ ! -f "$HOME/windows-fails" ] || { echo "building"; echo "the disk is full"; exit 1; }
[ ! -f "$HOME/windows-hangs" ] || sleep 60
name="$(python3 -B "$HERE/tools/native-id.py" HEAD)"
[ ! -f "$HOME/windows-wrong" ] || name=other
cat "$HERE/engine/src/lib.rs" >> "$HOME/windows-built"
basename "$ATLAS_CARGO_CACHE" > "$HOME/windows-cache"
python3 -c 'import sys, zipfile; zipfile.ZipFile(sys.argv[1], "w").writestr("ATLAS.exe", "MZ " + sys.argv[2])' "$1" "$name"
"""
LOOK = """import sys
held = open(sys.argv[1], "rb").read()
if held != f"MZ {sys.argv[2]}".encode() or sys.argv[3] != "0.1.0":
    sys.exit("look: it was built from another Rust side")
"""


def check(what, good, got=""):
    global bad
    print(f"{'ok ' if good else 'BAD'}  {what}{'' if good else f'  {got}'}", flush=True)
    bad += not good


def git(where, *what, fails=False):
    done = subprocess.run(["git", *WHO, "-C", where, *what], capture_output=True, text=True)
    if done.returncode and not fails:
        raise SystemExit(f"check-release: git {' '.join(what)}: {done.stderr}")
    return done.stdout.strip() if not done.returncode else None


def write(where, name, words):
    at = os.path.join(where, name)
    os.makedirs(os.path.dirname(at), exist_ok=True)
    with open(at, "w") as file:
        file.write(words)


def read(where, name):
    with open(os.path.join(where, name)) as file:
        return file.read()


def commit(where, files, message):
    for name, words in files.items():
        write(where, name, words)
    git(where, "add", *files)
    git(where, "commit", "-q", "-m", message)
    return git(where, "rev-parse", "HEAD")


def entry(number, date=None):
    return {"release": number, "date": date, "name": f"Idea {number}", "line": "What it does.", "where": "Where it is.", "go": "song", "drawing": "one", "fixed": []}


def news(*entries):
    return '// What is new. "date": null is filled in on the day.\nconst NEWS = ' + json.dumps(entries, indent=2) + ";\n"


def drop(number, date=None, name="First"):
    return {"update": number, "version": "0.1.0", "date": date, "name": name, "new": ["What is new."], "better": []}


def changes(*entries):
    return "// The changelog.\nconst CHANGES = " + json.dumps(entries, indent=2) + ";\n"


# The small repositories. Each part below gets a copy of them.

def first_home():
    home, github = os.path.join(TMP, "first"), os.path.join(TMP, "first/github.git")
    atlas, live = (os.path.join(home, "nas", part) for part in ("atlas", "atlas_desktop_client"))
    key = os.path.join(home, ".config/atlas-desktop-client/update-key.pem")
    for folder in (atlas, live, os.path.dirname(key)):
        os.makedirs(folder)
    subprocess.run(["openssl", "genpkey", "-algorithm", "ed25519", "-out", key], check=True, capture_output=True)
    os.chmod(key, 0o600)
    public = subprocess.run(["openssl", "pkey", "-in", key, "-pubout", "-outform", "DER"], check=True, capture_output=True).stdout[-32:].hex()
    for part in (atlas, live):
        git(part, "init", "-q", "-b", "main")
    commit(atlas, {"server/a.py": "one\n"}, "Atlas starts")
    tools = {f"tools/{name}": read(ROOT, f"tools/{name}") for name in ("publish.py", "release.py", "mirror.py", "native-id.py", "github/mac-app.yml")}
    tools.update({"tools/nas-build-windows.sh": BUILD_WINDOWS, "tools/mingw/look.py": LOOK})
    commit(live, {**tools, ".gitignore": "*.log\n", "app/ui/index.html": "one\n", "app/ui/other.js": "one\n", "app/ui/news.js": news(), "app/ui/changes.js": changes(), "engine/src/lib.rs": "one\n",
                  "app/tauri.conf.json": '{"version": "0.1.0"}\n', "app/update-key.pub": public + "\n"}, "Desktop starts")
    # Two ideas, the second built on the first, as the plan has it.
    git(live, "checkout", "-q", "-b", "ideas/01")
    commit(live, {"app/ui/news.js": news(entry(1)), "app/ui/one.js": "one\n", "app/ui/index.html": "one, with idea 1\n"}, "Idea 1")
    git(live, "checkout", "-q", "-b", "ideas/02")
    commit(live, {"app/ui/news.js": news(entry(2), entry(1)), "app/ui/two.js": "two\n"}, "Idea 2")
    git(live, "checkout", "-q", "main")
    git(home, "init", "-q", "--bare", "-b", "main", github)
    git(home, "clone", "-q", github, os.path.join(home, "atlas-github"))
    copy = os.path.join(home, "atlas-github")
    commit(copy, {".github/workflows/mac-app.yml": read(ROOT, "tools/github/mac-app.yml")}, "Workflow")
    for part in (atlas, live):
        git(copy, "subtree", "add", "-q", f"--prefix={os.path.basename(part)}", part, "main")
    git(copy, "push", "-q", "origin", "HEAD:main")


class Place:
    """A copy of all that, with its own tools loaded from it. HOME is the copy, so nothing real is in reach."""

    def __init__(self, name):
        self.home = os.path.join(TMP, name)
        shutil.copytree(os.path.join(TMP, "first"), self.home)
        self.live, self.github = os.path.join(self.home, "nas/atlas_desktop_client"), os.path.join(self.home, "github.git")
        git(os.path.join(self.home, "atlas-github"), "remote", "set-url", "origin", self.github)
        git(os.path.join(self.home, "atlas-github"), "config", "core.sshCommand", "false")
        os.environ["HOME"] = self.home
        os.environ.pop("XDG_CONFIG_HOME", None)
        self.release, self.publish = self.load("release"), self.load("publish")
        self.release.DOCKER = self.publish.DOCKER = ["sh", DOCKER]
        self.release.CALM_WITHIN = 0        # this NAS may be busy just now
        self.sent, self.answers, self.commits = [], [], []
        self.pushes, copy = [], self.publish.copy

        def seen(*what, **more):
            if what[0] == "push":
                self.pushes.append(what[1:])
            return copy(*what, **more)
        self.publish.copy = seen

    def load(self, name, where=None):
        spec = importlib.util.spec_from_file_location(name, os.path.join(where or self.live, f"tools/{name}.py"))
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        return module

    # The releases, with a clock of our own, pretend checks and, mostly, a pretend publish.py

    def releases(self, day=FRI, hour=10, checks=(), really=False):
        def pretend(what):
            self.sent.append(what[:what.index("--commit")])
            self.commits.append(what[what.index("--commit") + 1])
            ended, said, *asked = self.answers.pop(0) if self.answers else (0, "out")
            return ended, said, bool(asked)
        clock = datetime.datetime.fromisoformat(f"{day}T{hour:02}:00:03")
        return self.release.Releases(lambda: clock, [["sh", "-c", words] for words in checks or ["true"]], self.release.publish if really else pretend)

    def one(self, *more, **how):
        return self.releases(*more, **how).run()

    def state(self):
        return self.releases().read()

    def main(self):
        return git(self.live, "rev-parse", "main")

    def set_out(self, *numbers):
        self.releases().switch(True)
        for number in numbers:
            self.releases().ready(number, f"ideas/{number:02}")
        return self

    def tidy(self):
        return not os.path.exists(os.path.join(self.home, "atlas-ideas/friday")) and len(git(self.live, "worktree", "list").split("\n")) == 1

    def gathered(self, files, message, *drops):
        """A commit on main with these entries in the changelog."""
        return commit(self.live, {**files, "app/ui/changes.js": changes(*drops)}, message)

    # publish.py itself, with its waiting taken out: `meanwhile` is what happens at each sleep

    def run_publish(self, *what, meanwhile=lambda turn: None):
        turns = []

        def sleep(seconds):
            turns.append(seconds)
            meanwhile(len(turns))
        self.publish.time = types.SimpleNamespace(sleep=sleep, strftime=time.strftime, time=time.time)
        self.publish.LONGEST = 5 * self.publish.EVERY
        said, code, before = io.StringIO(), 0, sys.argv
        sys.argv = ["publish.py", *what]
        try:
            with contextlib.redirect_stdout(said), contextlib.redirect_stderr(said):
                self.publish.main()
        except SystemExit as end:
            code = end.code
        finally:
            sys.argv = before
        return code or 0, said.getvalue()

    def update(self):
        held = git(self.github, "show", "updates:update.json", fails=True)
        return json.loads(json.loads(held)["update"]) if held else None

    def build_app(self, commit="HEAD"):
        """What GitHub's Mac does: an app with this Rust side's name in it, on the branch mac-build."""
        name = self.publish.native.native_id(git(self.live, "rev-parse", commit))
        work = tempfile.mkdtemp(dir=self.home)
        with zipfile.ZipFile(os.path.join(work, f"ATLAS-{name}.zip"), "w") as pack:
            pack.writestr("ATLAS.app/Contents/Info.plist", plistlib.dumps({"CFBundleIdentifier": "local.atlas.desktop", "CFBundleShortVersionString": "0.1.0"}))
            pack.writestr("ATLAS.app/Contents/MacOS/ATLAS", bytes.fromhex("cffaedfe0c000001") + name.encode())
        write(work, "build.json", json.dumps({"native": name, "path": f"ATLAS-{name}.zip"}))
        git(work, "init", "-q", "-b", "mac-build")
        git(work, "add", ".")
        git(work, "commit", "-q", "-m", f"Built in {work}")
        git(work, "push", "-q", "--force", self.github, "mac-build")


first_home()

print("-- when it does nothing")
the = Place("quiet")
start = the.main()
check("off until somebody turns it on", the.one() == (True, None) and not the.state()["on"])
the.releases().ready(1, "ideas/01")
check("switched off, with one ready: nothing", the.one() == (True, None) and the.main() == start)
the.releases().switch(True)
check("not a Friday: nothing", the.one(SAT) == (True, None) and the.one("2026-12-31") == (True, None))
check("a Friday before ten and from eight in the evening: nothing", the.one(hour=9) == (True, None) and the.one(hour=20) == (True, None))
check("  and main has not moved, and nothing was sent", the.main() == start and not the.sent)
the = Place("empty")
the.releases().switch(True)
check("nothing ready: nothing", the.one() == (True, None) and not the.sent)

print("-- what may be called ready")
the = Place("ready")
for what, number, branch in (("a branch that is not there", 1, "ideas/09"), ("a number whose branch has another entry", 1, "ideas/02"), ("a branch without an entry", 1, "main"), ("one that would skip a release", 2, "ideas/02")):
    try:
        the.releases().ready(number, branch)
        check(f"refused: {what}", False)
    except the.release.Refused as why:
        check(f"refused: {what}", not the.state()["ready"], why)
the.releases().ready(1, "ideas/01")
the.releases().ready(2, "ideas/02")
check("two in a row are fine, with their exact commits", [one["commit"] for one in the.state()["ready"].values()] == [git(the.live, "rev-parse", f"ideas/0{n}") for n in (1, 2)])
git(the.live, "checkout", "-q", "ideas/01")
commit(the.live, {"app/ui/news.js": "const NEWS = [oops];\n"}, "Slip")
git(the.live, "checkout", "-q", "main")
try:
    the.releases().ready(1, "ideas/01")
    check("refused: a news.js that cannot be read", False)
except the.release.Refused:
    check("refused: a news.js that cannot be read", True)

print("-- good Fridays")
the = Place("good").set_out(1, 2)
recorded = git(the.live, "rev-parse", "ideas/01")
git(the.live, "checkout", "-q", "ideas/01")
commit(the.live, {"app/ui/late.js": "half built\n"}, "Added after it was called ready")
git(the.live, "checkout", "-q", "main")
start = commit(the.live, {"app/ui/other.js": "two\n"}, "A small fix on main")
# Loose files of all kinds, none of them in the way.
write(the.live, "app/ui/other.js", "two, and half a thought\n")
write(the.live, "docs/new.md", "loose\n")
write(the.live, "x.log", "ignored\n")
write(the.live, "engine/src/lib.rs", "staged\n")
git(the.live, "add", "engine/src/lib.rs")
loose = ("app/ui/other.js", "docs/new.md", "x.log", "engine/src/lib.rs")
before = {name: (read(the.live, name), os.stat(os.path.join(the.live, name)).st_mtime_ns) for name in loose}
seen = os.path.join(the.home, "seen")
good, said = the.one(checks=[f'pwd > {seen}; echo "$ATLAS_CARGO_CACHE" >> {seen}; cat app/ui/other.js app/ui/one.js >> {seen}; git status --porcelain >> {seen}', "[ engine/src/lib.rs -nt /proc/self ]"])
check("release 1 goes out", good and the.sent == [["--release", "1", "--github"]] and "Release 1, Idea 1, is out" in said, said)
check("main is one merge of the recorded commit and the newest main", git(the.live, "log", "-1", "--format=%P", "main").split() == [start, recorded])
check("  so what came on the branch later is not in it", not os.path.exists(os.path.join(the.live, "app/ui/late.js")) and os.path.exists(os.path.join(the.live, "app/ui/one.js")))
check("the checks ran in a worktree of its own, on the merge, with a build folder of their own", read(the.home, "seen").split("\n") == [os.path.join(the.home, "atlas-ideas/friday"), os.path.join(the.home, ".cache/atlas-ideas"), "two", "one", ""], read(the.home, "seen"))
check("the day is in its entry, and only there", read(the.live, "app/ui/news.js") == news(entry(1)).replace('"date": null,\n', f'"date": "{FRI}",\n'))
check("loose files that are not in the way are as they were, to the byte", before == {name: (read(the.live, name), os.stat(os.path.join(the.live, name)).st_mtime_ns) for name in loose})
check("  and what was staged still is", git(the.live, "diff", "--cached", "--name-only") == "engine/src/lib.rs")
check("the commit has a name and nobody's address", git(the.live, "log", "-1", "--format=%s|%ae", "main") == "Release 1: Idea 1|releases@atlas.invalid")
check("the worktree is gone", the.tidy())
check("the next one does not go on the same Friday", the.one(hour=11) == (True, None) and the.one(hour=19) == (True, None) and len(the.sent) == 1)
check("nor on the Saturday", the.one(SAT) == (True, None))
good, said = the.one(NEXT)
check("release 2 goes the next Friday, on top of the first", good and the.sent[1:] == [["--release", "2", "--github"]] and [one["date"] for one in the.publish.read_news(read(the.live, "app/ui/news.js"))] == [NEXT, FRI], said)
check("the state has it", the.state()["released"] == {"release": 2, "day": NEXT} and not the.state()["ready"] and not the.state()["under_way"])
try:
    the.releases().ready(2, "ideas/02")
    check("refused: a release that went out", False)
except the.release.Refused:
    check("refused: a release that went out", True)

print("-- the last Friday of a month")
the = Place("cleaning")
day, fridays = datetime.date(2026, 12, 25), []
while day.year < 2028:
    fridays += [day] if the.release.has_an_idea(day) else []
    day += datetime.timedelta(days=1)
check("Dec 25, 2026 has an idea, and so has every Friday up to Jan 22, 2027", [f"{day:%b %d}" for day in fridays[:5]] == ["Dec 25", "Jan 01", "Jan 08", "Jan 15", "Jan 22"], fridays[:5])
check("  Jan 29 and Feb 26 have none, nor has the last Friday of any month after", [f"{day:%b %d}" for day in fridays[5:12]] == ["Feb 05", "Feb 12", "Feb 19", "Mar 05", "Mar 12", "Mar 19", "Apr 02"]
      and all((day + datetime.timedelta(days=7)).month == day.month for day in fridays[5:]) and len(fridays) == 53 - 12 + 1, fridays[5:12])
the.set_out(1, 2)
start = the.main()
check("nothing goes on Jan 29, at any hour", all(the.one("2027-01-29", hour=hour) == (True, None) for hour in range(24)) and the.one("2027-02-26") == (True, None) and the.main() == start and not the.sent)
check("  and the state says when the next one is due", the.releases("2027-01-29").told() and list(the.releases("2027-01-29").told())[-1] == "The next one is due on Friday, Feb 05.", list(the.releases("2027-01-29").told()))
good, said = the.one("2027-01-22", checks=["false"])
check("a check that fails on Jan 22: it is tried again on Feb 5", not good and "again on Friday, Feb 05" in said and the.one("2027-01-29") == (True, None), said)
check("  the state says so as well, on that very day", "The next one is due on Friday, Feb 05." in the.releases("2027-01-22", hour=11).told())
check("  and on Feb 5 it goes", the.one("2027-02-05")[0] and the.sent == [["--release", "1", "--github"]])
the = Place("cleaning-22").set_out(1)
check("Jan 22 has one, and the state says today until it is out", "The next one is due on Friday, Jan 22." in the.releases("2027-01-22", hour=9).told() and the.one("2027-01-22")[0] and len(the.sent) == 1)
check("  with nothing ready it names no day", not any("due" in line for line in the.releases("2027-01-22", hour=11).told()))
the = Place("cleaning-late").set_out(1)
the.answers = [(1, "the network")]
the.one("2027-01-22")
check("a release that is in main and not out yet is finished on that Friday too", the.one("2027-01-29")[0] and len(the.sent) == 2 and the.state()["released"] == {"release": 1, "day": "2027-01-29"})
the = Place("cleaning-no-app").set_out(1)
the.answers = [(the.publish.NO_MAC, "no Mac")] * 3
for day in ("2027-01-22", "2027-01-23", "2027-01-24"):
    good, said = the.one(day)
check("three times without an app: it is asked again on Feb 5, not on the Friday between", "again on Feb 05" in said and the.one("2027-01-29") == (True, None) and len(the.sent) == 3, said)

print("-- a try without consequences")
the = Place("dry").set_out(1)
the.releases().switch(False)
start, held = the.main(), read(the.home, "atlas-ideas/releases.json")
good, said = the.releases(SAT).run(dry=True)
check("--dry goes up to the checks, on any day, with the switch off", good and "passes every check" in said, said)
good, said = the.releases(SAT, checks=["false"]).run(dry=True)
check("  and says when one fails", not good and "did not pass" in said, said)
check("  and moves, sends and writes down nothing", the.main() == start and not the.sent and the.tidy() and read(the.home, "atlas-ideas/releases.json") == held)

print("-- when nothing goes out")
the = Place("failing").set_out(1)
start = the.main()
good, said = the.one(checks=["true", f"echo go >> {the.home}/goes; echo this is wrong; exit 1", f"touch {the.home}/further"])
check("a check that fails: nothing goes out", not good and the.main() == start and not the.sent and "did not pass" in said and the.tidy(), said)
check("  what it said is kept, and no further check ran", "this is wrong" in read(the.home, "atlas-ideas/checks.txt") and not os.path.exists(os.path.join(the.home, "further")))
check("  it had two goes, and no more", read(the.home, "goes") == "go\ngo\n")
check("  it is in the state", the.state()["said"]["good"] is False and any("NOT WELL" in line for line in the.releases().told()))
check("  not tried again in an hour, nor on Saturday", the.one(hour=11) == (True, None) and the.one(SAT) == (True, None) and "did not pass" in the.state()["said"]["said"])
check("  but the next Friday", the.one(NEXT)[0] and the.sent == [["--release", "1", "--github"]])
the = Place("busy").set_out(1)
good, said = the.one(checks=[f"touch {the.home}/before", f"test -e {the.home}/been || {{ touch {the.home}/been; echo too slow; exit 1; }}", f"touch {the.home}/further"])
check("a check that passes at the second go: the release goes out, and the state names the check", good and len(the.sent) == 1 and "is out. It took a second go of" in said and said == the.state()["said"]["said"] and os.path.exists(os.path.join(the.home, "further")), said)
check("  what it said the first time is kept", "too slow" in read(the.home, "atlas-ideas/checks.txt"))
the = Place("calmer").set_out(1)
the.release.CALM_WITHIN = 1800
busy, slept, real = [90, 60, os.cpu_count(), 3], [], os.getloadavg
the.release.time = types.SimpleNamespace(**{**vars(time), "sleep": slept.append})
os.getloadavg = lambda: (busy.pop(0) if len(busy) > 1 else busy[0], 0, 0)
good, said = the.one(checks=[f"test -e {the.home}/been || {{ touch {the.home}/been; exit 1; }}"])
check("a second go waits until the NAS is calmer", good and len(slept) == 3 and max(slept) <= 20, (said, slept))
busy[:], slept[:], the.release.CALM_WITHIN = [90], [], .05
the.releases().calm(time.monotonic() + 60)
check("  but not for ever", len(slept) > 0 and max(slept) <= .05, slept[:3])
os.getloadavg = real

the = Place("conflict").set_out(1)
start = commit(the.live, {"app/ui/index.html": "one, with something else\n"}, "The same line, another way")
good, said = the.one()
check("a merge that does not fit: nothing goes out, and the file is named", not good and the.main() == start and "app/ui/index.html" in said and "again on Friday, Jan 08" in said and the.tidy(), said)
check("  the live checkout knows nothing of it", git(the.live, "status", "--porcelain") == "")
check("  not tried again in an hour", the.one(hour=11) == (True, None))

for what, name in (("changed", "app/ui/index.html"), ("new", "app/ui/one.js"), ("ignored", "app/ui/one.log")):
    the = Place(f"loose-{what}")
    if what == "ignored":
        git(the.live, "checkout", "-q", "ideas/01")
        write(the.live, name, "from the idea\n")
        git(the.live, "add", "-f", name)
        git(the.live, "commit", "-q", "-m", "A log")
        git(the.live, "checkout", "-q", "main")
    the.set_out(1)
    start = the.main()
    write(the.live, name, "somebody's work\n")
    good, said = the.one(checks=[f"touch {the.home}/checked"])
    check(f"a loose file in the way ({what}): it is named and as it was, and no check was run for nothing", not good and the.main() == start and name in said and read(the.live, name) == "somebody's work\n" and not os.path.exists(os.path.join(the.home, "checked")), said)
    os.remove(os.path.join(the.live, name))
    git(the.live, "checkout", "-q", "--", ".")
    # The same file again, but only while the checks run: now git itself has to refuse.
    good, said = the.one(hour=11, checks=[f"echo later work > {the.live}/{name}"])
    check("  also when it comes while the checks run", not good and the.main() == start and read(the.live, name) == "later work\n" and not the.sent and not the.state()["under_way"], said)
    os.remove(os.path.join(the.live, name))
    git(the.live, "checkout", "-q", "--", ".")
    check("  once it is gone, an hour later, it goes", the.one(hour=12)[0] and len(the.sent) == 1)

the = Place("moving").set_out(1)
fix = f"cd {the.live} && echo fix > app/ui/other.js && git {' '.join(WHO)} commit -q -a -m 'A fix'"
good, said = the.one(checks=[fix])
fixed = the.main()
check("main moves on while the checks run: nothing goes out", not good and "moved on" in said and not the.sent and git(the.live, "log", "-1", "--format=%s") == "A fix", said)
good, said = the.one(hour=11)
check("  an hour later it starts over, on the new main", good and git(the.live, "log", "-1", "--format=%P").split()[0] == fixed, said)

the = Place("elsewhere").set_out(1)
git(the.live, "checkout", "-q", "-b", "something")
good, said = the.one()
check("the live checkout is on another branch: nothing", not good and "something" in said and not the.sent, said)
git(the.live, "checkout", "-q", "main")
good, said = the.one(hour=11, checks=[f"git -C {the.live} checkout -q something"])
check("  also when that happens while the checks run", not good and not the.sent and git(the.live, "rev-parse", "main") == git(the.live, "rev-parse", "something"), said)
git(the.live, "checkout", "-q", "main")
check("  back on main, it goes", the.one(hour=12)[0])

the = Place("switched").set_out(1)
start = the.main()
good, said = the.one(checks=[f"{sys.executable} -B {the.live}/tools/release.py --off"])
check("switched off while the checks run: nothing goes out", not good and the.main() == start and not the.sent, said)

the = Place("skipped").set_out(1, 2)
with the.releases().change() as state:
    del state["ready"]["1"]
good, said = the.one()
check("a number is missing: none is skipped", not good and not the.sent and "none is skipped" in said, said)

the = Place("offline").set_out(1)
os.rename(the.github, the.github + ".away")
start = the.main()
good, said = the.one()
check("GitHub cannot be reached: main stays where it is", not good and the.main() == start and "GitHub" in said, said)
os.rename(the.github + ".away", the.github)
check("  an hour later it goes", the.one(hour=11)[0])

print("-- main has it, but it is not out")
the = Place("unfinished").set_out(1, 2)
the.answers = [(1, "the network"), (1, "the network"), (the.publish.NO_MAC, "no Mac"), (the.publish.NO_MAC, "no Mac"), (0, "out")]
good, said = the.one(hour=19)
moved = the.main()
check("publishing fails at the network: it says so", not good and "not out yet: the network" in said and the.state()["under_way"]["release"] == 1, said)
the.one(hour=20)
check("  it goes on in an hour, also outside the window, and merges nothing again", len(the.sent) == 2 and the.main() == moved)
good, said = the.one(SAT, hour=8)
check("no Mac free: it says when it asks again", not good and "Jan 03" in said, said)
check("  not in an hour", the.one(SAT, hour=11) == (True, None) and len(the.sent) == 3)
the.one("2027-01-03")
check("  the next day it asks again", the.sent[3] == ["--release", "1", "--github", "--again"])
the.releases().switch(False)
check("  switched off, it waits", the.one(NEXT, hour=9) == (True, None) and len(the.sent) == 4)
the.releases().switch(True)
good, said = the.one(NEXT, hour=10)
check("  and the day after that, until it is out", good and the.sent[4][-1] == "--again" and the.main() == moved and the.state()["released"] == {"release": 1, "day": NEXT}, said)
check("a release that got out on this Friday is this Friday's: the next idea does not go an hour later", the.one(NEXT, hour=11) == (True, None) and len(the.sent) == 5)
check("  but the Friday after", the.one("2027-01-15")[0] and the.sent[5] == ["--release", "2", "--github"])

the = Place("asking").set_out(1)
NO_APP = (the.publish.NO_MAC, "no app", "asked")
the.answers = [NO_APP, (1, "a blip"), (1, "a blip", "asked"), (1, "a blip"), NO_APP, NO_APP, NO_APP]
the.one()
for hour in (10, 11, 12, 13):
    good, said = the.one(SAT, hour=hour)
check("the next day's ask is made once: a blip after it does not end the build that runs", [what[3:] for what in the.sent] == [[], ["--again"], ["--again"], [], []], the.sent)
check("  no app a second time: asked again tomorrow", "Jan 03" in said and "look at" not in said, said)
good, said = the.one("2027-01-03")
check("three times without an app: it says that somebody has to look, and asks on Fridays only", "somebody has to look" in said and "Jan 08" in said and the.one("2027-01-04") == the.one("2027-01-07") == (True, None), said)
the.releases().switch(True)
the.one("2027-01-07", hour=11)
check("  --on has it go on within the hour", len(the.sent) == 7 and the.sent[-1][-1] == "--again", the.sent)

the = Place("on-top").set_out(1)
the.answers = [(1, "the network")]
the.one()
release = the.main()
wip = commit(the.live, {"app/ui/other.js": "let half = ;\n"}, "Step 1 of 3")
good, said = the.one(hour=11, checks=["! grep -q half app/ui/other.js"])
check("what came on top of the release has to pass the checks too", not good and len(the.sent) == 1 and "did not pass" in said and wip[:7] in said and "Jan 02" in said and the.tidy(), said)
check("  it is not tried every hour", the.one(hour=12) == (True, None))
fixed = commit(the.live, {"app/ui/other.js": "let whole;\n"}, "Steps 2 and 3")
good, said = the.one(SAT, checks=["! grep -q half app/ui/other.js"])
check("  put right, it goes out with the release, and that very commit does", good and the.commits == [release, fixed], said)

the = Place("undone").set_out(1)
the.answers = [(1, "the network")]
the.one()
git(the.live, "reset", "-q", "--hard", "HEAD~1")
good, said = the.one(hour=11)
check("a session took it out of main again: it says so and sends nothing", not good and "taken out" in said and len(the.sent) == 1, said)
the.releases().ready(1, "ideas/01")
check("  called ready once more, it goes again", the.one(NEXT)[0] and len(the.sent) == 2)

for what in ("as it was", "put right on another branch", "put right on top of the revert"):
    the = Place("reverted" + str(len(what))).set_out(1, 2)
    the.answers = [(1, "the network")]
    the.one()
    git(the.live, "revert", "--no-edit", "-m", "1", "HEAD")
    good, said = the.one(hour=11)
    check(f"taken out with git revert: it says so and sends nothing ({what})", not good and "taken out" in said and len(the.sent) == 1, said)
    commit(the.live, {"app/ui/other.js": "a small fix\n"}, "A small fix")
    branch, one = "ideas/01", "one\n"
    if "right" in what:
        branch, one = "ideas/01b", "one, put right\n"
        git(the.live, "checkout", "-q", "-b", branch, "ideas/01")
        if "revert" in what:
            git(the.live, "merge", "-q", "--no-edit", "main")
            git(the.live, "checkout", "-q", "ideas/01", "--", "app/ui")
        commit(the.live, {"app/ui/one.js": one}, "Put right")
        git(the.live, "checkout", "-q", "main")
    the.releases().ready(1, branch)
    good, said = the.one(NEXT)
    check("  called ready again, all of it comes back the next Friday, beside the small fix", good and [read(the.live, f"app/ui/{name}") for name in ("one.js", "index.html", "other.js")] == [one, "one, with idea 1\n", "a small fix\n"], said)
    good, said = the.one("2027-01-15")
    check("  and the idea that was built on it goes the Friday after", good and the.state()["released"]["release"] == 2 and read(the.live, "app/ui/one.js") == one and os.path.exists(os.path.join(the.live, "app/ui/two.js")), said)

print("-- crashes, and two at once")
the = Place("crash").set_out(1)
start = the.main()


def apart(work):
    """Runs this in a process of its own, which may be killed."""
    child = os.fork()
    if not child:
        with contextlib.suppress(BaseException):
            work()
        os._exit(0)
    return child


os.waitpid(apart(lambda: the.one(checks=["kill -9 $PPID; sleep 0.2"])), 0)
check("killed during the checks: its worktree is left, main is not moved", not the.tidy() and the.main() == start)
the.releases().switch(False)
check("  the next pass clears it away, also when switched off", the.one() == (True, None) and the.tidy())
the.releases().switch(True)
os.waitpid(apart(lambda: the.one(checks=["kill -9 $PPID; sleep 0.2"])), 0)
shutil.rmtree(os.path.join(the.home, "atlas-ideas/friday"))
check("  half cleared away by hand, it goes all the same", the.one(hour=11)[0] and the.tidy() and len(the.sent) == 1)

the = Place("crash-after").set_out(1)
finish = the.release.Releases.finish
the.release.Releases.finish = lambda *a: os.kill(os.getpid(), signal.SIGKILL)
os.waitpid(apart(the.one), 0)
the.release.Releases.finish = finish
with the.releases().change() as state:
    state["under_way"]["moved"] = False     # as if it was killed right after main moved
moved = the.main()
check("killed right after main moved: the next pass sends it and merges nothing", the.one(hour=11)[0] and the.main() == moved and len(the.sent) == 1 and the.state()["released"]["release"] == 1)

the = Place("crash-before").set_out(1)
start = the.main()
with the.releases().change() as state:
    state["under_way"] = {"release": 1, "name": "Idea 1", "commit": git(the.live, "rev-parse", "ideas/01"), "start": start, "checked": None,
                          "moved": False, "again": False, "no_app": 0, "not_before": None}
check("killed right before main moved: it starts over", the.one(hour=11)[0] and len(the.sent) == 1)

the = Place("two").set_out(1)
child = apart(lambda: the.one(checks=[f"touch {the.home}/busy; while [ -e {the.home}/busy ]; do sleep 0.02; done"]))
while not os.path.exists(os.path.join(the.home, "busy")):
    time.sleep(0.02)
check("two passes at once: the second one leaves", the.one() == (True, None) and not the.sent)
check("  what is called ready meanwhile is kept", the.releases().ready(2, "ideas/02")[0] == "Idea 2")
os.remove(os.path.join(the.home, "busy"))
os.waitpid(child, 0)
check("  and the first one went on", the.state()["released"]["release"] == 1 and "2" in the.state()["ready"] and the.tidy())


@contextlib.contextmanager
def when_main_moves(the, work):
    """Does this in place of, or right before, the git merge that moves main on in the live checkout."""
    real = the.release.git

    def git_too(where, *what, **more):
        if "--ff-only" in what:
            work()
        return real(where, *what, **more)
    the.release.git = git_too
    yield
    the.release.git = real


the = Place("cut-off").set_out(1)
start, before = the.main(), git(the.live, "ls-files")
write(the.live, ".git/info/attributes", "app/ui/one.js filter=cut\n")      # git is killed as it comes to this file


def cut():
    subprocess.run(["git", *WHO, "-c", "filter.cut.smudge=kill -9 $PPID", "-C", the.live, "merge", "-q", "--ff-only", the.state()["under_way"]["commit"]], capture_output=True)
    os.kill(os.getpid(), signal.SIGKILL)


with when_main_moves(the, cut):
    os.waitpid(apart(the.one), 0)
os.remove(os.path.join(the.live, ".git/info/attributes"))
left = git(the.live, "status", "--porcelain")
check("cut off while git moved main on: half of the release lies in the live checkout", the.main() == start and "app/ui/index.html" in left and os.path.exists(os.path.join(the.live, ".git/index.lock")), left)
good, said = the.one(hour=11)
check("  it says that these files are its own, and nobody's work", not good and "app/ui/index.html" in said and "nobody's work" in said and "index.lock" in said and "Somebody's loose" not in said, said)
check("  it goes on saying so, and touches nothing", the.one(NEXT)[1] == said and git(the.live, "status", "--porcelain") == left)
os.remove(os.path.join(the.live, ".git/index.lock"))
git(the.live, "reset", "-q", "--hard")
git(the.live, "clean", "-q", "-f", "app/ui")
check("  put back, it starts over", the.one(NEXT, hour=11)[0] and len(the.sent) == 1)

the = Place("index-lock").set_out(1)
write(the.live, ".git/index.lock", "")
good, said = the.one(checks=[f"touch {the.home}/checked"])
check("a lock file of git in the live checkout: it is named, before an hour of checks", not good and "index.lock" in said and not os.path.exists(os.path.join(the.home, "checked")), said)

the = Place("branch-switched").set_out(1)
start = the.main()
git(the.live, "branch", "something")
with when_main_moves(the, lambda: git(the.live, "checkout", "-q", "something")):
    good, said = the.one()
check("the branch is switched at the moment main moves: it says who got the release, and sends nothing", not good and "Somebody switched" in said and the.main() == start and not the.sent and not the.state()["under_way"], said)
git(the.live, "checkout", "-q", "main")
check("  back on main, it goes", the.one(hour=11)[0] and len(the.sent) == 1)

the = Place("ready-moving").set_out(1)
refused = []


def ready_again():
    # flock is per open file, so this sees the pass at work as another process would.
    try:
        the.releases().ready(1, "ideas/01")
    except the.release.Refused as why:
        refused.append(str(why))


with when_main_moves(the, ready_again):
    good, said = the.one()
check("called ready at the moment main moves: refused, and the release goes out", good and refused and "this very moment" in refused[0] and len(the.sent) == 1, (said, refused))

the = Place("ready-anew").set_out(1)
git(the.live, "branch", "ideas/01b", "ideas/01")
good, said = the.one(checks=[f"{sys.executable} -B {the.live}/tools/release.py --ready 1 ideas/01b"])
check("called ready anew while the checks run: the older one does not go out", not good and "anew" in said and not the.sent, said)
check("  the new one does, an hour later", the.one(hour=11)[0] and "ideas/01b" in git(the.live, "log", "-1", "--format=%b", "main"))

the = Place("gone").set_out(1)
for branch in ("ideas/01", "ideas/02"):
    git(the.live, "branch", "-q", "-D", branch)
git(the.live, "reflog", "expire", "--expire=now", "--expire-unreachable=now", "--all")
git(the.live, "gc", "-q", "--prune=now")
good, said = the.one()
check("its branch is gone and git has cleaned up: the commit was kept, and goes", good, said)
check("  once it is out nothing extra is kept", git(the.live, "for-each-ref", "refs/releases") == "")

the = Place("half-edited").set_out(1)
held = read(the.live, "tools/publish.py")
write(the.live, "tools/publish.py", held + "# half a thought\n")
good, said = the.one()
check("somebody is changing publish.py: that version does not send the release", not good and "tools/publish.py" in said and not the.sent and the.main() == git(the.live, "rev-parse", "HEAD"), said)
write(the.live, "tools/publish.py", held)
the.answers = [(1, "the network")]
the.one(hour=11)
write(the.live, "tools/publish.py", held + "# half a thought\n")
check("  nor does it go on with one", "tools/publish.py" in the.one(hour=12)[1] and len(the.sent) == 1)

print("-- what hangs")
the = Place("slow").set_out(1)
the.release.CHECKS_TAKE = 1
good, said = the.one(checks=[f"echo c0ffee > {DOCKER}.there; exec sleep 20"])
asked = read(TMP, "docker.asked").split("\n")
check("a check that hangs is ended", not good and "not done" in said and the.tidy(), said)
check("  and so is its container, by the label of the worktree", asked[-3:-1] == [f"ps -q --filter label=atlas={the.home}/atlas-ideas/friday", "kill c0ffee"], asked[-3:])
for name in ("nas-cargo.sh", "nas-check-targets.sh", "nas-check-app.sh", "nas-show-pages.sh"):
    words = read(ROOT, f"tools/{name}")
    check(f"  tools/{name} gives its container that label", words.count('gently --label "atlas=$HERE" ') == 1 and "docker run" not in words)

the = Place("hung").set_out(1)
copy = os.path.join(the.home, "atlas-github")
git(copy, "remote", "set-url", "origin", "ssh://nowhere.invalid/x")
git(copy, "config", "core.sshCommand", "exec sleep 9;")        # a connection that is there and says nothing
the.release.publisher.LIMIT = the.publish.LIMIT = 1
began = time.monotonic()
good, said = the.one()
check("a dead connection ends, and the pass says so", not good and "GitHub cannot be reached" in said and time.monotonic() - began < 7, said)
try:
    with contextlib.redirect_stderr(io.StringIO()) as words:
        the.publish.copy("fetch", "-q", "origin")
    check("  in publish.py too", False)
except SystemExit:
    check("  in publish.py too", "was not done after 1 seconds" in words.getvalue(), words.getvalue())

the = Place("stopped").set_out(1)


def with_signal():
    signal.signal(signal.SIGTERM, the.release.stopped)
    the.one(checks=[f"touch {the.home}/busy; exec sleep 20"])


child = apart(with_signal)
while not os.path.exists(os.path.join(the.home, "busy")):
    time.sleep(0.02)
os.kill(child, signal.SIGTERM)
os.waitpid(child, 0)
check("a pass that systemd ends says so in the state, and leaves nothing behind", "stopped before it was done" in the.state()["said"]["said"] and the.tidy(), the.state()["said"])

print("-- publish.py")
the = Place("publish")
for what, words, wanted in (("no release", ["--release", "1"], "has no release"), ("no entry in the changelog", [], "has no update in it"), ("--ready without one", ["--ready"], "Write one on top"), ("--again without --github", ["--again"], "goes with --github")):
    code, said = the.run_publish(*words)
    check(f"refused: {what}", code and wanted in said and not the.update(), said)
for what, held, wanted in (("another number", news(entry(2, FRI), entry(1, FRI)), "is release 2, not release 1"), ("no date", news(entry(1)), "no date"), ("a file that cannot be read", "const NEWS = [,];\n", "cannot be read")):
    commit(the.live, {"app/ui/news.js": held}, "News")
    for more in ([], ["--try", os.path.join(the.home, "try")]):
        code, said = the.run_publish("--release", "1", *more)
        check(f"refused{', with --try' if more else ''}: {what}", code == 1 and wanted in said and not the.update() and not os.path.exists(os.path.join(the.home, "try")), said)
for what, held in (("one that is still open", drop(1)), ("one with another number", drop(3, FRI)), ("one of another version", {**drop(1, FRI), "version": "0.2.0"})):
    the.gathered({"app/ui/news.js": news(entry(1, FRI))}, "Gathered", held)
    for more in ([], ["--github"]):
        code, said = the.run_publish(*more)
        check(f"refused{', before a Mac is asked for' if more else ''}: {what} in the changelog", code == 1 and "the changelog is not ready" in said and not the.update() and not the.pushes, said)
commit(the.live, {"app/ui/changes.js": "const CHANGES = [,];\n"}, "Slip")
check("  and one that cannot be read", the.run_publish()[0] == 1 and not the.update())
the.gathered({}, "Gathered", drop(9, name="A drop"))
code, said = the.run_publish("--ready")
check("--ready writes the number, the version and the day, and says to commit it", code == 0 and "ready for update 1, version 0.1.0: A drop" in said and the.publish.read_changes(read(the.live, "app/ui/changes.js")) == [drop(1, time.strftime("%Y-%m-%d"), "A drop")], said)
git(the.live, "commit", "-qam", "Update 1")
code, said = the.run_publish("--release", "1", "--try", os.path.join(the.home, "try"))
check("--release with --try makes it in a folder and sends nothing", code == 0 and json.loads(json.loads(read(the.home, "try/update.json"))["update"])["title"] == "A drop" and not the.update(), said)

code, said = the.run_publish()
check("without --github: the title is the changelog's, and the Mac is asked of Joey", code == 0 and the.update()["title"] == "A drop" and the.update()["mac"] is None and "package-mac.sh --install" in said and not the.pushes, said)
code, said = the.run_publish()
check("  a second time there is nothing to send", code == 0 and "nothing has changed" in said and the.update()["number"] == 1, said)
code, said = the.run_publish("--release", "1", "--github")
wanted = git(the.github, "rev-parse", "main")
there, gone = ("-q", "origin", f"{wanted}:refs/heads/build-mac"), ("-q", "origin", ":refs/heads/build-mac")
check("no Mac free: it asked once, waited and ends with a code of its own", code == the.publish.NO_MAC and the.pushes == [there] and git(the.github, "rev-parse", "build-mac") == wanted and "90 minutes" in said, said)
code, said = the.run_publish("--release", "1", "--github")
check("  asked in the same way again, nothing is pushed", code == the.publish.NO_MAC and the.pushes == [there] and "asked for this app before" in said, said)
others = git(the.github, "for-each-ref", "--format=%(refname) %(objectname)")
code, said = the.run_publish("--release", "1", "--github", "--again", meanwhile=lambda turn: turn == 2 and the.build_app())
check("  with --again that one branch goes and comes back, and the app that is built then is out", code == 0 and the.pushes == [there, gone, there] and the.update()["mac"] and the.update()["number"] == 2, said)
check("  and nothing else on GitHub was touched", [line for line in git(the.github, "for-each-ref", "--format=%(refname) %(objectname)").split("\n") if "mac-build" not in line and "updates" not in line] == [line for line in others.split("\n") if "updates" not in line])
code, said = the.run_publish("--release", "1", "--github")
check("a release that is out is not sent twice", code == 0 and "release 1 is out" in said and the.update()["number"] == 2, said)
held = the.update()
signature = json.loads(git(the.github, "show", "updates:update.json"))
write(the.home, "said", signature["update"])
with open(os.path.join(the.home, "signed"), "wb") as file:
    file.write(bytes.fromhex(signature["signature"]))
check("what is on GitHub is signed with the key", subprocess.run(["openssl", "pkeyutl", "-verify", "-rawin", "-inkey", f"{the.home}/.config/atlas-desktop-client/update-key.pem", "-in", f"{the.home}/said", "-sigfile", f"{the.home}/signed"], capture_output=True).returncode == 0)
check("  and each page is there under the name of what is in it", all(hashlib.sha256(subprocess.run(["git", "-C", the.github, "show", f"updates:files/{name}"], capture_output=True).stdout).hexdigest() == name for name in held["pages"].values()))

print("-- the app for Windows")
the = Place("windows")
built = lambda: read(the.home, "windows-built").split() if os.path.exists(os.path.join(the.home, "windows-built")) else []
on_github = lambda name: subprocess.run(["git", "-C", the.github, "show", f"windows-build:{name}"], capture_output=True).stdout
the.gathered({}, "First", drop(1, FRI))
name = the.publish.native.native_id(git(the.live, "rev-parse", "HEAD"))
code, said = the.run_publish()
now = the.update()
check("it is built here and goes out in the same update", code == 0 and built() == ["one"] and now["number"] == 1 and now["windows"] == {"branch": "windows-build", "path": f"ATLAS-windows-{name}.zip", "sha256": hashlib.sha256(on_github(f"ATLAS-windows-{name}.zip")).hexdigest()}, said)
check("  it is all there is on its branch", git(the.github, "ls-tree", "-r", "--name-only", "windows-build").split() == [f"ATLAS-windows-{name}.zip", "build.json"] and git(the.github, "rev-list", "--count", "windows-build") == "1")
check("  with a folder of its own for cargo, and nothing is left of its checkout", read(the.home, "windows-cache") == "made\n" and not os.path.exists(os.path.join(the.publish.FOR_WINDOWS, "work")) and len(git(the.live, "worktree", "list").split("\n")) == 1)
the.gathered({"app/ui/other.js": "two\n"}, "Pages", drop(2, FRI))
code, said = the.run_publish()
check("new pages for the same app: it is not built again, and goes along", code == 0 and built() == ["one"] and the.update()["number"] == 2 and the.update()["windows"] == now["windows"], said)

the.gathered({"engine/src/lib.rs": "two\n"}, "Rust", drop(3, FRI))
write(the.home, "windows-fails", "")
code, said = the.run_publish("--github", meanwhile=lambda turn: turn == 2 and the.build_app())
now = the.update()
check("it cannot be built: the Mac's goes out all the same, and this says why", code == 0 and now["number"] == 3 and now["mac"] and now["windows"] is None and "NO APP FOR WINDOWS: the disk is full" in said and git(the.github, "rev-list", "--count", "windows-build") == "1", said)
os.remove(os.path.join(the.home, "windows-fails"))
for what, more, wanted in (("windows-wrong", {}, "built from another Rust side"), ("windows-hangs", {"WINDOWS_TAKES": 1}, "not built after")):
    write(the.home, what, "")
    took, the.publish.WINDOWS_TAKES = the.publish.WINDOWS_TAKES, more.get("WINDOWS_TAKES", the.publish.WINDOWS_TAKES)
    began = time.time()
    code, said = the.run_publish()
    the.publish.WINDOWS_TAKES = took
    os.remove(os.path.join(the.home, what))
    check(f"  the same for one that {'is not right' if what == 'windows-wrong' else 'hangs, and it is ended'}", code == 0 and "NO APP FOR WINDOWS" in said and wanted in said and the.update() == now and time.time() - began < 30, said)
check("  and what still builds in a container is ended there", f"ps -q --filter label=atlas={the.publish.FOR_WINDOWS}/work" in read(TMP, "docker.asked"))
asked = len(the.pushes)
code, said = the.run_publish()
last = the.update()
check("published once more, only the app for Windows is sent, under the same entry", code == 0 and last["number"] == 4 and last["windows"] and last["pages"] == now["pages"] and last["mac"] == now["mac"] and len(the.pushes) == asked, said)
check("  and then there is nothing to send", "nothing has changed" in the.run_publish()[1] and the.update()["number"] == 4)

the.gathered({"engine/src/lib.rs": "three\n"}, "Rust", drop(5, FRI))
del the.pushes[:]
order = []
bring, ask = the.publish.bring_for_windows, the.publish.ask_for_app
the.publish.bring_for_windows = lambda *what: (order.append("windows"), bring(*what))
the.publish.ask_for_app = lambda *what: (order.append("mac"), ask(*what))
on_branch = []


def built_later(turn):
    if turn == 2:       # the PC's new app is on GitHub, and the update that names it is not out yet
        on_branch.append((git(the.github, "ls-tree", "--name-only", "windows-build").split(), the.update()["windows"]["path"]))
        the.build_app()


code, said = the.run_publish("--github", meanwhile=built_later)
check("GitHub's Mac is asked first, so that both are built at the same time, and they go out as one", code == 0 and order == ["mac", "windows"] and the.update()["number"] == 5 and the.update()["mac"] and the.update()["windows"], said)
check("  while the Mac's is waited for, the PC's old one is still there, as the update on GitHub names it", on_branch and on_branch[0][1] in on_branch[0][0] and the.update()["windows"]["path"] in on_branch[0][0] and len(on_branch[0][0]) == 3 and on_branch[0][1] != the.update()["windows"]["path"], on_branch)
the.gathered({"engine/src/lib.rs": "four\n"}, "Rust", drop(6, FRI))
put = the.publish.put_for_windows
the.publish.put_for_windows = lambda *what: the.publish.stop("git went wrong")
code, said = the.run_publish()
the.publish.put_for_windows = put
check("a step that fails on the way to GitHub does not hold the rest back either", code == 0 and "git went wrong" in said and "NO APP FOR WINDOWS: a step" in said and the.update()["number"] == 6 and the.update()["windows"] is None, said)
with open(os.path.join(the.publish.FOR_WINDOWS, "lock"), "w") as lock:
    fcntl.flock(lock, fcntl.LOCK_EX)
    code, said = the.run_publish()
check("two never build it at once", code == 0 and "somebody else is building it" in said and the.update()["number"] == 6, said)
os.makedirs(os.path.join(the.publish.FOR_WINDOWS, "work/left"))
code, said = the.run_publish()
check("what a build that was cut off left behind is no trouble", code == 0 and the.update()["windows"] and built()[-1] == "four", said)
work = tempfile.mkdtemp(dir=the.home)
write(work, "build.json", json.dumps({"native": the.publish.native.native_id(git(the.live, "rev-parse", "HEAD")), "path": the.update()["windows"]["path"]}))
write(work, the.update()["windows"]["path"], "no zip")
git(work, "init", "-q", "-b", "windows-build")
git(work, "add", ".")
git(work, "commit", "-q", "-m", "Not from here")
git(work, "push", "-q", "--force", the.github, "windows-build")
the.publish.built_for_windows.cache_clear()
was = the.update()["windows"]
code, said = the.run_publish()
check("one on GitHub that is not right is never signed: it is built again", "is not right: it cannot be unpacked" in said and the.update()["windows"]["path"] == was["path"] and hashlib.sha256(on_github(was["path"])).hexdigest() == the.update()["windows"]["sha256"], said)

the = Place("windows-friday").set_out(1)
the.build_app()
write(the.home, "windows-fails", "")
good, said = the.one(really=True)
check("a Friday's release without it is out, and the state says what is missing", good and the.update()["mac"] and the.update()["windows"] is None and "is out. NO APP FOR WINDOWS: the disk is full" in said and "NO APP FOR WINDOWS" in "\n".join(the.releases().told()), said)

print("-- a session publishes while the release waits for a Mac")
session = """import importlib.util, sys
spec = importlib.util.spec_from_file_location("publish", sys.argv[1]); it = importlib.util.module_from_spec(spec); spec.loader.exec_module(it)
sys.argv = ["publish.py", *sys.argv[2:]]; it.main()"""


def fix_goes_out(the, with_app):
    def meanwhile(turn):
        if turn == 2:
            the.gathered({"app/ui/other.js": "a small fix\n"}, "A small fix", drop(1, FRI, "A small fix"))
            if with_app:
                the.build_app()
            # In a process of its own, as a session does: it can only do so if the lock is free now.
            subprocess.run([sys.executable, "-B", "-c", session, f"{the.live}/tools/publish.py"], check=True, capture_output=True, timeout=20)
    return meanwhile


for with_app in (False, True):
    the = Place(f"session-{with_app}")
    the.gathered({"app/ui/news.js": news(entry(1, FRI)), "engine/src/lib.rs": "two\n"}, "Release 1: Idea 1", drop(1, FRI, "Idea 1"))
    code, said = the.run_publish("--release", "1", "--github", meanwhile=fix_goes_out(the, with_app))
    now = the.update()
    check(f"the fix is out {'with' if with_app else 'without'} the app: older pages do not go over it", now["title"] == "A small fix" and now["number"] == 1 and now["commit"] == git(the.live, "rev-parse", "HEAD")[:7], said)
    if with_app:
        check("  it has the release in it, so that is done", code == 0 and "release 1 is out" in said, said)
    else:
        check("  the one that waited stops and says so", code == 1 and "A small fix" in said, said)
        code, said = the.run_publish("--release", "1", "--github", meanwhile=lambda turn: the.build_app())
        now = the.update()
        check("  an hour later the release goes out, with the fix and the app", code == 0 and now["title"] == "A small fix" and now["mac"] and now["pages"]["other.js"] == hashlib.sha256(b"a small fix\n").hexdigest(), said)

print("-- what is gathered while a release waits")
OLD, OPEN = drop(0, "2026-12-25", "Older"), {**drop(9, name="Small things"), "new": ["A."], "better": ["B."]}


def held(the):
    return the.publish.read_changes(git(the.live, "show", "main:app/ui/changes.js") + "\n")


LED = {**drop(1, FRI, "Idea 1"), "new": ["What it does.", "A."], "better": ["B."], "release": 1}
the = Place("joins").set_out(1)
the.gathered({}, "Gathered", OPEN, OLD)
good, said = the.one()
check("a release joins what was gathered: it leads, with its name and its line first", good and held(the) == [LED, OLD], held(the))

the = Place("on-top-entry").set_out(1)
the.gathered({}, "Older", OLD)
the.answers = [(the.publish.NO_MAC, "no Mac")]
the.one()
first, top = held(the), {**OPEN, "new": ["Later."]}
later = the.gathered({"app/ui/other.js": "later\n"}, "Later", top, *first)
good, said = the.one(SAT, checks=["grep -c '\"update\"' app/ui/changes.js | grep -qx 2", "false"])
check("an entry on top of a release that waits: with checks that fail, main stays as it is, and the state names what is on it", not good and later[:7] in said and the.main() == later and len(the.sent) == 1, said)
the.releases().switch(True)
write(the.live, "app/ui/changes.js", "somebody's work\n")
good, said = the.one(SAT, hour=11, checks=[f"touch {the.home}/checked"])
check("  nor is somebody's loose work on it touched", not good and "app/ui/changes.js" in said and the.main() == later and read(the.live, "app/ui/changes.js") == "somebody's work\n" and not os.path.exists(os.path.join(the.home, "checked")), said)
git(the.live, "checkout", "-q", "--", ".")
good, said = the.one(SAT, hour=12, checks=[f"{sys.executable} -B {the.live}/tools/release.py --off"])
check("  nor does main move once it is switched off", not good and the.main() == later and len(the.sent) == 1, said)
the.releases().switch(True)
good, said = the.one(SAT, hour=13, checks=[f"cd {the.live} && echo more > app/ui/other.js && git {' '.join(WHO)} commit -q -a -m More"])
later = the.main()
check("  nor when it moved on by itself", not good and "moved on" in said and len(the.sent) == 1 and held(the)[0] == top, said)
the.answers = [(1, "the network")]
good, said = the.one(SAT, hour=14)
moved = the.main()
check("  else the two become one drop, which the release leads, with a commit on main", git(the.live, "rev-parse", "main~1") == later and git(the.live, "diff", "--name-only", later, "main") == "app/ui/changes.js" and held(the) == [{**first[0], "date": SAT, "new": ["What it does.", "Later."], "better": ["B."]}, OLD] and git(the.live, "status", "--porcelain") == "", held(the))
check("  and that very commit is what goes out, an hour later too, with nothing written again", the.commits[1] == moved and the.one(SAT, hour=15)[0] and the.commits[2] == the.main() == moved, the.commits)

print("-- GitHub builds no app, and Joey does")
the = Place("by-hand").set_out(1)
git(the.live, "checkout", "-q", "ideas/01")
commit(the.live, {"engine/src/lib.rs": "two\n"}, "Rust too")
git(the.live, "checkout", "-q", "main")
the.releases().ready(1, "ideas/01")


def refused_by_hand():
    try:
        the.releases().by_hand()
    except the.release.Refused as why:
        return str(why)


check("--by-hand with nothing under way is refused", "no release" in (refused_by_hand() or ""))
the.answers = [(the.publish.NO_MAC, "no Mac")]
the.one()
told_now = "\n".join(the.releases().told())
check("no app from GitHub: the state says to ask Joey, and how it goes on", all(part in told_now for part in ("NOT WELL", "free minutes", "ASK JOEY", "tools/publish.py", "--by-hand", "Jan 02")), told_now)
check("  nothing was sent by itself", not the.update())
check("  --by-hand before the pages are out is refused", "not out yet" in (refused_by_hand() or "") and the.state()["under_way"])
code, said = the.run_publish()
check("  on Joey's yes publish.py sends the pages, and prints the command for the Mac", code == 0 and "package-mac.sh --install" in said and the.update()["title"] == "Idea 1" and the.update()["mac"] is None, said)
commit(the.live, {"docs/notes.md": "words\n"}, "Words")
the.build_app()
code, said = the.run_publish("--release", "1", "--github")
check("  should GitHub build it after all, it goes out too, also under newer words", code == 0 and the.update()["mac"] and the.update()["number"] == 2, said)
with open(the.releases().path("pass.lock"), "w") as lock:
    fcntl.flock(lock, fcntl.LOCK_EX)
    check("  --by-hand waits for a pass that is at work", "a pass is at work" in (refused_by_hand() or ""))
check("  after that it counts as out, and the next idea may go", the.releases().by_hand() == (1, "Idea 1") and the.state()["released"]["release"] == 1 and not the.state()["under_way"] and "ASK JOEY" not in "\n".join(the.releases().told()))

print("-- switched off while it waits for a Mac")
the = Place("off-waiting").set_out(1)
the.gathered({"app/ui/news.js": news(entry(1, FRI)), "engine/src/lib.rs": "two\n"}, "Release 1: Idea 1", drop(1, FRI, "Idea 1"))
switch = os.path.join(the.home, "atlas-ideas/releases.json")


def off_then_built(turn):
    if turn == 2:
        the.releases().switch(False)
        the.build_app()


code, said = the.run_publish("--release", "1", "--github", "--switch", switch, meanwhile=off_then_built)
check("the app that comes then is not sent, nor anything else", code == the.publish.SWITCHED_OFF and not the.update() and the.publish.WAITING in said, said)
the.releases().switch(True)
code, said = the.run_publish("--release", "1", "--github", "--switch", switch)
check("  switched on again, it goes out as one update", code == 0 and the.update()["mac"] and the.update()["number"] == 1, said)
code, said = the.run_publish("--release", "1", "--github", "--commit", git(the.live, "rev-parse", "HEAD~1"))
check("--commit: another newest commit than that is not sent", code == 1 and "Nothing was sent" in said, said)
the = Place("off-told").set_out(1)
the.answers = [(the.publish.SWITCHED_OFF, "off", "asked")]
good, said = the.one()
check("the state says that it was switched off, and that --on goes on with it", not good and "switched off before it was out" in said and the.state()["under_way"]["release"] == 1, said)

print("-- what a killed git leaves in the feed's copy")
the = Place("left-behind").set_out(1)
the.build_app()
the.gathered({"app/ui/other.js": "a small fix\n"}, "A small fix", drop(1, FRI))
the.run_publish()
the.build_app()     # another commit on mac-build, so that it has to be fetched
locks = [os.path.join(the.publish.FEED, ".git", name) for name in ("shallow.lock", "index.lock")]
for lock in locks:
    write(the.home, lock, "")
good, said = the.one(really=True)
check("a git that may still be at work: nothing is sent, and the state names the file", not good and "index.lock" in said, said)
for lock in locks[1:]:
    os.remove(lock)
good, said = the.one(hour=11, really=True)
check("  also when only the new app cannot be fetched: that is no Mac that was busy", not good and "shallow.lock" in said and not the.state()["under_way"]["no_app"], said)
write(the.home, locks[1], "")
for lock in locks:
    os.utime(lock, (time.time() - 3600,) * 2)
good, said = the.one(hour=12, really=True)
check("  an hour later they are taken away, and it goes out", good and the.update()["title"] == "Idea 1" and the.update()["mac"] and not any(map(os.path.exists, locks)), said)

the = Place("locked")
the.gathered({}, "First", drop(1, FRI))
with the.publish.alone():
    code = subprocess.run([sys.executable, "-B", "-c", f"import fcntl; fcntl.flock(open({the.publish.LOCK!r}), fcntl.LOCK_EX | fcntl.LOCK_NB)"], capture_output=True).returncode
    check("while one makes and sends, the lock is held", code != 0)
    code, said = the.run_publish()      # its sleeps take no time here, so its 10 minutes are over at once
    check("  a second one waits, and gives up in the end", code == 1 and "somebody else" in said and not the.update(), said)
check("  after that it is free", the.run_publish()[0] == 0 and the.update()["number"] == 1)

print("-- all of it together, with the real publish.py and mirror.py")
the = Place("whole").set_out(1)
the.build_app()
good, said = the.one(really=True)
now = the.update()
check("a Friday from the merge to GitHub", good and now and now["title"] == "Idea 1" and now["mac"] and now["commit"] == the.main()[:7], said)
check("  GitHub's main holds the same", git(the.github, "rev-parse", "main:atlas_desktop_client") == git(the.live, "rev-parse", "main^{tree}"))

the = Place("whole-undone").set_out(1)
the.build_app()
the.publish.run(sys.executable, "-B", f"{the.live}/tools/mirror.py")
the.answers = [(1, "the network")]
the.one()
the.publish.run(sys.executable, "-B", f"{the.live}/tools/mirror.py")
git(the.live, "revert", "--no-edit", "-m", "1", "HEAD")
the.publish.run(sys.executable, "-B", f"{the.live}/tools/mirror.py")
check("a release that is reverted leaves GitHub too", git(the.github, "rev-parse", "main:atlas_desktop_client") == git(the.live, "rev-parse", "main^{tree}") and "taken out" in the.one(hour=11)[1])
the.releases().ready(1, "ideas/01")
good, said = the.one(NEXT, really=True)
check("  and called ready again it goes out, all the way", good and the.update()["title"] == "Idea 1" and "one.js" in the.update()["pages"], said)

print("-- the timer and the words")
the = Place("units")
units, asked_systemd = os.path.join(the.home, ".config/systemd/user"), []


def told(*what, where=None):
    """release.py as it is typed, but with a pretend systemctl: nothing here may reach the real one."""
    tool, said, code, before = the.load("release", where), io.StringIO(), 0, sys.argv
    tool.mirror.systemctl = lambda *what, fails=False: asked_systemd.append(" ".join(what)) or True
    sys.argv = ["release.py", *what]
    try:
        with contextlib.redirect_stdout(said):
            tool.main()
    except SystemExit as end:
        code = end.code
    finally:
        sys.argv = before
    return code, said.getvalue()


code, said = told("--install")
service = read(units, "atlas-release.service")
check("--install writes its units in this home", f"ExecStart=/usr/bin/python3 -B {the.live}/tools/release.py\n" in service and "TimeoutStartSec=5h" in service and "OnCalendar=hourly" in read(units, "atlas-release.timer"), said)
check("  and has the timer come back after a restart", os.path.realpath(os.path.join(units, "timers.target.wants/atlas-release.timer")) == os.path.join(units, "atlas-release.timer"))
check("  systemd is told", asked_systemd == ["daemon-reload", "cat atlas-release.timer", "restart atlas-release.timer"], asked_systemd)
check("--remove takes them out", told("--remove")[0] == 0 and os.listdir(units) == ["timers.target.wants"] and not os.listdir(os.path.join(units, "timers.target.wants")))
git(the.live, "worktree", "add", "-q", os.path.join(the.home, "side"), "ideas/01")
check("it is not installed from a worktree", "worktree" in str(told("--install", where=os.path.join(the.home, "side"))[0]) and os.listdir(units) == ["timers.target.wants"])
check("--ready, --on and --state", told("--ready", "1", "ideas/01")[0] == 0 and told("--on")[0] == 0 and "The switch is ON.\nNothing has gone out yet.\nReady: 1, Idea 1 (ideas/01, at " in told("--state")[1], told("--state"))
check("  and a refusal is said in words", told("--ready", "2", "nowhere")[0] == "release: there is no branch nowhere. Nothing was written down")
with the.releases().change() as state:
    state["under_way"] = {"release": 1, "name": "Idea 1", "commit": the.main(), "moved": True, "not_before": "2027-01-02T10:00:00"}
check("--off says what is under way", "1, Idea 1, is under way and not out yet. It goes no further" in told("--off")[1])
check("  and --on, that it goes on", "goes on within the hour" in told("--on")[1] and the.state()["under_way"]["not_before"] is None)
slips = [(name, line) for name in ("release", "check-release", "publish", "mirror") for line in read(ROOT, f"tools/{name}.py").split("\n") if the.release.mirror.finds(line)]
check("nothing in these tools would have tools/mirror.py hold them back", not slips, slips)
check("each real check is there to be run", all(os.path.isfile(os.path.join(ROOT, next(part for part in what if part.startswith("tools/")))) and not what[0].startswith("tools/") for what in the.release.CHECKS), the.release.CHECKS)

print("check-release: all good" if not bad else f"check-release: {bad} wrong")
sys.exit(bool(bad))

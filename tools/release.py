#!/usr/bin/env python3
"""Puts one idea out every Friday, by itself (docs/IDEAS-PLAN.md, "The releasing"). Runs on the NAS.

    tools/release.py                    one pass: does what is due now, which is mostly nothing
    tools/release.py --dry              takes the next idea through the merge and every check. Moves and sends nothing
    tools/release.py --state            the switch, what is ready, what went out, and what the last pass said
    tools/release.py --on / --off       the switch. It is off until somebody turns it on
    tools/release.py --ready 3 BRANCH   release 3 is built: its branch, at the commit it is at now
    tools/release.py --by-hand          Joey has built the app of the release under way on the Mac: it counts as out
    tools/release.py --install          has the NAS do a pass every hour, for this user (a systemd timer)
    tools/release.py --remove           ends that

On a Friday between 10:00 and 20:00 it takes the next release that is ready and merges it with the newest main, in a
worktree of its own. It writes the day in the release's entry in app/ui/news.js and puts it into the changelog,
app/ui/changes.js, as the newest update (tools/publish.py: nothing goes out without that). What was gathered there goes
into the same drop, under the release's name. An idea's branch leaves changes.js alone: two that both write on top of it would not fit. Then it runs every check there. Only after that
does main move on in the live checkout, and tools/publish.py sends it out.

From Jan 29, 2027 the last Friday of a month has no idea: that day is for cleaning up the code (Joey, Dec 24, 2026). A
release that is in main already and not out yet still goes on, on any day.

- A check that fails twice in a row, or a merge that does not fit: nothing goes out, and it is tried again the next
  Friday that has an idea. One that passes at the second go was held up by a busy NAS. The state then names it.
- Somebody's loose files in the way, main that moved on, no connection: it looks again every hour.
- main has moved on but the update is not out yet: it goes on with that, on any day, and never merges again. What
  came on top of the release since goes with it, once it has passed the checks too. If that has entries of its own in
  the changelog, they go into the release's, with a commit on main. When no new app came from GitHub, it asks again the
  next day at 10:00, and after three times only on Fridays. The next idea waits for it.
- GitHub may build no app at all: its free minutes for the month can be used up, and nothing may cost money. Then Joey can
  build it on the Mac. That is for Joey to say, so this only tells of it, in --state. On Joey's yes, tools/publish.py
  sends the pages and prints the command for the Mac. Once the app is there, --by-hand has the next idea go on.

--off holds at any moment: a release that is waiting for GitHub's Mac then goes no further. --on goes on with it, at
the next full hour, whatever it was waiting for.

To take a release out of main that is not out yet: git revert -m 1 COMMIT (--state names it). Not git reset: GitHub's
main only ever gets additions. Put it right on its branch or on another one and call that ready again: the whole idea
then comes back, on the next Friday.

It never skips a release, never repairs anything and never touches a loose file. What it knows is in
~/atlas-ideas/releases.json, outside git, and what the checks said in ~/atlas-ideas/checks.txt. The commit of a release
that is ready is kept as refs/releases/N, so that git does not clear it away before its Friday.

After a restart of the NAS the timers of this user (this one and tools/mirror.py's) run without a sign-in, because
lingering is on (since Dec 24, 2026, with Joey's yes). TrueNAS has a command for it under System, Advanced Settings,
Init/Shutdown Scripts, that runs Post Init:
    loginctl enable-linger agent && systemctl restart user@$(id -u agent).service
The first half is there because a TrueNAS update brings a new /var/lib, which forgets it. The second half is there
because the user's systemd may start before the disks with this home folder are there, and then finds no timers.
The NAS has not been restarted since, so it has not been seen at work. To undo it, delete that command there and run
`sudo loginctl disable-linger agent`.
"""
import argparse, contextlib, datetime, fcntl, importlib.util, json, os, re, shutil, signal, subprocess, sys, time

ROOT = os.path.realpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
HOME = os.path.expanduser("~")
WHO = ["-c", "user.name=ATLAS releases", "-c", "user.email=releases@atlas.invalid"]
FRIDAY, FROM, UNTIL = 4, 10, 20
CLEANING_FROM = datetime.date(2027, 1, 29)      # from here on the last Friday of a month has no idea
# The quick ones first. Through bash, because not every one of them is marked as a program.
CHECKS = [[sys.executable, "-B", "tools/check-pages.py"], [sys.executable, "-B", "tools/check-mirror.py"], [sys.executable, "-B", "tools/check-release.py"],
          ["bash", "tools/nas-cargo.sh", "test"], ["bash", "tools/nas-check-targets.sh"], ["bash", "tools/nas-check-app.sh"], ["bash", "tools/nas-show-pages.sh", "--patient"]]
CHECKS_TAKE = 2 * 3600      # seconds, all of them together, at most
CALM_WITHIN = 30 * 60       # seconds a second go waits for the NAS to be less busy, at most
DOCKER = ["sudo", "-n", "docker"]
PATIENCE = 3                # so many days without a new app, and it is not a Mac that was busy
# What signs and sends. It runs as it lies in the live checkout, so it has to be what is committed there.
SENDERS = [f"tools/{name}.py" for name in ("publish", "mirror", "native-id", "release", "mingw/look")]
NOTHING_YET = {"on": False, "ready": {}, "released": {"release": 0, "day": None}, "under_way": None, "tried": None, "said": None}


def load(name):
    """Another tool of this folder. All of it is read at the start: a pass can change these very files."""
    spec = importlib.util.spec_from_file_location(name, os.path.join(ROOT, f"tools/{name}.py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


mirror, publisher = load("mirror"), load("publish")


class Refused(Exception):
    """What was asked for cannot be done, and this is why."""


class NextHour(Exception):
    """It did not work out now, and may in an hour."""


class NextFriday(Exception):
    """Somebody has to look at this. It is tried again the next Friday that has an idea."""


def has_an_idea(day):
    """Whether an idea may go out on this day: a Friday, but not one that is for cleaning up."""
    last_of_month = (day + datetime.timedelta(days=7)).month != day.month
    return day.weekday() == FRIDAY and not (last_of_month and day >= CLEANING_FROM)


def git(where, *what, fails=False):
    """What git said, or None if it did not work and may."""
    try:
        done = subprocess.run(["git", "-c", f"safe.directory={where}", *WHO, "-C", where, *what], stdin=subprocess.DEVNULL, capture_output=True, env={**os.environ, "GIT_OPTIONAL_LOCKS": "0"}, timeout=publisher.LIMIT)
    except subprocess.TimeoutExpired:
        if fails:
            return None
        raise NextHour(f"git {what[0]} was not done after {publisher.LIMIT} seconds.")
    if done.returncode:
        if fails:
            return None
        raise NextHour(f"git {what[0]} did not work: {done.stderr.decode(errors='replace').strip()[-400:]}")
    return done.stdout.decode(errors="replace").strip("\n")


def dated(words, day):
    """news.js with the day written in its newest entry."""
    start = re.search(r"^const NEWS = ", words, re.M).start()
    done = words[:start] + words[start:].replace('"date": null', f'"date": "{day}"', 1)
    wanted = publisher.read_news(words)
    wanted[0]["date"] = day
    if publisher.read_news(done) != wanted:
        raise ValueError('its newest entry has no "date": null to write the day in')
    return done


def publish(what):
    """Runs tools/publish.py as it is in the live checkout now. (how it ended, the last thing it said, whether it has
    asked GitHub for a new app). When it went out without its app for Windows, that is what it said."""
    done = subprocess.run([sys.executable, "-B", os.path.join(ROOT, "tools/publish.py"), *what], stdin=subprocess.DEVNULL, capture_output=True, text=True)
    lacks = [line.removeprefix("publish: ") for line in done.stdout.split("\n") if line.startswith(publisher.NO_WINDOWS)]
    said = lacks[-1] if lacks and not done.returncode else last_words(done.stderr.strip() or done.stdout.strip())
    return done.returncode, said, publisher.WAITING in done.stdout


def last_words(said):
    """The last thing publish.py said, all of it: git's own words can be several lines, and the first one says what
    is wrong. A slip in Python has that in its last line."""
    lines = said.split("\n")
    start = max((n for n, line in enumerate(lines) if line.startswith("publish: ")), default=-1)
    return " ".join(" ".join(lines[start:]).removeprefix("publish: ").split())[:600]


def stopped(*_):
    """systemd ends a pass that takes too long, or the NAS goes down. The state then says so."""
    raise NextHour("It was stopped before it was done.")


class Releases:
    def __init__(self, clock=datetime.datetime.now, checks=CHECKS, publish=publish):
        self.clock, self.checks, self.publish = clock, checks, publish
        self.folder = os.path.join(HOME, "atlas-ideas")
        self.work = os.path.join(self.folder, "friday")
        self.twice = []         # the checks that passed at the second go only
        os.makedirs(self.folder, exist_ok=True)

    def path(self, name):
        return os.path.join(self.folder, name)

    # What it knows

    def read(self):
        try:
            with open(self.path("releases.json")) as file:
                return {**NOTHING_YET, **json.load(file)}
        except FileNotFoundError:
            return json.loads(json.dumps(NOTHING_YET))

    @contextlib.contextmanager
    def change(self):
        """The state, to be changed: one at a time, and the file is always a whole one."""
        with open(self.path("releases.lock"), "w") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            state = self.read()
            yield state
            with open(self.path("releases.json.new"), "w") as file:
                json.dump(state, file, indent=2, ensure_ascii=False)
                file.flush()
                os.fsync(file.fileno())
            os.replace(self.path("releases.json.new"), self.path("releases.json"))

    def switch(self, on):
        with self.change() as state:
            state["on"] = on
            if on and state["under_way"]:
                state["under_way"]["not_before"] = None     # whoever put something right does not wait for the day
            return state["under_way"]

    def ready(self, number, branch):
        """Writes down that a release is built. What is added to its branch later does not go out with it."""
        commit = git(ROOT, "rev-parse", "-q", "--verify", f"refs/heads/{branch}^{{commit}}", fails=True)
        if not commit:
            raise Refused(f"there is no branch {branch}")
        held = git(ROOT, "show", f"{commit}:app/ui/news.js", fails=True)
        if held is None:
            raise Refused(f"{branch} has no app/ui/news.js")
        try:
            newest = next(iter(publisher.read_news(held)), None)
            if not newest or newest["release"] != number:
                raise Refused(f"the newest entry in app/ui/news.js on {branch} is not release {number}")
            dated(held, "2000-01-01")
        except ValueError as why:
            raise Refused(f"app/ui/news.js on {branch}: {why}")
        with self.change() as state:
            under_way, taken_out = state["under_way"], None
            if under_way and under_way["release"] == number and not under_way["moved"] and self.busy():
                raise Refused(f"release {number} is moving into main at this very moment")
            if under_way and self.in_main(under_way["commit"]) and not self.holds(under_way):
                # A revert leaves the idea's commits in main's history. A second merge would bring only what is new
                # since, so this merge has to start where the first one did.
                taken_out = under_way["start"]
            if under_way and self.holds(under_way):
                last = under_way["release"]
            else:
                last = state["released"]["release"]
            if number <= last:
                raise Refused(f"release {last} went out already")
            if number != last + 1 and str(number - 1) not in state["ready"]:
                raise Refused(f"release {number - 1} is not ready yet, and none is skipped")
            git(ROOT, "update-ref", f"refs/releases/{number}", commit)
            state["ready"][str(number)] = {"name": newest["name"], "branch": branch, "commit": commit, "start": taken_out}
            if under_way and under_way["release"] == number and (under_way["moved"] or taken_out):
                state["under_way"] = None       # it was taken out of main again, and this is its next try
        return newest["name"], commit

    def by_hand(self):
        """Joey built the app that goes with the release under way. GitHub will not say so, and the next idea waits."""
        under_way = self.read()["under_way"]
        if not under_way or not self.holds(under_way):
            raise Refused("no release is in main and waits to get out")
        if self.busy():
            raise Refused("a pass is at work, and it may be waiting for GitHub just now. Once it is done, try again")
        number = under_way["release"]
        try:
            with publisher.alone():
                publisher.next_number()     # fetches what is out
                sent = publisher.last_update()
        except SystemExit:      # it has said why
            raise Refused("GitHub did not say what is out")
        if not sent or not publisher.has_release(sent, number):
            raise Refused(f"the pages of release {number} are not out yet. tools/publish.py sends them, and prints the command for the Mac")
        self.is_out(number)
        with self.change() as state:
            state["said"] = {"at": self.clock().strftime("%Y-%m-%d %H:%M"), "good": True, "said": f"Release {number}, {under_way['name']}, is out, with the app Joey built on the Mac."}
        return number, under_way["name"]

    def is_out(self, number):
        with self.change() as state:
            # The day it got out, which can be a later one than the day in its entry: from then on it counts.
            state["released"] = {"release": number, "day": self.clock().date().isoformat()}
            state["ready"].pop(str(number), None)
            state["under_way"] = None
        git(ROOT, "update-ref", "-d", f"refs/releases/{number}", fails=True)

    # What it looks at in the live checkout

    def in_main(self, commit):
        # Not by how git ended: that is the same for "no" and for "I could not look".
        return commit in git(ROOT, "rev-list", "refs/heads/main").split("\n")

    def holds(self, under_way):
        """Whether the release is in main. After a `git revert` its commit still is, but its entry is not."""
        if not self.in_main(under_way["commit"]):
            return False
        try:
            newest = next(iter(publisher.read_news(git(ROOT, "show", "refs/heads/main:app/ui/news.js"))), None)
        except ValueError:
            return True         # somebody's slip in that file. publish.py says so
        return bool(newest and newest["release"] >= under_way["release"])

    def on_main(self):
        branch = git(ROOT, "symbolic-ref", "-q", "--short", "HEAD", fails=True)
        if branch != "main":
            raise NextHour(f"The live checkout is on {branch or 'no branch'}, not on main.")

    def senders_as_committed(self):
        """Somebody may be in the middle of changing the tools that sign and send."""
        changed = git(ROOT, "diff", "--name-only", "HEAD", "--", *SENDERS)
        if changed:
            raise NextHour(f"Somebody is changing {', '.join(changed.split())}, and that is what would send the release.")

    def cut_off(self, under_way):
        """The NAS went down while git moved main on: some files are the release's already, and main is not. Without
        this they would pass for somebody's work, for ever."""
        commit = under_way["commit"]
        rows = git(ROOT, "status", "--porcelain", "-z", "--no-renames", "--untracked-files=all").split("\0")
        loose = {row[3:] for row in rows if row} & set(git(ROOT, "diff", "--name-only", "--no-renames", "-z", f"{commit}^1", commit).split("\0"))
        its, others = [], []
        for name in sorted(loose):
            there = git(ROOT, "hash-object", "--", os.path.join(ROOT, name), fails=True)
            (its if there == git(ROOT, "rev-parse", "-q", "--verify", f"{commit}:{name}", fails=True) else others).append(name)
        if its:
            raise NextHour(f"A pass was cut off while it moved main on. In the live checkout {', '.join(its)} came from release {under_way['release']} and "
                           f"are nobody's work: put them back as they are in main."
                           + (f" {', '.join(others)} may be half written, or somebody's: look first." if others else "")
                           + (" Then take .git/index.lock away." if os.path.lexists(self.index_lock()) else ""))

    def index_lock(self):
        return os.path.join(ROOT, ".git/index.lock")

    def nothing_in_the_way(self, base, merged):
        """Loose files that the release would change. git has the last word on it; this saves an hour of checks."""
        if os.path.lexists(self.index_lock()):
            raise NextHour("git is at work in the live checkout, or was cut off there: .git/index.lock is in the way.")
        rows = git(ROOT, "status", "--porcelain", "-z", "--no-renames", "--untracked-files=all", "--ignored").split("\0")
        loose = {row[3:] for row in rows if row}
        there = sorted(loose & set(git(ROOT, "diff", "--name-only", "--no-renames", "-z", base, merged).split("\0")))
        if there:
            raise NextHour(f"Somebody's loose files are in the way: {', '.join(there[:5])}{' and more' if there[5:] else ''}.")

    # Making the release

    def clean(self):
        """Takes the worktree out, also one that a crash left half made."""
        self.end_containers()
        git(ROOT, "worktree", "remove", "--force", "--force", self.work, fails=True)
        shutil.rmtree(self.work, ignore_errors=True)

    def end_containers(self):
        """A check that is ended leaves its container at work. The tools/nas-*.sh give each one the label of its folder."""
        def docker(*what):
            return subprocess.run([*DOCKER, *what], stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=60).stdout.split()
        with contextlib.suppress(subprocess.TimeoutExpired, OSError):
            left = docker("ps", "-q", "--filter", f"label=atlas={self.work}")
            if left:
                docker("kill", *left)

    def merge(self, base, number, idea, day):
        """The release as one merge commit on top of main, in a worktree of its own. The live checkout sees nothing."""
        self.clean()
        git(ROOT, "worktree", "add", "-q", "--detach", self.work, base)
        brought = idea["commit"]
        if idea["start"]:       # it was in main and taken out: all of it again, as one commit from where it started
            brought = git(ROOT, "commit-tree", f"{brought}^{{tree}}", "-p", idea["start"], "-m", idea["name"])
        try:
            git(self.work, "merge", "--no-ff", "--no-commit", brought)
        except NextHour as why:
            both = git(self.work, "diff", "--name-only", "--diff-filter=U").split("\n")
            git(self.work, "merge", "--abort", fails=True)
            raise NextFriday(f"It does not fit on the newest main. Both changed {', '.join(both)}." if both[0] else str(why))
        news = os.path.join(self.work, "app/ui/news.js")
        try:
            with open(news, encoding="utf-8") as file:
                words = file.read()
            newest = next(iter(publisher.read_news(words)), None)
            if not newest or newest["release"] != number:
                raise ValueError(f"its newest entry is not release {number}")
            words = dated(words, day)
        except (OSError, ValueError) as why:
            raise NextFriday(f"app/ui/news.js, merged with main: {why}.")
        with open(news, "w", encoding="utf-8") as file:
            file.write(words)
        try:
            self.enter(day, newest)
        except (OSError, ValueError) as why:
            raise NextFriday(f"app/ui/changes.js, merged with main: {why}.")
        git(self.work, "add", "app/ui/news.js", "app/ui/changes.js")
        words = f"Release {number}: {newest['name']}\n\n{idea['branch']}, at {idea['commit'][:7]}, put out by tools/release.py."
        # The idea's own commit is the parent in any case: the next idea is built on it.
        merged = git(self.work, "commit-tree", git(self.work, "write-tree"), "-p", base, "-p", idea["commit"], "-m", words)
        git(self.work, "reset", "-q", "--hard", merged)
        return merged

    def enter(self, day, news=None):
        """Makes the changelog in the worktree ready for what goes out now. Whether there was anything to write."""
        try:
            with publisher.alone():
                number = publisher.next_number()
        except SystemExit:      # it has said why
            raise NextHour("GitHub did not say which number the next update has.")
        changes = os.path.join(self.work, "app/ui/changes.js")
        with open(changes, encoding="utf-8") as file:
            words = file.read()
        with open(os.path.join(self.work, "app/tauri.conf.json"), encoding="utf-8") as file:
            version = json.load(file)["version"]
        done = publisher.entered(words, number, version, day, news)
        now, before = (next(iter(publisher.read_changes(one)), {}) for one in (done, words))
        if before.get("date") and {**now, "date": before["date"]} == before:
            return False        # it is ready already, and keeps its day
        with open(changes, "w", encoding="utf-8") as file:
            file.write(done)
        return True

    def calm(self, end):
        """Waits until the NAS has a processor for each program that wants one. Other sessions draw pages here too, and
        what fails for want of time would fail again at once. After half an hour it goes on in any case."""
        end = min(end, time.monotonic() + CALM_WITHIN)
        while os.getloadavg()[0] >= os.cpu_count() and time.monotonic() < end:
            time.sleep(min(20, max(0, end - time.monotonic())))

    def check(self):
        """Every check, in the worktree. What they say goes to a file and not through a pipe: a container that
        stays behind would hold a pipe open for ever. One that fails is run once more from its start, when the NAS is
        calmer: some wait for a page or for the disk, and a week is a lot to lose over a busy hour."""
        end = time.monotonic() + CHECKS_TAKE
        self.twice = []
        # The agents build their ideas in the same cache, and cargo goes by a file's time: what an agent compiled a
        # moment ago would pass for this. Files from later than now are always compiled.
        for folder, _, names in os.walk(self.work):
            for name in names:
                os.utime(os.path.join(folder, name), (time.time() + CHECKS_TAKE,) * 2, follow_symlinks=False)
        env = {**os.environ, "ATLAS_CARGO_CACHE": os.path.join(HOME, ".cache/atlas-ideas")}
        with open(self.path("checks.txt"), "w") as said:
            for what in self.checks:
                name = " ".join(what).removeprefix(f"{sys.executable} -B ")
                for go in ("", ", once more"):
                    if go:
                        self.calm(end)
                    print(f"== {name}{go}", file=said, flush=True)
                    try:
                        good = subprocess.run(what, cwd=self.work, env=env, stdin=subprocess.DEVNULL, stdout=said, stderr=said, timeout=max(1, end - time.monotonic())).returncode == 0
                    except subprocess.TimeoutExpired:
                        raise NextFriday(f"{name} was not done after {CHECKS_TAKE // 3600} hours of checks.")
                    if good:
                        break
                if not good:
                    raise NextFriday(f"{name} did not pass, twice. What it said is at the end of {self.path('checks.txt')}.")
                if go:
                    self.twice.append(name)

    def next_ready(self, state):
        number = min(map(int, state["ready"]), default=None)
        last = state["released"]["release"]
        if number is not None and number != last + 1:
            raise NextHour(f"Release {number} is ready but {last + 1} is not, and none is skipped.")
        return number

    def move(self, base, merged, number, idea, day):
        """Moves main on in the live checkout, by nothing but a fast-forward."""
        self.on_main()
        if git(ROOT, "rev-parse", "refs/heads/main") != base:
            raise NextHour("main moved on while the checks ran.")
        with self.change() as state:
            if not state["on"]:
                raise NextHour("It was switched off while the checks ran.")
            if state["ready"].get(str(number)) != idea:
                raise NextHour(f"Release {number} was called ready anew while the checks ran.")
            # Before main moves: a crash right after it must not make this look like a release that never began.
            # `start`: where the idea left main. `checked`: the commit that passed the checks. `no_app`: how many days
            # GitHub was asked for the app and none came.
            state["under_way"] = {"release": number, "name": idea["name"], "commit": merged, "start": idea["start"] or git(ROOT, "merge-base", base, idea["commit"]),
                                  "checked": merged, "moved": False, "again": False, "no_app": 0, "not_before": None}
        git(ROOT, "update-ref", f"refs/releases/{number}", merged)
        try:
            self.forward(merged)
        except NextHour:
            with self.change() as state:
                state["under_way"] = None
            raise
        with self.change() as state:
            state["under_way"]["moved"] = True

    def forward(self, to):
        # git refuses when a loose file is in the way, and leaves every other one alone. Files that git is told
        # to ignore count too: without the last word it would write over them.
        git(ROOT, "merge", "-q", "--ff-only", "--no-autostash", "--no-overwrite-ignore", to)
        if not self.in_main(to):    # git moves whatever branch is checked out at that moment
            raise NextHour(f"Somebody switched to another branch at the moment main moved on, and that branch got {to[:7]} instead. It has to come off there again. Nothing went out.")

    # A pass

    def finish(self, now):
        """main holds the release. This gets it out, or says why not yet."""
        under_way = self.read()["under_way"]
        number, name = under_way["release"], under_way["name"]
        if under_way["not_before"] and now.isoformat() < under_way["not_before"]:
            return None
        if not self.holds(under_way):
            raise NextHour(f"Release {number} was taken out of main again. Once it is right, tell this with --ready {number}.")
        self.on_main()
        self.senders_as_committed()
        # publish.py sends the newest commit, so a small fix that came on top since goes with it. When a session has
        # sent the release out already, with its app, it says so and sends nothing.
        newest = git(ROOT, "rev-parse", "refs/heads/main")
        if newest != under_way["checked"]:
            newest = self.check_on_top(under_way, newest)
        ended, said, asked = self.publish(["--release", str(number), "--github", *(["--again"] if under_way["again"] else []), "--commit", newest, "--switch", self.path("releases.json")])
        if ended == 0:
            self.is_out(number)
            return f"Release {number}, {name}, is out." + (f" {said}." if f"publish: {said}".startswith(publisher.NO_WINDOWS) else "")
        if ended == publisher.NO_MAC:
            times = under_way["no_app"] + 1
            day = self.later(only_fridays=times >= PATIENCE)
            with self.change() as state:
                state["under_way"].update(again=True, no_app=times, not_before=day.isoformat())
            raise NextHour(f"Release {number}, {name}, is in main. GitHub built no app for it in 90 minutes: it had no Mac free, its free minutes for this month are used up, or the build went wrong. It is asked again on {day:%b %d}. "
                           "ASK JOEY whether they would rather build it on their Mac: on a yes, tools/publish.py sends the pages and prints the one command for it, and once the app is there, tools/release.py --by-hand."
                           + (f" That was {times} times now, so somebody has to look at the Actions tab on GitHub." if times >= PATIENCE else ""))
        if asked:
            # It is being built now. To ask once more would end that build and begin another.
            with self.change() as state:
                state["under_way"]["again"] = False
        if ended == publisher.SWITCHED_OFF:
            raise NextHour(f"Release {number}, {name}, is in main and was switched off before it was out. --on goes on with it.")
        raise NextHour(f"Release {number}, {name}, is in main but not out yet: {said}")

    def later(self, only_fridays=False):
        """Ten o'clock tomorrow, or on the next Friday that has an idea."""
        day = self.clock().replace(hour=FROM, minute=0, second=0, microsecond=0) + datetime.timedelta(days=1)
        while only_fridays and not has_an_idea(day.date()):
            day += datetime.timedelta(days=1)
        return day

    def next_day(self, state):
        """The day the next idea is due: today as well, as long as today is not over or used up."""
        now = self.clock()
        today = has_an_idea(now.date()) and now.hour < UNTIL and now.date().isoformat() not in (state["tried"], state["released"]["day"])
        return now if today else self.later(only_fridays=True)

    def check_on_top(self, under_way, newest):
        """What somebody put on main after the release goes out with it, so it has to pass the same checks. Its entries in
        the changelog go into the release's. Returns the commit that is to go out."""
        self.clean()
        git(ROOT, "worktree", "add", "-q", "--detach", self.work, newest)
        there = newest
        # A changelog that cannot be read is for the checks to tell, and one that is all out is fine as it is.
        with contextlib.suppress(OSError, ValueError):
            if self.enter(self.clock().date().isoformat()):
                git(self.work, "commit", "-q", "-m", f"The changelog: what goes out with release {under_way['release']}", "--", "app/ui/changes.js")
                newest = git(self.work, "rev-parse", "HEAD")
                self.nothing_in_the_way(there, newest)
        try:
            self.check()
        except NextFriday as why:
            day = self.later()
            with self.change() as state:
                state["under_way"]["not_before"] = day.isoformat()
            raise NextHour(f"Release {under_way['release']} is in main, but with what came on top of it ({there[:7]}) {why} It is looked at again on {day:%b %d}, or an hour after --on.")
        if newest != there:
            self.on_main()
            if git(ROOT, "rev-parse", "refs/heads/main") != there:
                raise NextHour("main moved on while the checks ran.")
            if not self.read()["on"]:
                raise NextHour("It was switched off while the checks ran.")
            self.forward(newest)
        with self.change() as state:
            state["under_way"]["checked"] = newest
        return newest

    def one_pass(self, dry=False):
        """Does what is due. Says what it did, or None when there was nothing to do."""
        now, state = self.clock(), self.read()
        day = now.date().isoformat()
        if not dry:
            if not state["on"]:
                return None
            under_way = state["under_way"]
            if under_way and (under_way["moved"] or self.in_main(under_way["commit"])):
                return self.finish(now)
            if under_way:       # a crash just before main moved, or while it did
                self.cut_off(under_way)
                with self.change() as state:
                    state["under_way"] = None
            if not has_an_idea(now.date()) or not FROM <= now.hour < UNTIL or day in (state["tried"], state["released"]["day"]):
                return None
        number = self.next_ready(state)
        if number is None:
            return "Nothing is ready." if dry else None
        idea = state["ready"][str(number)]
        base = git(ROOT, "rev-parse", "refs/heads/main")
        if not dry:
            self.on_main()
            self.senders_as_committed()
            if git(os.path.join(HOME, "atlas-github"), "ls-remote", "origin", "refs/heads/main", fails=True) is None:
                raise NextHour("GitHub cannot be reached.")
        merged = self.merge(base, number, idea, day)
        if not dry:
            self.nothing_in_the_way(base, merged)
        self.check()
        if dry:
            return f"Release {number}, {idea['name']}, fits on main and passes every check. Nothing was moved or sent."
        self.move(base, merged, number, idea, day)
        return self.finish(now)

    def busy(self):
        """Whether a pass is at work now."""
        with open(self.path("pass.lock"), "w") as lock:
            try:
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                return True
        return False

    def run(self, dry=False):
        """A pass, one at a time. (went well, what to say or None)."""
        with open(self.path("pass.lock"), "w") as lock:
            try:
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                return not dry, "Another pass is at it." if dry else None
            good, tried = False, None
            try:
                good, said = True, self.one_pass(dry)
            except NextFriday as why:
                said, tried = f"{why} Nothing went out. It is tried again on Friday, {self.later(only_fridays=True):%b %d}.", self.clock().date().isoformat()
            except NextHour as why:
                said = str(why)
            except Exception as why:        # nobody sees a pass go wrong, so the state has to tell
                said = f"This tool itself went wrong: {why!r}"
            if os.path.lexists(self.work):
                self.clean()
            if good and said and self.twice:
                said += f" It took a second go of {', '.join(self.twice)}. What the first one said is in {self.path('checks.txt')}."
            if not dry and said:
                with self.change() as state:
                    state["said"] = {"at": self.clock().strftime("%Y-%m-%d %H:%M"), "good": good, "said": said}
                    state["tried"] = tried or state["tried"]
            return good, said

    def told(self):
        """The state, in words."""
        state = self.read()
        last, under_way, said = state["released"], state["under_way"], state["said"]
        yield f"The switch is {'ON' if state['on'] else 'OFF'}."
        yield f"Last release: {last['release']}, on {last['day']}." if last["release"] else "Nothing has gone out yet."
        if under_way:
            yield f"Under way: {under_way['release']}, {under_way['name']}, {'in main' if under_way['moved'] else 'on its way into main'} as {under_way['commit'][:7]} and not out yet."
        for number, idea in sorted(state["ready"].items(), key=lambda one: int(one[0])):
            yield f"Ready: {number}, {idea['name']} ({idea['branch']}, at {idea['commit'][:7]})."
        if state["on"] and state["ready"] and not under_way:
            yield f"The next one is due on Friday, {self.next_day(state):%b %d}."
        if said:
            yield f"{said['at']}{'' if said['good'] else ', NOT WELL'}: {said['said']}"


# Five hours: the checks, then publish.py's 90 minutes of waiting for a Mac, and room to spare.
SERVICE = f"""[Unit]
Description=ATLAS: one idea every Friday (tools/release.py)

[Service]
Type=oneshot
Environment=HOME={HOME}
ExecStart=/usr/bin/python3 -B {ROOT}/tools/release.py
TimeoutStartSec=5h
"""
TIMER = """[Unit]
Description=ATLAS: one idea every Friday, looked at every hour

[Timer]
OnCalendar=hourly
AccuracySec=1min

[Install]
WantedBy=timers.target
"""


def main():
    asked = argparse.ArgumentParser()
    one = asked.add_mutually_exclusive_group()
    for name in ("install", "remove", "state", "on", "off", "dry", "by-hand"):
        one.add_argument(f"--{name}", action="store_true")
    one.add_argument("--ready", nargs=2, metavar=("N", "BRANCH"))
    asked = asked.parse_args()
    if asked.install or asked.remove:
        if asked.install and not os.path.isdir(os.path.join(ROOT, ".git")):
            sys.exit("release: this is a worktree. Install it from the live checkout")
        mirror.timer(asked.install, "atlas-release", SERVICE, TIMER)
        print("release: the NAS looks every hour" if asked.install else "release: the timer is off")
        return
    releases = Releases()
    if asked.state:
        print("\n".join(releases.told()))
        return
    if asked.on or asked.off:
        under_way = releases.switch(asked.on)
        print(f"release: the switch is {'ON' if asked.on else 'OFF'}")
        if under_way:
            print(f"release: {under_way['release']}, {under_way['name']}, is under way and not out yet. It {'goes on within the hour' if asked.on else 'goes no further'}")
        return
    if asked.by_hand:
        try:
            number, name = releases.by_hand()
        except (Refused, NextHour) as why:
            sys.exit(f"release: {str(why).rstrip('.')}. Nothing was written down")
        print(f"release: {number}, {name}, is out")
        return
    if asked.ready:
        try:
            name, commit = releases.ready(int(asked.ready[0]), asked.ready[1])
        except (Refused, NextHour, ValueError) as why:
            sys.exit(f"release: {str(why).rstrip('.')}. Nothing was written down")
        print(f"release: {asked.ready[0]}, {name}, is ready, at {commit[:7]}")
        return
    signal.signal(signal.SIGTERM, stopped)
    good, said = releases.run(asked.dry)
    if not good:
        sys.exit(f"release: {said}")
    if said:
        print(f"release: {said}", flush=True)


if __name__ == "__main__":
    main()

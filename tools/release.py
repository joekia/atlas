#!/usr/bin/env python3
"""Puts one idea out every Friday, by itself (docs/IDEAS-PLAN.md, "The releasing"). Runs on the NAS.

    tools/release.py                    one pass: does what is due now, which is mostly nothing
    tools/release.py --dry              takes the next idea through the merge and every check. Moves and sends nothing
    tools/release.py --state            the switch, what is ready, what went out, and what the last pass said
    tools/release.py --on / --off       the switch. It is off until somebody turns it on
    tools/release.py --ready 3 BRANCH   release 3 is built: its branch, at the commit it is at now
    tools/release.py --install          has the NAS do a pass every hour, for this user (a systemd timer)
    tools/release.py --remove           ends that

On a Friday between 10:00 and 20:00 it takes the next release that is ready and merges it with the newest main, in a
worktree of its own. It writes the day in the release's entry in app/ui/news.js and runs every check there. Only then
does main move on in the live checkout, and tools/publish.py sends it out.

- A check that fails, or a merge that does not fit: nothing goes out, and it is tried again the next Friday.
- Somebody's loose files in the way, main that moved on, no connection: it looks again every hour.
- main has moved on but the update is not out yet: it goes on with that, on any day, and never merges again. When
  GitHub had no Mac free, it asks again the next day at 10:00. The next idea waits for it.

It never skips a release, never repairs anything and never touches a loose file. What it knows is in
~/atlas-ideas/releases.json, outside git, and what the checks said in ~/atlas-ideas/checks.txt.

After a restart of the NAS the timers of this user (this one and tools/mirror.py's) only run once the user has signed
in, because lingering is off (Linger=no, seen on Dec 23, 2026). An administrator can change that for good in TrueNAS,
under System, Advanced Settings, Init/Shutdown Scripts: a command that runs Post Init,
    loginctl enable-linger agent && systemctl restart user@$(id -u agent).service
The first half alone, typed once, lasts until the next TrueNAS update, which brings a new /var/lib. The second half is
there because the user's systemd may start before the disks with this home folder are there, and then finds no timers.
Neither has been tried yet.
"""
import argparse, contextlib, datetime, fcntl, importlib.util, json, os, re, shutil, subprocess, sys, time

ROOT = os.path.realpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
HOME = os.path.expanduser("~")
WHO = ["-c", "user.name=ATLAS releases", "-c", "user.email=releases@atlas.invalid"]
FRIDAY, FROM, UNTIL = 4, 10, 20
# The quick ones first. Through bash, because not every one of them is marked as a program.
CHECKS = [[sys.executable, "-B", "tools/check-pages.py"], [sys.executable, "-B", "tools/check-mirror.py"], [sys.executable, "-B", "tools/check-release.py"],
          ["bash", "tools/nas-cargo.sh", "test"], ["bash", "tools/nas-check-targets.sh"], ["bash", "tools/nas-check-app.sh"], ["bash", "tools/nas-show-pages.sh"]]
CHECKS_TAKE = 2 * 3600      # seconds, all of them together, at most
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
    """Somebody has to look at this. It is tried again the next Friday."""


def git(where, *what, fails=False):
    """What git said, or None if it did not work and may."""
    done = subprocess.run(["git", "-c", f"safe.directory={where}", *WHO, "-C", where, *what], stdin=subprocess.DEVNULL, capture_output=True, env={**os.environ, "GIT_OPTIONAL_LOCKS": "0"})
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
    """Runs tools/publish.py as it is in the live checkout now. (how it ended, the last thing it said)."""
    done = subprocess.run([sys.executable, "-B", os.path.join(ROOT, "tools/publish.py"), *what], stdin=subprocess.DEVNULL, capture_output=True, text=True)
    said = (done.stderr.strip() or done.stdout.strip()).split("\n")[-1]
    return done.returncode, said.removeprefix("publish: ")


class Releases:
    def __init__(self, clock=datetime.datetime.now, checks=CHECKS, publish=publish):
        self.clock, self.checks, self.publish = clock, checks, publish
        self.folder = os.path.join(HOME, "atlas-ideas")
        self.work = os.path.join(self.folder, "friday")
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
            under_way = state["under_way"]
            if under_way and self.in_main(under_way["commit"]):
                last = under_way["release"]
            else:
                last = state["released"]["release"]
            if number <= last:
                raise Refused(f"release {last} went out already")
            if number != last + 1 and str(number - 1) not in state["ready"]:
                raise Refused(f"release {number - 1} is not ready yet, and none is skipped")
            state["ready"][str(number)] = {"name": newest["name"], "branch": branch, "commit": commit}
            if under_way and under_way["release"] == number:
                state["under_way"] = None       # it was taken out of main again, and this is its next try
        return newest["name"], commit

    # What it looks at in the live checkout

    def in_main(self, commit):
        return git(ROOT, "merge-base", "--is-ancestor", commit, "refs/heads/main", fails=True) is not None

    def on_main(self):
        branch = git(ROOT, "symbolic-ref", "-q", "--short", "HEAD", fails=True)
        if branch != "main":
            raise NextHour(f"The live checkout is on {branch or 'no branch'}, not on main.")

    def nothing_in_the_way(self, base, merged):
        """Loose files that the release would change. git has the last word on it; this saves an hour of checks."""
        rows = git(ROOT, "status", "--porcelain", "-z", "--no-renames", "--untracked-files=all", "--ignored").split("\0")
        loose = {row[3:] for row in rows if row}
        there = sorted(loose & set(git(ROOT, "diff", "--name-only", "--no-renames", "-z", base, merged).split("\0")))
        if there:
            raise NextHour(f"Somebody's loose files are in the way: {', '.join(there[:5])}{' and more' if there[5:] else ''}.")

    # Making the release

    def clean(self):
        """Takes the worktree out, also one that a crash left half made."""
        git(ROOT, "worktree", "remove", "--force", "--force", self.work, fails=True)
        shutil.rmtree(self.work, ignore_errors=True)

    def merge(self, base, number, idea, day):
        """The release as one merge commit on top of main, in a worktree of its own. The live checkout sees nothing."""
        self.clean()
        git(ROOT, "worktree", "add", "-q", "--detach", self.work, base)
        if git(self.work, "merge", "--no-ff", "--no-commit", idea["commit"], fails=True) is None:
            both = git(self.work, "diff", "--name-only", "--diff-filter=U").split("\n")
            git(self.work, "merge", "--abort", fails=True)
            raise NextFriday(f"It does not fit on the newest main. Both changed {', '.join(both)}." if both[0] else "git could not merge it with main.")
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
        git(self.work, "add", "app/ui/news.js")
        git(self.work, "commit", "-q", "-m", f"Release {number}: {newest['name']}\n\n{idea['branch']}, at {idea['commit'][:7]}, put out by tools/release.py.")
        return git(self.work, "rev-parse", "HEAD")

    def check(self):
        """Every check, in the worktree. What they say goes to a file and not through a pipe: a container that
        stays behind would hold a pipe open for ever."""
        end = time.monotonic() + CHECKS_TAKE
        # The agents build their ideas in the same cache, and cargo goes by a file's time: what an agent compiled a
        # moment ago would pass for this. Files from later than now are always compiled.
        for folder, _, names in os.walk(self.work):
            for name in names:
                os.utime(os.path.join(folder, name), (time.time() + CHECKS_TAKE,) * 2, follow_symlinks=False)
        env = {**os.environ, "ATLAS_CARGO_CACHE": os.path.join(HOME, ".cache/atlas-ideas")}
        with open(self.path("checks.txt"), "w") as said:
            for what in self.checks:
                name = " ".join(what).removeprefix(f"{sys.executable} -B ")
                print(f"== {name}", file=said, flush=True)
                try:
                    good = subprocess.run(what, cwd=self.work, env=env, stdin=subprocess.DEVNULL, stdout=said, stderr=said, timeout=max(1, end - time.monotonic())).returncode == 0
                except subprocess.TimeoutExpired:
                    raise NextFriday(f"{name} was not done after {CHECKS_TAKE // 3600} hours of checks.")
                if not good:
                    raise NextFriday(f"{name} did not pass. What it said is at the end of {self.path('checks.txt')}.")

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
            # Before main moves: a crash right after it must not make this look like a release that never began.
            state["under_way"] = {"release": number, "name": idea["name"], "commit": merged, "day": day, "moved": False, "again": False, "not_before": None}
        try:
            # git refuses when a loose file is in the way, and leaves every other one alone. Files that git is told
            # to ignore count too: without the last word it would write over them.
            git(ROOT, "merge", "-q", "--ff-only", "--no-autostash", "--no-overwrite-ignore", merged)
        except NextHour:
            with self.change() as state:
                state["under_way"] = None
            raise
        with self.change() as state:
            state["under_way"]["moved"] = True

    # A pass

    def finish(self, now):
        """main holds the release. This gets it out, or says why not yet."""
        under_way = self.read()["under_way"]
        number, name = under_way["release"], under_way["name"]
        if under_way["not_before"] and now.isoformat() < under_way["not_before"]:
            return None
        if not self.in_main(under_way["commit"]):
            raise NextHour(f"Release {number} was taken out of main again. Once it is right, tell this with --ready {number}.")
        self.on_main()
        # publish.py sends the newest commit, so a small fix that came on top since goes with it. When a session has
        # sent the release out already, with its app, it says so and sends nothing.
        ended, said = self.publish(["--release", str(number), "--github", *(["--again"] if under_way["again"] else [])])
        if ended == 0:
            with self.change() as state:
                state["released"] = {"release": number, "day": under_way["day"]}
                state["ready"].pop(str(number), None)
                state["under_way"] = None
            return f"Release {number}, {name}, is out."
        if ended == publisher.NO_MAC:
            tomorrow = (self.clock() + datetime.timedelta(days=1)).replace(hour=FROM, minute=0, second=0, microsecond=0)
            with self.change() as state:
                state["under_way"].update(again=True, not_before=tomorrow.isoformat())
            raise NextHour(f"Release {number}, {name}, is in main. GitHub had no Mac free to build its app, and is asked again on {tomorrow:%b %d}.")
        raise NextHour(f"Release {number}, {name}, is in main but not out yet: {said}")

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
            if under_way:       # a crash just before main moved: nothing happened
                with self.change() as state:
                    state["under_way"] = None
            if now.weekday() != FRIDAY or not FROM <= now.hour < UNTIL or day in (state["tried"], state["released"]["day"]):
                return None
        number = self.next_ready(state)
        if number is None:
            return "Nothing is ready." if dry else None
        idea = state["ready"][str(number)]
        base = git(ROOT, "rev-parse", "refs/heads/main")
        if not dry:
            self.on_main()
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
                said, tried = f"{why} Nothing went out. It is tried again next Friday.", self.clock().date().isoformat()
            except NextHour as why:
                said = str(why)
            except Exception as why:        # nobody sees a pass go wrong, so the state has to tell
                said = f"This tool itself went wrong: {why!r}"
            if os.path.lexists(self.work):
                self.clean()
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
            yield f"Under way: {under_way['release']}, {under_way['name']}."
        for number, idea in sorted(state["ready"].items(), key=lambda one: int(one[0])):
            yield f"Ready: {number}, {idea['name']} ({idea['branch']}, at {idea['commit'][:7]})."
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
    for name in ("install", "remove", "state", "on", "off", "dry"):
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
        releases.switch(asked.on)
        print(f"release: the switch is {'ON' if asked.on else 'OFF'}")
        return
    if asked.ready:
        try:
            name, commit = releases.ready(int(asked.ready[0]), asked.ready[1])
        except (Refused, ValueError) as why:
            sys.exit(f"release: {why}. Nothing was written down")
        print(f"release: {asked.ready[0]}, {name}, is ready, at {commit[:7]}")
        return
    good, said = releases.run(asked.dry)
    if not good:
        sys.exit(f"release: {said}")
    if said:
        print(f"release: {said}", flush=True)


if __name__ == "__main__":
    main()

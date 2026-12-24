#!/usr/bin/env python3
"""Keeps GitHub's main the same as the NAS (Joey, Dec 22, 2026: "GitHub should start to transition to be active
mirror, not a copy that is pushed as update").

    tools/mirror.py              one pass: sends the commits GitHub does not have yet, if there are any
    tools/mirror.py --install    has the NAS do a pass every two minutes, for this user (a systemd timer)
    tools/mirror.py --remove     ends that
    tools/mirror.py --state      what the last pass that did something said
    tools/mirror.py --looked-at COMMIT    a commit it held back was looked at and may go

The NAS holds the real repositories, atlas and atlas_desktop_client. GitHub's joekia/atlas has each as a folder,
with its history, and a few files of its own beside them. A pass puts the newest commit of each in its folder with a
merge commit, and only ever adds to main. Only what is committed on the branch main goes, never loose files.

It sends nothing, and says why, when
- a commit adds something that looks like a key, an address in the home network or someone's email address. It
  names the file and never the words;
- somebody else put something on main that the NAS does not have. That has to be brought to the NAS first.

It does not publish: the installed app takes an update only once tools/publish.py has signed it.
"""
import argparse, fcntl, json, os, re, subprocess, sys, tempfile, time

ROOT = os.path.realpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
HOME = os.path.expanduser("~")
PARTS = {"atlas": "Atlas", "atlas_desktop_client": "Desktop"}
# The workflow GitHub runs is a copy of the one in the desktop client: GitHub only reads it at the root.
COPIES = {".github/workflows/mac-app.yml": "atlas_desktop_client/tools/github/mac-app.yml"}
WHO = {f"GIT_{role}_{what}": value for role in ("AUTHOR", "COMMITTER") for what, value in (("NAME", "ATLAS mirror"), ("EMAIL", "mirror@atlas.invalid"))}

IMAGES = ("png", "jpg", "jpeg", "webp", "gif", "svg", "ico")
LOOKS_LIKE = [
    ("a private key", re.compile(r"-----BEGIN [A-Z ]*PRIVATE KEY-----")),
    ("a GitHub key", re.compile(r"\bgh[pousr]_[A-Za-z0-9]{30,}|\bgithub_pat_\w{30,}")),
    ("a sign-in token", re.compile(r"\beyJ[\w-]{15,}\.[\w-]{15,}\.")),
    ("a password or a key", re.compile(r"""(?i)(?:passw(?:or)?d|token|secret|api[_-]?key)["']?\s*[:=]\s*["'](?=[^"']*\d)(?=[^"']*[a-z])[\w+/=-]{20,}["']""")),
    ("an address in the home network", re.compile(r"(?<![\d.])(?:192\.168|10\.\d{1,3}|172\.(?:1[6-9]|2\d|3[01]))\.\d{1,3}\.\d{1,3}(?![\d./]|\.\d)")),
]
EMAIL = re.compile(r"(?<![\w.+-])([\w.+-]+)@((?:[\w-]+\.)+([a-z]{2,}))\b", re.I)


class Held(Exception):
    """Nothing was sent, and this is why."""


def git(where, *what, given=None, fails=False, env=None):
    done = subprocess.run(["git", "-c", f"safe.directory={where}", "-C", where, *what], input=given, capture_output=True, env={**os.environ, **(env or {})})
    if done.returncode:
        if fails:
            return None
        raise Held(f"git {' '.join(what[:3])} did not work: {done.stderr.decode(errors='replace').strip()[-300:]}")
    return done.stdout.decode(errors="replace").strip()


def emails(line):
    for name, host, last in EMAIL.findall(line):
        host = host.lower()
        if not (last.lower() in IMAGES or host.endswith((".invalid", ".example")) or re.search(r"(^|\.)example\.(org|com|net)$", host)
                or "noreply" in name.lower() or "noreply" in host or host == "github.com"):
            yield host


def finds(line):
    """What this added line looks like, or None."""
    for what, pattern in LOOKS_LIKE:
        if pattern.search(line):
            return what
    return "an email address" if any(emails(line)) else None


class Mirror:
    def __init__(self, nas, github, folder, setup=()):
        """`nas`: the folder both repositories are in. `github`: where to send. `folder`: what this keeps for itself."""
        self.nas, self.folder, self.store = nas, folder, os.path.join(folder, "mirror.git")
        os.makedirs(folder, exist_ok=True)
        if not os.path.isdir(self.store):
            subprocess.run(["git", "init", "-q", "--bare", self.store], check=True)
            git(self.store, "remote", "add", "origin", github)
        for name, value in setup:
            git(self.store, "config", name, value)

    def path(self, name):
        return os.path.join(self.folder, name)

    def ref(self, name):
        return git(self.store, "rev-parse", "-q", "--verify", name, fails=True)

    def looked_at(self):
        try:
            with open(self.path("mirror-looked-at.txt")) as file:
                return set(file.read().split())
        except FileNotFoundError:
            return set()

    def bring(self, part):
        """The NAS's newest commit of a part, with its history, in this mirror's own store."""
        # Through a file: git does not read a repository of another owner over `fetch`, and atlas/ has one.
        with tempfile.TemporaryDirectory(dir=self.folder) as work:
            pack = os.path.join(work, "part.bundle")
            git(os.path.join(self.nas, part), "bundle", "create", "-q", pack, "refs/heads/main")
            git(self.store, "fetch", "-q", "--no-tags", pack, f"+refs/heads/main:refs/nas/{part}")

    def look_through(self, part, there):
        """Every line that the new commits add, also when a later one takes it out: the history goes to GitHub too."""
        log = git(self.store, "log", "-p", "--no-color", "--no-ext-diff", "--no-renames", "--diff-merges=first-parent", "--format=%x01%H%n%B", f"refs/nas/{part}", "--not", there)
        fine = self.looked_at()
        for one in log.split("\x01")[1:]:
            commit, _, rest = one.partition("\n")
            file, words = None, True
            for line in rest.split("\n"):
                if line.startswith("diff --git "):
                    words = False
                elif line.startswith("+++ ") and not words:
                    file = line[4:].removeprefix("b/")
                elif words or line.startswith("+"):
                    # Without the diff's own "+", which could be the start of an address: "+" and "@decorator.of.python".
                    what = finds(line if words else line[1:])
                    if what and commit not in fine:
                        raise Held(f"commit {commit[:7]} of {part} adds what looks like {what}, in {file or 'its message'}. Nothing was sent.")

    def put(self, tree, path, entry):
        """The tree with what is at `path` replaced. `entry` is (mode, kind, id)."""
        first, _, rest = path.partition("/")
        rows = {}
        for row in (git(self.store, "ls-tree", "-z", tree) if tree else "").split("\0"):
            if row:
                about, name = row.split("\t", 1)
                rows[name] = tuple(about.split())
        if rest:
            under = rows.get(first)
            entry = ("040000", "tree", self.put(under[2] if under and under[1] == "tree" else None, rest, entry))
        rows[first] = entry
        return git(self.store, "mktree", "-z", given="".join(f"{mode} {kind} {held}\t{name}\0" for name, (mode, kind, held) in rows.items()).encode())

    def commit(self, tree, parents, words):
        return git(self.store, "commit-tree", tree, *(part for parent in parents for part in ("-p", parent)), given=words.encode(), env=WHO)

    def sent(self):
        return {part: self.ref(f"refs/sent/{part}") for part in PARTS}

    def one_pass(self):
        """Sends what is new. Says what it did, or None when there was nothing to do."""
        heads = {part: git(os.path.join(self.nas, part), "rev-parse", "refs/heads/main") for part in PARTS}
        if heads == self.sent():
            return None
        git(self.store, "fetch", "-q", "--no-tags", "origin", "+refs/heads/main:refs/remotes/origin/main")
        there = self.ref("refs/remotes/origin/main")
        for part in PARTS:
            self.bring(part)
        heads = {part: self.ref(f"refs/nas/{part}") for part in PARTS}
        if there != self.ref("refs/sent/main"):
            # Somebody else was here, such as a pull request that was closed. Fine, as long as the NAS has it all.
            for part in PARTS:
                known = git(self.store, "log", "--format=%T", heads[part]).split()
                if self.ref(f"{there}:{part}") not in known:
                    raise Held(f"GitHub's {part} has something the NAS does not have. Bring it to the NAS first. Nothing was sent.")
        now, said = there, []
        for part, name in PARTS.items():
            if git(self.store, "merge-base", "--is-ancestor", heads[part], now, fails=True) is not None:
                continue
            self.look_through(part, there)
            new = git(self.store, "log", "--no-merges", "--format=%s", heads[part], "--not", there).split("\n")
            tree = self.put(f"{now}^{{tree}}", part, ("040000", "tree", self.ref(f"{heads[part]}^{{tree}}")))
            more = "\n\n" + "\n".join(f"- {line}" for line in new[:40]) if len(new) > 1 else ""
            now = self.commit(tree, (now, heads[part]), f"{name}: {new[0] or 'the newest from the NAS'}{more}\n")
            said.append(f"{len(new)} new from {part}")
        for path, source in COPIES.items():
            wanted = git(self.store, "ls-tree", now, "--", source).split()[:3]
            if wanted and self.ref(f"{now}:{path}") != wanted[2]:
                now = self.commit(self.put(f"{now}^{{tree}}", path, tuple(wanted)), (now,), f"{path}: as it is in {source}\n")
                said.append(f"{path} renewed")
        for part in PARTS:
            if self.ref(f"{now}:{part}") != self.ref(f"{heads[part]}^{{tree}}"):
                raise Held(f"{part} came out different from the NAS. Nothing was sent.")
        if now != there:
            git(self.store, "push", "-q", "origin", f"{now}:refs/heads/main")        # never by force: this only adds
        git(self.store, "update-ref", "refs/sent/main", now)
        for part in PARTS:
            git(self.store, "update-ref", f"refs/sent/{part}", heads[part])
        return f"GitHub is at {now[:7]}: {', '.join(said)}" if said else f"GitHub already had it all, at {now[:7]}"

    def run(self):
        """A pass, one at a time. (went well, what to say or None)."""
        with open(self.path("mirror.lock"), "w") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            try:
                good, said = True, self.one_pass()
            except Held as why:
                good, said = False, str(why)
            state = self.state()
            # A pass that found nothing to do still ends an older trouble.
            if said or not state.get("good", True):
                with open(self.path("mirror.json.new"), "w") as file:
                    json.dump({"at": time.strftime("%Y-%m-%d %H:%M"), "good": good, "said": said or "GitHub has it all"}, file)
                os.replace(self.path("mirror.json.new"), self.path("mirror.json"))
            return good, said

    def state(self):
        try:
            with open(self.path("mirror.json")) as file:
                return json.load(file)
        except (FileNotFoundError, ValueError):
            return {}


UNITS = os.path.join(HOME, ".config/systemd/user")
SERVICE = f"""[Unit]
Description=ATLAS: GitHub follows the NAS (tools/mirror.py)

[Service]
Type=oneshot
Environment=HOME={HOME}
ExecStart=/usr/bin/python3 -B {ROOT}/tools/mirror.py
TimeoutStartSec=300
"""
TIMER = """[Unit]
Description=ATLAS: GitHub follows the NAS, every two minutes

[Timer]
OnCalendar=*:0/2
AccuracySec=10s

[Install]
WantedBy=timers.target
"""


def systemctl(*what, fails=False):
    return subprocess.run(["systemctl", "--user", *what], check=not fails, capture_output=fails).returncode == 0


def timer(on, unit="atlas-mirror", service=SERVICE, when=TIMER):
    """Puts the timer in this user's own units and starts it, or stops it and takes it out. tools/release.py has one too."""
    held = [os.path.join(UNITS, f"{unit}.{kind}") for kind in ("service", "timer")]
    # What `systemctl enable` makes. Made here, because the user's systemd may have been started when the home
    # folder was somewhere else (the NAS's was, on Dec 3, 2026). It then reads this folder after its next start.
    wanted = os.path.join(UNITS, "timers.target.wants", f"{unit}.timer")
    if on:
        os.makedirs(os.path.dirname(wanted), exist_ok=True)
        for path, words in zip(held, (service, when)):
            with open(path, "w") as file:
                file.write(words)
        if not os.path.lexists(wanted):
            os.symlink(held[1], wanted)
        systemctl("daemon-reload")
        if not systemctl("cat", f"{unit}.timer", fails=True):
            systemctl("--runtime", "link", *held)       # until then it is told where they are
        systemctl("restart", f"{unit}.timer")
    else:
        systemctl("stop", f"{unit}.timer", fails=True)
        systemctl("--runtime", "disable", f"{unit}.timer", f"{unit}.service", fails=True)
        for path in (wanted, *held):
            if os.path.lexists(path):
                os.remove(path)
        systemctl("daemon-reload")


def main():
    asked = argparse.ArgumentParser()
    for name in ("install", "remove", "state"):
        asked.add_argument(f"--{name}", action="store_true")
    asked.add_argument("--looked-at", metavar="COMMIT")
    asked = asked.parse_args()
    if asked.install or asked.remove:
        timer(asked.install)
        print("mirror: GitHub follows the NAS, every two minutes" if asked.install else "mirror: the timer is off")
        return
    copy = os.path.join(HOME, "atlas-github")
    mirror = Mirror(os.path.dirname(ROOT), git(copy, "remote", "get-url", "origin"), os.path.join(HOME, ".cache/atlas-desktop-client/mirror"),
                    [("core.sshCommand", git(copy, "config", "core.sshCommand"))])
    if asked.state:
        state = mirror.state()
        print(f"mirror: {state['at']}, {'sent' if state['good'] else 'HELD BACK'}: {state['said']}" if state else "mirror: it has done nothing yet")
        return
    if asked.looked_at:
        # The whole name of a commit there is, so that nothing else is let through by accident.
        whole = next((found for part in PARTS if (found := git(os.path.join(mirror.nas, part), "rev-parse", "-q", "--verify", f"{asked.looked_at}^{{commit}}", fails=True))), None)
        if not whole:
            sys.exit("mirror: neither repository has that commit")
        with open(mirror.path("mirror-looked-at.txt"), "a") as file:
            file.write(whole + "\n")
    good, said = mirror.run()
    if not good:
        sys.exit(f"mirror: {said}")
    if said:
        print(f"mirror: {said}", flush=True)


if __name__ == "__main__":
    main()

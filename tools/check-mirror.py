#!/usr/bin/env python3
"""Checks tools/mirror.py with two small repositories and a pretend GitHub in a folder of its own. Sends nothing.

    python3 tools/check-mirror.py
"""
import importlib.util, os, shutil, subprocess, sys, tempfile

sys.dont_write_bytecode = True
ROOT = os.path.realpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
spec = importlib.util.spec_from_file_location("mirror", os.path.join(ROOT, "tools/mirror.py"))
mirror = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mirror)

TMP = tempfile.mkdtemp(prefix="check-mirror-")
NAS, GITHUB, ELSEWHERE = (os.path.join(TMP, name) for name in ("nas", "github.git", "elsewhere"))
WHO = ["-c", "user.name=T", "-c", "user.email=t@example.org", "-c", "init.defaultBranch=main", "-c", "protocol.file.allow=always"]
bad = 0


def check(what, good, got=""):
    global bad
    print(f"{'ok ' if good else 'BAD'}  {what}{'' if good else f'  {got}'}")
    bad += not good


def git(where, *what):
    done = subprocess.run(["git", *WHO, "-C", where, *what], capture_output=True, text=True)
    if done.returncode:
        raise SystemExit(f"check-mirror: git {' '.join(what)}: {done.stderr}")
    return done.stdout.strip()


def write(where, name, words):
    at = os.path.join(where, name)
    os.makedirs(os.path.dirname(at), exist_ok=True)
    with open(at, "w") as file:
        file.write(words)


def commit(where, name, words, message):
    write(where, name, words)
    git(where, "add", name)
    git(where, "commit", "-q", "-m", message)
    return git(where, "rev-parse", "HEAD")


def main_is():
    return git(GITHUB, "rev-parse", "main")


def same(part):
    return git(GITHUB, "rev-parse", f"main:{part}") == git(os.path.join(NAS, part), "rev-parse", "HEAD^{tree}")


atlas, desktop = (os.path.join(NAS, part) for part in mirror.PARTS)
for part in (atlas, desktop):
    os.makedirs(part)
    git(part, "init", "-q", "-b", "main")
commit(atlas, "server/a.py", "one\n", "Atlas starts")
commit(desktop, "tools/github/mac-app.yml", "name: one\n", "Desktop starts")
# GitHub as it is today: both brought in with git subtree, and files of its own beside them.
git(TMP, "init", "-q", "-b", "main", ELSEWHERE)
commit(ELSEWHERE, "AGENTS.md", "rules\n", "Rules")
commit(ELSEWHERE, ".github/workflows/mac-app.yml", "name: one\n", "Workflow")
for part in mirror.PARTS:
    git(ELSEWHERE, "subtree", "add", "-q", f"--prefix={part}", os.path.join(NAS, part), "main")
git(TMP, "clone", "-q", "--bare", ELSEWHERE, GITHUB)
git(ELSEWHERE, "remote", "add", "origin", GITHUB)

folder = os.path.join(TMP, "kept")
the = mirror.Mirror(NAS, GITHUB, folder)
start = main_is()
good, said = the.run()
check("the first pass, with GitHub level, sends nothing", good and main_is() == start, said)
check("the next one has nothing to say", the.run() == (True, None))

commit(atlas, "server/a.py", "two\n", "Atlas gets better")
last = commit(atlas, "server/b.py", "new\n", "Atlas gets a second file")
write(atlas, "notes.txt", "loose\n")
good, said = the.run()
check("two new commits go, with their history", good and same("atlas") and same("atlas_desktop_client") and last in git(GITHUB, "log", "--format=%H", "main").split(), said)
check("main only grew", git(GITHUB, "merge-base", start, "main") == start)
check("GitHub's own files stay", git(GITHUB, "show", "main:AGENTS.md") == "rules")
check("loose files stay on the NAS", "atlas/notes.txt" not in git(GITHUB, "ls-tree", "-r", "--name-only", "main").split())
check("the commit says what is new", "Atlas gets a second file" in git(GITHUB, "log", "-1", "--format=%s", "main") and "- Atlas gets better" in git(GITHUB, "log", "-1", "--format=%b", "main"))
check("it carries nobody's email address", git(GITHUB, "log", "-1", "--format=%ae %ce", "main") == "mirror@atlas.invalid mirror@atlas.invalid")

commit(desktop, "tools/github/mac-app.yml", "name: two\n", "The Mac app is built another way")
good, said = the.run()
check("the workflow at the root follows the one in tools/github", good and git(GITHUB, "show", "main:.github/workflows/mac-app.yml") == "name: two" and same("atlas_desktop_client"), said)

before = main_is()
git(atlas, "commit", "-q", "--amend", "-m", "Atlas gets a second file, said better")
write(atlas, "server/b.py", "newer\n")
git(atlas, "commit", "-q", "-a", "--amend", "--no-edit")
good, said = the.run()
check("a commit that was made over goes too, and never by force", good and same("atlas") and git(GITHUB, "merge-base", before, "main") == before, said)

# What must not go. The words are put together here, so that this file does not trip the look-through itself.
for what, line in (("a GitHub key", "ghp" + "_" + "a1" * 18), ("a private key", "-----BEGIN " + "PRIVATE KEY-----"), ("an address in the home network", "http://192.168" + ".1.20:4533"),
                   ("an email address", "write to someone" + "@" + "mail.com"), ("a password or a key", "api_key" + ' = "' + "0a1b2c3d" * 4 + '"'), ("a sign-in token", "eyJ" + "hbGciOiJFUzI1NiIs" + ".eyJ" + "pc3MiOiJBTVBXZWJQ" + ".x")):
    held = main_is()
    git(atlas, "branch", "-f", "good")
    commit(atlas, "server/c.py", line + "\n", "Slip")
    gone = commit(atlas, "server/c.py", "clean\n", "Slip taken out again")
    good, said = the.run()
    check(f"held back, also when a later commit takes it out: {what}", not good and main_is() == held and what in (said or "") and "server/c.py" in said, said)
    check("  and the words are not repeated", line not in (said or ""))
    git(atlas, "reset", "-q", "--hard", "good")
check("nothing of it stays in the way", the.run()[0] and the.state()["good"], the.state())
for fine in ("icon_16x16@2x.png", "172.16.0.0/12", "me@example.org", "noreply@anthropic.com", "git@github.com:a/b", "version 10.15.7", "token = settings[\"token\"]", "https://100.100.152.72", 'password = "' + "x" * 24 + '"'):
    check(f"not mistaken for a secret: {fine[:28]}", mirror.finds(fine) is None, mirror.finds(fine))
commit(atlas, "server/e.py", "@contextlib" + ".contextmanager\ndef alone():\n    yield\n", "A decorator at the start of a line")
good, said = the.run()
check("not mistaken for an address: a decorator at the start of an added line", good and same("atlas"), said)
git(atlas, "branch", "-f", "good")
held = main_is()
commit(atlas, "server/c.py", "someone" + "@" + "mail.com\n", "Slip at the start of a line")
good, said = the.run()
check("held back: an address at the start of an added line", not good and main_is() == held and "an email address" in (said or ""), said)
git(atlas, "reset", "-q", "--hard", "good")
slip = commit(atlas, "server/d.py", "ask someone" + "@" + "mail.com\n", "An address that may go")
good, _ = the.run()
write(folder, "mirror-looked-at.txt", slip + "\n")
check("a commit that was looked at may go", not good and the.run()[0] and same("atlas"))

git(ELSEWHERE, "pull", "-q", "--ff-only", "origin", "main")
commit(ELSEWHERE, "AGENTS.md", "new rules\n", "Rules, renewed")
git(ELSEWHERE, "push", "-q", "origin", "main")
commit(atlas, "server/a.py", "three\n", "Atlas again")
good, said = the.run()
check("a change to GitHub's own files is kept", good and same("atlas") and git(GITHUB, "show", "main:AGENTS.md") == "new rules", said)
git(ELSEWHERE, "pull", "-q", "--ff-only", "origin", "main")
commit(ELSEWHERE, "atlas/server/a.py", "from GitHub\n", "Merged on GitHub")
git(ELSEWHERE, "push", "-q", "origin", "main")
there = main_is()
commit(atlas, "server/a.py", "four\n", "Atlas once more")
good, said = the.run()
check("something on GitHub that the NAS lacks is never written over", not good and main_is() == there and "does not have" in said, said)
check("  and the state says so", the.state()["good"] is False)

shutil.rmtree(TMP)
print("check-mirror: all good" if not bad else f"check-mirror: {bad} wrong")
sys.exit(bool(bad))

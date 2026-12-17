"""Check that the NAS really has what deploy/nas-state.json says.

  python3 deploy/fingerprint.py              prints a read-only command for Joey to paste in the TrueNAS shell
  python3 deploy/fingerprint.py --compare    reads the pasted output (stdin, or --file PATH) and compares

The command only reads files and prints sha256 values; it changes nothing on the NAS. It has no '#' characters,
because Joey's TrueNAS shell commands never contain comment lines.
"""
import argparse
import json
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def load(name):
    with open(os.path.join(ROOT, "deploy", name)) as f:
        return json.load(f)


def command(targets):
    files = " ".join(t["dest"] for t in targets["files"])
    app = targets["app"]["dest"]
    cmd = ("sudo bash -c 'cd %s || exit 1; for f in %s; do if [ -f \"$f\" ]; then s=$(sha256sum \"$f\" | cut -c1-64); else s=none; fi; "
           "echo \"$s  $f\"; done; if [ -d %s ]; then s=$(cd %s && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum | sha256sum | cut -c1-64); "
           "else s=none; fi; echo \"$s  %s/\"'") % (targets["beets_dir"], files, app, app, app)
    assert "#" not in cmd
    return cmd


def compare(text, targets, state):
    seen = {}
    for line in text.splitlines():
        m = re.match(r"^\s*([0-9a-f]{64}|none)\s+(\S+)\s*$", line)
        if m:
            seen[m.group(2).rstrip("/")] = m.group(1)
    ok = True
    for t in targets["files"]:
        want, got = state["files"].get(t["dest"], "none"), seen.get(t["dest"])
        ok &= report(t["dest"], want, got)
    ok &= report(targets["app"]["dest"], state["app"], seen.get(targets["app"]["dest"]))
    print()
    print("The NAS matches deploy/nas-state.json (%s)." % state["release"] if ok else
          "The NAS and deploy/nas-state.json disagree. Don't build a release until that's understood.")
    return ok


def report(dest, want, got):
    if got is None:
        print("  ?  %-28s not in the pasted output" % dest)
        return False
    if got == want:
        print("  ok %-28s %s" % (dest, got[:12]))
        return True
    print("  !! %-28s NAS has %s, record says %s" % (dest, got[:12], want[:12]))
    return False


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--compare", action="store_true")
    p.add_argument("--file")
    a = p.parse_args()
    targets, state = load("targets.json"), load("nas-state.json")
    if not a.compare:
        print(command(targets))
        return 0
    text = open(a.file).read() if a.file else sys.stdin.read()
    return 0 if compare(text, targets, state) else 1


if __name__ == "__main__":
    sys.exit(main())

# Used Dec 6, 2026 after amcover2 (see docs/history/amcover-NOTES.md). Run from the repo:
#   sudo docker exec -i -u 568 -e BEETSDIR=/config/beets ix-navidrome-doctor-1 /venv/bin/python - < docs/examples/amcover-fill.py
"""Run animated_cover.py over albums imported since Nov 24 that have no cover.webp, the way beets' hook does.
Run in Doctor's container as Doctor's user, fed on stdin. Adds cover.webp files only; never replaces one (no --force).
Prints one line per album, then a summary."""
import json
import os
import subprocess
import sys
import time

from beets import config, library

config.resolve()
lib = library.Library(config["library"].as_filename(), config["directory"].as_filename())
since = time.mktime(time.strptime("2026-11-24", "%Y-%m-%d"))
todo = sorted((a for a in lib.albums() if a.added >= since
               and not os.path.exists(os.path.join(os.fsdecode(a.path), "cover.webp"))), key=lambda a: a.added)
print("albums to try: %d" % len(todo), flush=True)
env = dict(os.environ, PATH="/venv/bin:" + os.environ.get("PATH", ""))
tally, saved = {}, []
for i, a in enumerate(todo, 1):
    d = os.fsdecode(a.path)
    cmd = ["python3", "/config/beets/scripts/animated_cover.py", d, a.albumartist, a.album,
           "--year=%s" % (a.year or ""), "--disambig=%s" % (a.albumdisambig or "")]
    try:
        r = subprocess.run(cmd, capture_output=True, text=True, timeout=900, env=env, cwd="/tmp")
        out = (r.stdout + r.stderr).strip().splitlines()
    except subprocess.TimeoutExpired:
        out = ["timed out after 15 minutes"]
    last = next((l for l in reversed(out) if l.startswith("[animated-cover]")), out[-1] if out else "no output")
    last = last.replace("[animated-cover] ", "")
    if os.path.exists(os.path.join(d, "cover.webp")):
        kind = "saved"
        saved.append("%s - %s" % (a.albumartist, a.album))
    elif "no animated cover" in last:
        kind = "Apple has no animated cover"
    elif "ambiguous" in last:
        kind = "ambiguous match, skipped"
    elif "no confident" in last:
        kind = "not found on Apple Music"
    else:
        kind = "error"
    tally[kind] = tally.get(kind, 0) + 1
    print("%3d/%d  %-28s %s - %s%s" % (i, len(todo), kind, a.albumartist, a.album,
                                       "" if kind != "error" else "  (" + last[:200] + ")"), flush=True)
print("SUMMARY " + json.dumps({"tried": len(todo), "tally": tally, "saved": saved}, ensure_ascii=False), flush=True)

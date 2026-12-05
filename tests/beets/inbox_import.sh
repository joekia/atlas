#!/bin/sh
# Inbox imports with real beets and Doctor's own code, run by tools/nas-check.sh inside a throwaway copy of Doctor's
# container (no network). /doctor holds doctor/ from the repo.
#  - beets' hook plugin runs "python3 ..." after each album import, as it does for animated_cover.py. The test hook
#    needs requests, which only /venv has, and notes which Python ran it.
#  - an import that replaces a copy keeps that copy's animated cover.webp when the new album comes in without one.
# PATH is the container's own, without /venv/bin, as Doctor runs. Prints one line per check, exits 1 if any failed.
set -e
T=$(mktemp -d)
cat > $T/hookcheck.py <<'PY'
import sys
import requests  # noqa: F401  what animated_cover.py needs
open(sys.argv[1] + "/hook-ran", "w").write(sys.executable)
PY
cat > $T/config.yaml <<CFG
directory: $T/lib
library: $T/lib.db
plugins: [hook]
hook:
  hooks:
    - event: album_imported
      command: python3 $T/hookcheck.py "{album.path}"
import:
  write: yes
  copy: yes
  quiet: yes
CFG
mkdir -p $T/review/First $T/review/Second $T/data
for d in First Second; do
  for n in 1 2; do ffmpeg -loglevel error -f lavfi -i anullsrc=r=44100:cl=stereo -t 1 $T/review/$d/0$n.flac; done
done
/venv/bin/python - "$T" <<'PY'
import sys, mutagen
T = sys.argv[1]
for d in ("First", "Second"):
    for n in (1, 2):
        f = mutagen.File("%s/review/%s/0%d.flac" % (T, d, n))
        f.update(album="Camino", albumartist="X", artist="X", title="Song %d" % n, tracknumber=str(n), date="2011")
        f.save()
PY
BEETSDIR=$T /venv/bin/beet -c $T/config.yaml ls >/dev/null 2>&1
PATH=/usr/local/bin:/usr/bin:/bin BEETSDIR=$T DOCTOR_DATA=$T/data DOCTOR_REVIEW=$T/review \
DOCTOR_INBOX_TRASH=$T/inbox-trash DOCTOR_INTAKE=$T/intake DOCTOR_QUARANTINE=$T/quarantine DOCTOR_SLSKD_DONE=$T/complete \
DOCTOR_PY=/venv/bin/python ND_USER= /venv/bin/python - "$T" <<'PY'
import importlib.util, os, sys
T = sys.argv[1]
sys.path.insert(0, "/doctor")
spec = importlib.util.spec_from_file_location("library_doctor", "/doctor/library_doctor.py")
ld = importlib.util.module_from_spec(spec)
sys.modules["__main__"] = ld          # the inbox and intake reach Doctor through __main__
spec.loader.exec_module(ld)
inbox = ld.inbox
bad = 0
def check(name, ok, detail=""):
    global bad
    bad += not ok
    print("  %s %s%s" % ("ok  " if ok else "FAIL", name, "" if ok else "  " + str(detail)))

LOOKUPS = {}
def entry(key):
    path = os.path.join(T, "review", key)
    return {"key": key, "name": key, "path": path, "files": sorted(os.listdir(path))} if os.path.isdir(path) else None
inbox.entry = entry
inbox.lookup_of = lambda e: LOOKUPS.get(e["key"], {"result": {"albums": [{"n": 0}]}})

msg = inbox.run_import({"key": "First", "choices": ["0=asis"], "dup": "keep"})
first = next(iter(ld.LIB.albums()), None)
check("an Inbox import goes in", msg.startswith("Imported X – Camino") and first is not None, msg)
d = os.fsdecode(first.path) if first else ""
ran = os.path.join(d, "hook-ran")
check("beets' hook ran after it", os.path.exists(ran))
check("  with Doctor's Python, which has requests", os.path.exists(ran) and open(ran).read().startswith("/venv/bin/python"),
      open(ran).read() if os.path.exists(ran) else "no hook-ran")

open(os.path.join(d, "cover.webp"), "wb").write(b"the animated cover the old copy had")
LOOKUPS["Second"] = {"result": {"albums": [{"n": 0, "asisDups": [{"id": first.id}]}]}}
msg = inbox.run_import({"key": "Second", "choices": ["0=asis"], "dup": "replace"})
albums = list(ld.LIB.albums())
check("replacing it: the new copy is in, the old one in the trash", msg.endswith("Kept the animated cover from the copy you had.")
      and "The copy you had is in the trash" in msg and len(albums) == 1, msg)
d2 = os.fsdecode(albums[0].path) if albums else ""
cov = os.path.join(d2, "cover.webp")
check("  the new copy has the old copy's animated cover", os.path.exists(cov) and open(cov, "rb").read() == b"the animated cover the old copy had")
batch = [b for b in inbox.api_bin()["batches"] if b["origin"] == "replace"]
kept = [os.path.join(r, f) for b in batch for r, _, fs in os.walk(inbox.batch_path(b["id"])) for f in fs if f == "cover.webp"]
check("  and the trash still has it, for a restore", len(batch) == 1 and len(kept) == 1)

open(cov, "wb").write(b"a cover the hook just made")
check("an album that already has one keeps it", inbox.carry_covers(batch[0]["id"], [{"dir": d2}]) == 0
      and open(cov, "rb").read() == b"a cover the hook just made")
os.remove(cov)
o1, o2 = os.path.join(T, "lib", "X", "(2021) Camino"), os.path.join(T, "lib", "X", "Other")
os.makedirs(o1); os.makedirs(o2)
check("two albums imported, neither in the old copy's folder: nothing is guessed",
      inbox.carry_covers(batch[0]["id"], [{"dir": o1}, {"dir": o2}]) == 0 and not os.listdir(o1) and not os.listdir(o2))
check("one album imported to a new folder (another year): it gets the one cover",
      inbox.carry_covers(batch[0]["id"], [{"dir": o1}]) == 1 and os.path.exists(os.path.join(o1, "cover.webp")))
check("a batch that's gone: nothing happens", inbox.carry_covers("l:not there", [{"dir": d2}]) == 0 and not os.path.exists(cov))
sys.exit(1 if bad else 0)
PY

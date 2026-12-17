#!/bin/sh
# Delete an album and put it back, with real beets and Doctor's own code, run by tools/nas-check.sh inside a
# throwaway copy of Doctor's container (no network). /doctor holds doctor/ from the repo.
# The Delete album button in Atlas sends Doctor's trash_album; Inbox -> Trash puts the batch back (restore_batch).
# Prints one line per check and exits 1 if any failed.
set -e
T=$(mktemp -d)
cat > $T/config.yaml <<CFG
directory: $T/lib
library: $T/lib.db
plugins: []
import:
  write: yes
  copy: yes
  quiet: yes
CFG
mkdir -p $T/in/Keep $T/in/Gone $T/data $T/review
for n in 1 2; do ffmpeg -loglevel error -f lavfi -i anullsrc=r=44100:cl=stereo -t 1 $T/in/Gone/0$n.flac; done
ffmpeg -loglevel error -f lavfi -i anullsrc=r=44100:cl=stereo -t 1 $T/in/Keep/01.flac
/venv/bin/python - "$T" <<'PY'
import sys, mutagen
T = sys.argv[1]
for path, album, n in ((T + "/in/Gone/01.flac", "Gone", 1), (T + "/in/Gone/02.flac", "Gone", 2), (T + "/in/Keep/01.flac", "Keep", 1)):
    f = mutagen.File(path)
    f.update(album=album, albumartist="X", artist="X", title="%s %d" % (album, n), tracknumber=str(n))
    f.save()
PY
BEETSDIR=$T /venv/bin/beet -c $T/config.yaml import -A $T/in/Gone $T/in/Keep >/dev/null 2>&1
BEETSDIR=$T DOCTOR_DATA=$T/data DOCTOR_REVIEW=$T/review DOCTOR_INBOX_TRASH=$T/inbox-trash DOCTOR_INTAKE=$T/intake \
DOCTOR_QUARANTINE=$T/quarantine DOCTOR_SLSKD_DONE=$T/complete DOCTOR_PY=/venv/bin/python ND_USER= \
/venv/bin/python - "$T" <<'PY'
import importlib.util, os, sys
T = sys.argv[1]
sys.path.insert(0, "/doctor")
spec = importlib.util.spec_from_file_location("library_doctor", "/doctor/library_doctor.py")
ld = importlib.util.module_from_spec(spec)
sys.modules["__main__"] = ld          # the inbox and intake reach Doctor through __main__
spec.loader.exec_module(ld)
bad = 0
def check(name, ok, detail=""):
    global bad
    bad += not ok
    print("  %s %s%s" % ("ok  " if ok else "FAIL", name, "" if ok else "  " + str(detail)))

gone = next(a for a in ld.LIB.albums() if a.album == "Gone")
aid, paths = gone.id, sorted(os.fsdecode(i.path) for i in gone.items())
msg = ld.do_action({"op": "trash_album", "id": str(aid)})
check("delete: Doctor says so", msg.startswith("Moved X") and "(2 files)" in msg, msg)
check("delete: the album is out of beets", ld.LIB.get_album(aid) is None)
check("delete: its files left the library", not any(os.path.exists(p) for p in paths))
check("delete: the other album is untouched", [a.album for a in ld.LIB.albums()] == ["Keep"])
listed = [b for b in ld.inbox.api_bin()["batches"] if b["origin"] == "library"]
check("Inbox -> Trash lists it, 2 songs, 14 days", len(listed) == 1 and "Gone" in (listed[0]["label"] or "") and listed[0]["audio"] == 2 and listed[0]["daysLeft"] == 14, listed)
check("the trash is hidden from Navidrome", os.path.exists(os.path.join(ld.TRASH, ".ndignore")))
msg = ld.inbox.restore_batch(listed[0]["id"])
back = [a for a in ld.LIB.albums() if a.album == "Gone"]
check("put back: Doctor says so", "is back in the library (2 tracks)" in msg, msg)
check("put back: in beets again with both songs", len(back) == 1 and len(list(back[0].items())) == 2)
check("put back: the files are where they were", all(os.path.exists(p) for p in paths))
check("put back: the trash batch is gone", not ld.inbox.api_bin()["batches"])
check("an album that's already gone: a plain answer", ld.do_action({"op": "trash_album", "id": "99999"}) == "Album already gone.")
sys.exit(1 if bad else 0)
PY

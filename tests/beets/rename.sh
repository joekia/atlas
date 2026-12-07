#!/bin/sh
# Rename an album and its disambiguation, with real beets and Doctor's own code, run by tools/nas-check.sh inside a
# throwaway copy of Doctor's container (no network). /doctor holds doctor/ from the repo.
# The Rename button on Atlas's album page sends Doctor's album_rename, which runs atlas_beets.py rename.
# Prints one line per check and exits 1 if any failed.
set -e
T=$(mktemp -d)
cat > $T/config.yaml <<CFG
directory: $T/lib
library: $T/lib.db
plugins: []
paths:
  default: \$albumartist/(\$year) \$album%aunique{}/\$track \$title
import:
  write: yes
  copy: yes
  quiet: yes
  duplicate_action: keep
CFG
mkdir -p $T/in/Old $T/in/Same1 $T/in/Same2 $T/in/Stray $T/data $T/review
for d in Old/01 Old/02 Same1/01 Same2/01 Stray/01; do ffmpeg -loglevel error -f lavfi -i anullsrc=r=44100:cl=stereo -t 1 $T/in/$d.flac; done
/venv/bin/python - "$T" <<'PY'
import sys, mutagen
T = sys.argv[1]
for d, album, n in (("Old", "Old Name", 1), ("Old", "Old Name", 2), ("Same1", "Same", 1), ("Same2", "Same", 1), ("Stray", "Stray", 1)):
    f = mutagen.File("%s/in/%s/0%d.flac" % (T, d, n))
    f.update(album=album, albumartist="X", artist="X", title="%s %d" % (d, n), tracknumber=str(n), date="2001")
    f.save()
PY
BEETSDIR=$T /venv/bin/beet -c $T/config.yaml import -A $T/in/Old $T/in/Same1 $T/in/Same2 $T/in/Stray >/dev/null 2>&1
BEETSDIR=$T DOCTOR_DATA=$T/data DOCTOR_REVIEW=$T/review DOCTOR_INBOX_TRASH=$T/inbox-trash DOCTOR_INTAKE=$T/intake \
DOCTOR_QUARANTINE=$T/quarantine DOCTOR_SLSKD_DONE=$T/complete DOCTOR_PY=/venv/bin/python ND_USER= \
DOCTOR_ATLAS_URL=http://127.0.0.1:9 /venv/bin/python - "$T" <<'PY'
import importlib.util, os, sys
T = sys.argv[1]
sys.path.insert(0, "/doctor")
spec = importlib.util.spec_from_file_location("library_doctor", "/doctor/library_doctor.py")
ld = importlib.util.module_from_spec(spec)
sys.modules["__main__"] = ld          # the inbox and intake reach Doctor through __main__
spec.loader.exec_module(ld)
from mediafile import MediaFile
bad = 0
def check(name, ok, detail=""):
    global bad
    bad += not ok
    print("  %s %s%s" % ("ok  " if ok else "FAIL", name, "" if ok else "  " + str(detail)))
def album(name):
    return next(a for a in ld.LIB.albums() if a.album == name)
def dirs(a):
    return sorted({os.path.dirname(os.fsdecode(i.path)) for i in a.items()})

old = album("Old Name")
aid, old_dir = old.id, dirs(old)[0]
with open(os.path.join(old_dir, "cover.jpg"), "wb") as fh:
    fh.write(b"\xff\xd8\xff\xe0 not really a jpeg")
old.artpath = os.fsencode(os.path.join(old_dir, "cover.jpg"))
old.store()
for extra in ("cover.webp", "booklet.pdf"):
    open(os.path.join(old_dir, extra), "w").close()

# a $ and a % stay as typed (beet modify would read them as a template)
msg, after = ld.album_rename(aid, "  New $title 50% (Live)\n", "first pressing")
a = ld.LIB.get_album(aid)
new_dir = dirs(a)[0]
check("rename: Doctor says so", msg == "Renamed. beets moved the folder to match.", msg)
check("rename: Atlas gets the names back", after == {"title": "New $title 50% (Live)", "disambig": "first pressing"}, after)
check("rename: beets has the new title and disambig", a.album == "New $title 50% (Live)" and a.albumdisambig == "first pressing", (a.album, a.albumdisambig))
check("rename: every track has them too", all(i.album == a.album and i.albumdisambig == "first pressing" for i in a.items()))
tags = [MediaFile(os.fsdecode(i.path)) for i in a.items()]
check("rename: the tags in the files say so", all(m.album == a.album and m.albumdisambig == "first pressing" for m in tags),
      [(m.album, m.albumdisambig) for m in tags])
check("rename: the folder moved", new_dir == os.path.join(T, "lib", "X", "(2001) New $title 50% (Live)"), new_dir)
check("rename: the cover beets knows moved with it", os.fsdecode(a.artpath) == os.path.join(new_dir, "cover.jpg") and os.path.exists(os.fsdecode(a.artpath)))
check("rename: the animated cover and booklet followed", all(os.path.exists(os.path.join(new_dir, e)) for e in ("cover.webp", "booklet.pdf")))
check("rename: the old folder is gone", not os.path.exists(old_dir), os.listdir(old_dir) if os.path.exists(old_dir) else "")

msg, after = ld.album_rename(aid, "New $title 50% (Live)", "first pressing")
check("same names again: nothing to change", msg == "Nothing to change." and after["title"] == "New $title 50% (Live)", msg)
check("an empty title is refused", ld.album_rename(aid, "   ", None)[0] == "Couldn't rename: the album needs a title.")
check("an album that's gone: a plain answer", ld.album_rename(99999, "X", None)[0] == "That album isn't in beets any more.")
check("refusals count as refused in Atlas", all(m.startswith(ld.API_REFUSED) for m in ("Couldn't rename: x", "That album isn't in beets any more.")))

# the disambig alone, through do_action (Atlas's API path); two albums called Same: beets brackets it in the folder
s1, s2 = sorted((a for a in ld.LIB.albums() if a.album == "Same"), key=lambda a: a.id)
msg = ld.do_action({"op": "album_rename", "aid": str(s1.id), "disambig": "blue album"})
s1 = ld.LIB.get_album(s1.id)
check("disambig only: Doctor says so", msg.startswith("Renamed."), msg)
check("disambig only: the title stays, the disambig is set", s1.album == "Same" and s1.albumdisambig == "blue album", (s1.album, s1.albumdisambig))
check("disambig only: in the file's tags", MediaFile(os.fsdecode(next(iter(s1.items())).path)).albumdisambig == "blue album")
check("disambig only: beets puts it in the folder name next to its twin", dirs(s1)[0].endswith("(2001) Same [blue album]"), dirs(s1))
msg = ld.do_action({"op": "album_rename", "aid": str(s1.id), "disambig": ""})
check("disambig cleared", ld.LIB.get_album(s1.id).albumdisambig == "" and msg.startswith("Renamed"), msg)

# a folder with music beets doesn't know: that file and the extras stay put, and Doctor says so
st = album("Stray")
st_dir = dirs(st)[0]
open(os.path.join(st_dir, "bonus.flac"), "w").close()
open(os.path.join(st_dir, "notes.txt"), "w").close()
msg = ld.do_action({"op": "album_rename", "aid": str(st.id), "title": "Stray Cats"})
check("stray music: renamed, and Doctor names what stayed", msg.startswith("Renamed.") and "bonus.flac, notes.txt" in msg, msg)
check("stray music: the old folder keeps them", sorted(os.listdir(st_dir)) == ["bonus.flac", "notes.txt"], os.listdir(st_dir))
check("stray music: the album moved", dirs(ld.LIB.get_album(st.id))[0].endswith("(2001) Stray Cats"))
msg = ld.do_action({"op": "album_rename", "aid": str(st.id), "title": "--Stray", "disambig": "-x"})
st = ld.LIB.get_album(st.id)
check("a name that starts with a dash is a name, not an option", (st.album, st.albumdisambig) == ("--Stray", "-x"), (msg, st.album, st.albumdisambig))
sys.exit(1 if bad else 0)
PY

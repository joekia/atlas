#!/bin/sh
# The musical key written into song files (songkey1), with real beets and Doctor's own code, run by tools/nas-check.sh
# inside a throwaway copy of Doctor's container (no network). /doctor holds doctor/ from the repo.
# The nightly fill-in (atlas_beets.py backfill) reads Atlas's songkeys.json and writes each key into the file's own
# key tag: one tag, nothing else in the file touched, never beside or over a key that is there. Then the undo.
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
mkdir -p $T/off $T/in/K $T/data $T/review $T/atlas
sed 's/write: yes/write: no/' $T/config.yaml > $T/off/config.yaml
for n in 01 02 03 04 05 06 07 08 12 13 14 15 16 20 21 22 23 24 25; do ffmpeg -loglevel error -f lavfi -i sine=f=440:r=44100 -t 1 $T/in/K/$n.flac; done
ffmpeg -loglevel error -f lavfi -i sine=f=440:r=44100 -t 1 -c:a libmp3lame -q:a 9 $T/in/K/09.mp3
ffmpeg -loglevel error -f lavfi -i sine=f=440:r=44100 -t 1 -c:a aac -b:a 64k -movflags +faststart $T/in/K/10.m4a
ffmpeg -loglevel error -f lavfi -i sine=f=440:r=48000 -t 1 -c:a libopus -b:a 32k $T/in/K/11.opus
cp $T/in/K/09.mp3 $T/in/K/17.mp3; cp $T/in/K/10.m4a $T/in/K/18.m4a; cp $T/in/K/11.opus $T/in/K/19.opus; cp $T/in/K/09.mp3 $T/in/K/26.mp3
/venv/bin/python - "$T" <<'PY'
import sys, mutagen
from mutagen.flac import Picture
T = sys.argv[1]
for n in (1, 2, 3, 4, 5, 6, 7, 8, 12, 13, 14, 15, 16, 20, 21, 22, 23, 24, 25):
    f = mutagen.File("%s/in/K/%02d.flac" % (T, n))
    f.update(album="Keys", albumartist="X", artist="X", title="Song %02d" % n, tracknumber=str(n), date="2001",
             musicbrainz_releasetrackid="aaaaaaaa-0000-4000-8000-0000000000%02d" % n)
    if n == 1:      # tags beets holds no field for, a tag with two values, and a picture: all must come through
        f["BARCODE"] = "0123456789012"
        f["MY_OWN_TAG"] = "keep me"
        f["GENRE"] = ["Rock", "Indie"]
        f["LYRICS"] = "la la\nla"
        pic = Picture()
        pic.type, pic.mime, pic.data = 3, "image/png", b"\x89PNG\r\n\x1a\n" + b"p" * 300
        f.add_picture(pic)
    if n == 2:
        f["INITIALKEY"] = "Am"
    if n == 3:
        f["KEY"] = "Cm"
    if n == 21:
        f["KEY"] = ["", "Am"]
    if n == 22:
        f["TITLE"] = "Cafe\u0301 22"
    f.save(**({"padding": lambda i: 0} if n == 23 else {}))
for name, easy in (("09.mp3", True), ("10.m4a", True), ("17.mp3", True), ("18.m4a", True), ("26.mp3", True)):
    f = mutagen.File("%s/in/K/%s" % (T, name), easy=easy)
    if f.tags is None:
        f.add_tags()
    f.update(album="Keys", albumartist="X", artist="X", title="Song " + name[:2], tracknumber=name[:2], date="2001")
    f.save()
for n in ("11", "19"):
    f = mutagen.File("%s/in/K/%s.opus" % (T, n))
    f.update(album="Keys", albumartist="X", artist="X", title="Song " + n, tracknumber=n, date="2001")
    if n == "19":
        f["KEY"] = "Cm"
    f.save()
from mutagen.id3 import ID3, TXXX
from mutagen.mp4 import MP4FreeForm
f = ID3("%s/in/K/17.mp3" % T)
f.add(TXXX(encoding=3, desc="INITIALKEY", text="Cm"))
f.save()
f = mutagen.File("%s/in/K/18.m4a" % T)
f["----:com.apple.iTunes:KEY"] = [MP4FreeForm(b"Cm")]
f.save()
f = ID3("%s/in/K/26.mp3" % T)
f.update_to_v23()
f.save(v2_version=3)
PY
BEETSDIR=$T /venv/bin/beet -c $T/config.yaml import -A $T/in/K >/dev/null 2>&1
BEETSDIR=$T DOCTOR_DATA=$T/data DOCTOR_REVIEW=$T/review DOCTOR_INBOX_TRASH=$T/inbox-trash DOCTOR_INTAKE=$T/intake \
DOCTOR_QUARANTINE=$T/quarantine DOCTOR_SLSKD_DONE=$T/complete DOCTOR_PY=/venv/bin/python ND_USER= \
DOCTOR_SONGKEYS=$T/atlas/songkeys.json DOCTOR_ATLAS_URL=http://127.0.0.1:9 /venv/bin/python - "$T" <<'PY'
import hashlib, importlib.util, json, os, subprocess, sys, time, unicodedata
T = sys.argv[1]
sys.path.insert(0, "/doctor")
spec = importlib.util.spec_from_file_location("library_doctor", "/doctor/library_doctor.py")
ld = importlib.util.module_from_spec(spec)
sys.modules["__main__"] = ld          # the inbox and intake reach Doctor through __main__
spec.loader.exec_module(ld)
import mutagen
from mediafile import MediaFile
bad = 0
def check(name, ok, detail=""):
    global bad
    bad += not ok
    print("  %s %s%s" % ("ok  " if ok else "FAIL", name, "" if ok else "  " + str(detail)))

LIBDIR = os.path.realpath(os.path.join(T, "lib"))
def item(n):
    return next(i for i in ld.LIB.items() if i.track == n)
def path(n):
    return os.fsdecode(item(n).path)
def relp(n):
    return os.path.relpath(path(n), LIBDIR)
def sha(n):
    return hashlib.sha256(open(path(n), "rb").read()).hexdigest()
def stat(n):
    s = os.stat(path(n))
    return [s.st_size, int(s.st_mtime)]
def raw(n):
    """Every tag in the file as mutagen sees it, and its pictures."""
    f = mutagen.File(path(n))
    tags = {str(k): [str(x) for x in v] if isinstance(v, list) else str(v) for k, v in (f.tags or {}).items()}
    pics = [hashlib.sha256(p.data).hexdigest() for p in getattr(f, "pictures", [])]
    return tags, pics
def audio_md5(n):
    """A checksum of the sound as it is stored in the file, whatever the format."""
    return subprocess.run(["ffmpeg", "-v", "error", "-i", path(n), "-map", "0:a", "-c", "copy", "-f", "md5", "-"], capture_output=True, text=True).stdout.strip()
def helper(*args, env=None):
    e = dict(os.environ, **(env or {}))
    r = subprocess.run(["/venv/bin/python", "/doctor/atlas_beets.py"] + list(args), capture_output=True, text=True, env=e, timeout=300)
    try:
        return json.loads(r.stdout.strip().splitlines()[-1])
    except Exception:
        return {"ok": False, "stdout": r.stdout[-500:], "stderr": r.stderr[-1500:]}

ALL = tuple(range(1, 27))
# beets level with every file (an as-is import copies the file after reading it), except 13: there beets is behind,
# as it is for a file something else wrote to since beets last read it.
old = time.time() - 3600
for n in ALL:
    os.utime(path(n), (old, old))
    it = item(n)
    it.mtime = it.current_mtime() - (500 if n == 13 else 0)
    it.store()
# 14: its key was written on an earlier night and beets was never told (the library was busy). 15: a file that got
# the very key Atlas has from somewhere else since beets last read it, not from the fill-in.
for n in (14, 15, 20):
    f = MediaFile(path(n))
    f.initial_key = "Em"
    f.save()
    os.utime(path(n), (old, old))
it = item(15)
it.mtime = it.current_mtime() - 500
it.store()
os.makedirs(os.path.join(T, "data"), exist_ok=True)
with open(os.path.join(T, "data", "backfill-keys.jsonl"), "w") as fh:
    for n in (14, 20):
        fh.write(json.dumps({"path": relp(n), "tag": "Em", "at": 1}) + "\n")
check("set-up: beets has a key for 02 only", [n for n in ALL if item(n).initial_key] == [2], [(n, item(n).initial_key) for n in ALL])

def row(n, tag, p=None):
    return {"path": unicodedata.normalize("NFC", p or relp(n)), "nd": "nd%d" % n, "mbt": "", "key": tag.rstrip("m"), "scale": "minor" if tag.endswith("m") else "major",
            "tag": tag, "src": "audiomuse", "at": 1, "own": "", "own_src": ""}
SONGS = {"t%d" % item(n).id: row(n, tag) for n, tag in ((1, "Em"), (2, "Dm"), (3, "Dm"), (7, "A#m"), (8, "F#"), (9, "Em"), (10, "F#m"),
                                                         (11, "C"), (12, "G"), (13, "B"), (14, "Em"), (15, "Em"), (16, "Dm"),
                                                         (17, "Em"), (18, "Em"), (19, "Em"), (20, "Dm"), (21, "Em"), (22, "Em"), (23, "Em"),
                                                         (24, "Em"), (25, "Em"), (26, "Em"))}
SONGS["t%d" % item(5).id] = row(5, "Em", "X/(2001) Other/01 Not this file.flac")     # the number of a song that left
SONGS["t%d" % item(6).id] = dict(row(6, "Am"), tag="A# minor")                        # a long name: beets would store Am
def write_songs():
    with open(os.path.join(T, "atlas", "songkeys.json"), "w", encoding="utf-8") as fh:
        json.dump({"v": 1, "at": 1, "songs": SONGS}, fh)
write_songs()

# Joey's "It's fine" on a short file: tied to the file's size and time.
with open(ld.IGNORE_FILE, "w") as fh:
    json.dump(["playok:%s:%d:%d" % (relp(12), stat(12)[0], stat(12)[1]), "inc:7"], fh)

before = {n: (sha(n), stat(n), raw(n)) for n in ALL}
sound = {n: audio_md5(n) for n in ALL}
size_1 = stat(1)[0]
check("set-up: every file's sound has a checksum", all(len(v) > 10 for v in sound.values()), sound)

r = helper("backfill", "--no-bpm", "--no-lyrics")
check("not switched on: the nightly run writes no key and says why", r.get("ok") and "songkeys-on" in r["key"].get("off", "") and r["key"]["written"] == 0, r)
r = helper("backfill", "--no-bpm", "--no-lyrics", "--key-limit", "5", env={"DOCTOR_SONGKEYS": os.path.join(T, "nowhere.json")})
check("no file from Atlas: nothing to do, and that is not an error", r.get("ok") and r["key"]["todo"] == 0 and r["key"]["written"] == 0 and not r["key"].get("error"), r)
r = helper("backfill", "--no-bpm", "--no-lyrics", env={"BEETSDIR": os.path.join(T, "off")})
check("beets set not to write tags: the key step does nothing at all", r.get("ok") and r["key"].get("off") and r["key"]["written"] == 0, r)
r = helper("backfill", "--no-key", "--no-bpm", "--no-lyrics")
check("--no-key: the step is left out", r.get("ok") and r["key"] is None, r)
check("so far no file and no item changed", all(sha(n) == before[n][0] and stat(n) == before[n][1] for n in ALL)
      and [n for n in ALL if ld.LIB.get_item(item(n).id).initial_key] == [2])

r = helper("backfill", "--no-bpm", "--no-lyrics", "--key-limit", "1")
check("--key-limit 1: one song gets its key and the run stops there", r.get("ok") and r["key"]["done"] == 1 and r["key"]["written"] == 1, r)
check("songkeys-on switches the nightly step on", helper("songkeys-on").get("ok") and os.path.exists(os.path.join(T, "data", "keys-on")))
# A night when things go wrong: 24 can't be saved, and the library is held when beets is told of 25.
FAIL = """
import sqlite3, sys
sys.path.insert(0, "/doctor")
import mediafile
from beets import library
save, store = mediafile.MediaFile.save, library.Item.store
def bad_save(self, *a, **k):
    if "Song 24" in str(self.filename): raise OSError("no room")
    return save(self, *a, **k)
def bad_store(self, *a, **k):
    if b"Song 25" in self.path: raise sqlite3.OperationalError("database is locked")
    return store(self, *a, **k)
mediafile.MediaFile.save, library.Item.store = bad_save, bad_store
import atlas_beets
sys.argv = ["atlas_beets.py", "backfill", "--no-bpm", "--no-lyrics"]
atlas_beets.main()
"""
x = subprocess.run(["/venv/bin/python", "-c", FAIL], capture_output=True, text=True, timeout=300)
last = {}
for l in open(os.path.join(T, "data", "backfill-keys.jsonl")):
    last[json.loads(l)["path"]] = json.loads(l)["tag"]
st = json.load(open(os.path.join(T, "data", "backfill.json")))
check("a held library ends the run with the reason, and leaves no lock behind", x.returncode == 1 and "locked" in (st.get("error") or "")
      and not os.path.exists(os.path.join(T, "data", "backfill.lock")), (x.stdout[-300:], x.stderr[-600:]))
check("a file that can't be saved: the file, beets and the list all say it has no key", sha(24) == before[24][0] and not item(24).initial_key
      and item(24).get("atlas_key_source") is None and last.get(relp(24)) == "" and st["key"]["left"].get("unwritten") == 1, (last, st))
check("the file written when the library was held is in the list, though beets doesn't know yet",
      MediaFile(path(25)).initial_key == "Em" and not item(25).initial_key and last.get(relp(25)) == "Em")
r2 = helper("backfill", "--no-bpm", "--no-lyrics")
k = r2.get("key") or {}
check("the full run: every song Atlas has a good key for and beets has none for is looked at",
      r2.get("ok") and k.get("todo") == 11 and k.get("done") == 11 and k.get("known") == 25, r2)
check("the next night writes the three that were left, 25 only into beets", k.get("written") == 3, r2)
check("why the others were left: a KEY tag, a key that came with the file, and a row for another file",
      k.get("left") == {"file has a key": 7, "another file": 1}, k)

want = {1: "Em", 7: "A#m", 8: "F#", 9: "Em", 10: "F#m", 11: "C", 12: "G", 13: "B", 14: "Em", 16: "Dm", 22: "Em", 23: "Em", 24: "Em", 25: "Em", 26: "Em"}
got = {n: (MediaFile(path(n)).initial_key, item(n).initial_key, item(n).get("atlas_key_source")) for n in want}
check("each of them has its key in the file, in beets, and the mark that it came from AudioMuse",
      got == {n: (t, t, "audiomuse") for n, t in want.items()}, got)
tags = lambda n: raw(n)[0]
check("FLAC: the tag is INITIALKEY", tags(1).get("initialkey") == ["Em"] and tags(7).get("initialkey") == ["A#m"], tags(1))
check("MP3: the tag is TKEY, and the file is still the ID3 version it was", str(mutagen.File(path(9)).tags.get("TKEY")) == "Em"
      and mutagen.File(path(9)).tags.version[:2] == (2, 4), mutagen.File(path(9)).tags.version)
check("M4A: the tag is the iTunes initialkey atom", [bytes(v).decode() for v in mutagen.File(path(10)).tags.get("----:com.apple.iTunes:initialkey", [])] == ["F#m"],
      list(mutagen.File(path(10)).tags.keys()))
check("Opus: the tag is INITIALKEY", tags(11).get("initialkey") == ["C"], tags(11))
t1, p1 = raw(1)
t0, p0 = before[1][2]
check("nothing else in the file changed: every other tag as it was, the ones beets has no field for too",
      {k: v for k, v in t1.items() if k != "initialkey"} == t0 and t1.get("barcode") == ["0123456789012"]
      and t1.get("my_own_tag") == ["keep me"] and t1.get("genre") == ["Rock", "Indie"] and t1.get("lyrics") == ["la la\nla"], (t0, t1))
check("the picture is the same picture", p1 == p0 and len(p1) == 1)
check("the sound is the same sound and the file is no bigger: the tag went into the spare room",
      audio_md5(1) == sound[1] and stat(1)[0] == size_1, (stat(1)[0], size_1))
check("in every file that got a key the sound is byte for byte what it was, with no spare room (23) and M4A too",
      all(audio_md5(n) == sound[n] for n in want), [n for n in want if audio_md5(n) != sound[n]])
from mutagen.id3 import ID3
check("an MP3 with ID3v2.3 tags keeps that version", ID3(path(26)).version[:2] == (2, 3), ID3(path(26)).version)
for n in (9, 10, 11, 23, 26):
    tn, t0n = raw(n)[0], before[n][2][0]
    key_names = [k for k in tn if k not in t0n]
    check("%s: one tag more, the others as they were" % os.path.basename(path(n))[-4:],
          len(key_names) == 1 and {k: v for k, v in tn.items() if k in t0n} == t0n, (key_names, t0n, tn))
check("beets is level with each file it was level with before", all(item(n).mtime == stat(n)[1] for n in want if n not in (13, 14, 25)),
      [(n, item(n).mtime, stat(n)[1]) for n in want])
check("where beets was behind the file it still is, so the weekly update reads that file", item(13).mtime < stat(13)[1], (item(13).mtime, stat(13)))
check("14: its key was in the file from an earlier night, so the file was not written again", sha(14) == before[14][0] and stat(14) == before[14][1])

same = lambda n: sha(n) == before[n][0] and stat(n) == before[n][1]
check("02 had a key (INITIALKEY): file and beets as they were, no mark", same(2) and item(2).initial_key == "Am" and item(2).get("atlas_key_source") is None)
check("03 has a KEY tag, which beets can't see: left alone, no second key beside it",
      same(3) and not item(3).initial_key and "initialkey" not in tags(3) and tags(3).get("key") == ["Cm"], tags(3))
check("04 is not in Atlas's list: left alone", same(4) and not item(4).initial_key)
check("05: the row under its number is another file's: left alone", same(5) and not item(5).initial_key)
check("06: a long key name is never passed to beets (it would store A# minor as Am): left alone", same(6) and not item(6).initial_key)
check("15 came with a key of its own that the fill-in never wrote: left alone, no mark",
      same(15) and not item(15).initial_key and item(15).get("atlas_key_source") is None)

check("a key under another name in an MP3, M4A or Opus, or behind an empty value: left alone, no second key beside it",
      all(same(n) and not item(n).initial_key for n in (17, 18, 19, 21)))
check("20: Atlas has another key now than the one written: file and beets as they were", same(20) and not item(20).initial_key and item(20).get("atlas_key_source") is None)
lines = [json.loads(l) for l in open(os.path.join(T, "data", "backfill-keys.jsonl"))]
done_lines = {l["path"]: l for l in lines if l.get("new")}
check("the list of written files: the key before each save, then the file's size and time before and after",
      all(done_lines[relp(n)]["tag"] == t and done_lines[relp(n)]["old"] == before[n][1] and done_lines[relp(n)]["new"] == stat(n)
          and any(l["path"] == relp(n) and not l.get("new") for l in lines[:lines.index(done_lines[relp(n)])]) for n, t in want.items() if n != 14)
      and len(done_lines) == len(want) - 1, lines)
st = json.load(open(os.path.join(T, "data", "backfill.json")))
check("backfill.json carries the key step's count, and the run finished", st.get("finished") and st["key"]["written"] == 3 and st["step"] == "done", st)

scans = []
ld.nd_rescan_async = lambda: scans.append(1)
ld.inbox.after_backfill()
ignore = set(json.load(open(ld.IGNORE_FILE)))
check("Doctor carries the \"It's fine\" mark over to the file's new time, and keeps the rest",
      "playok:%s:%d:%d" % (relp(12), stat(12)[0], stat(12)[1]) in ignore and "inc:7" in ignore and len(ignore) == 3, ignore)
ld.inbox.after_backfill()
check("and only once", len(set(json.load(open(ld.IGNORE_FILE)))) == 3)

mid = {n: (sha(n), stat(n)) for n in ALL}
r3 = helper("backfill", "--no-bpm", "--no-lyrics")
check("a second night writes nothing and touches no file", r3.get("ok") and r3["key"]["written"] == 0 and r3["key"]["todo"] == 8
      and all((sha(n), stat(n)) == mid[n] for n in ALL), r3)

n_scans = len(scans)
ld.inbox.after_backfill()
check("Navidrome is asked to scan after a night that wrote keys, not after one that didn't", n_scans == 2 and len(scans) == 2, scans)

# The weekly `beet update -M` copies each changed file's tags over beets'.
u = subprocess.run(["/venv/bin/beet", "-c", os.path.join(T, "config.yaml"), "update", "-M"], capture_output=True, text=True,
                   env=dict(os.environ, BEETSDIR=T))
after_update = {n: (item(n).initial_key, item(n).get("atlas_key_source")) for n in want}
check("after beets' weekly update every key and every mark is still there", after_update == {n: (t, "audiomuse") for n, t in want.items()},
      (after_update, u.stdout[-300:], u.stderr[-300:]))
check("and the update changed no file", all((sha(n), stat(n)) == mid[n] for n in ALL))
check("the update reads in the key that came with file 15, as the file's own (no mark)", item(15).initial_key == "Em" and item(15).get("atlas_key_source") is None)

# The undo. 16's key was changed by hand since: that one is no longer ours to take out.
f = MediaFile(path(16))
f.initial_key = "Gm"
f.save()
# 7's too, and there beets has read it (the weekly update).
f = MediaFile(path(7))
f.initial_key = "Gm"
f.save()
it = item(7)
it.initial_key, it.mtime = "Gm", it.current_mtime()
it.store()
it = item(13)
it.mtime = it.current_mtime() - 500
it.store()
mid = {n: (sha(n), stat(n)) for n in ALL}
d0 = helper("songkeys-undo", env={"BEETSDIR": os.path.join(T, "off")})
check("undo refuses when beets is set not to write tags", d0.get("ok") is False and all((sha(n), stat(n)) == mid[n] for n in ALL), d0)
time.sleep(1.1)
d = helper("songkeys-undo", "--dry")
check("undo --dry counts and changes nothing", d.get("ok") and d["dry"] and d["marked"] == 15 and d["removed"] == 13
      and d["left"] == {"changed since": 2} and all((sha(n), stat(n)) == mid[n] for n in ALL), d)
d = helper("songkeys-undo")
check("undo takes out the keys the fill-in wrote", d.get("ok") and d["removed"] == 13 and d["left"] == {"changed since": 2}, d)
gone = [n for n in want if n not in (7, 16)]
check("gone from the files, from beets, and the mark with them",
      all(MediaFile(path(n)).initial_key is None and not item(n).initial_key and item(n).get("atlas_key_source") is None for n in gone),
      [(n, MediaFile(path(n)).initial_key, item(n).initial_key) for n in gone])
check("keys changed by hand stay, whether beets has read them (7) or not (16)", MediaFile(path(16)).initial_key == "Gm"
      and MediaFile(path(7)).initial_key == "Gm" and item(7).initial_key == "Gm")
check("beets is level with the files again, and still behind where it was behind", item(1).mtime == stat(1)[1] and item(13).mtime < stat(13)[1])
after = {n: (sha(n), stat(n)) for n in ALL}
r = helper("backfill", "--no-bpm", "--no-lyrics")
check("the next night leaves them out: the undo switched the step off", r.get("ok") and r["key"].get("off") and all((sha(n), stat(n)) == after[n] for n in ALL), r)
check("keys the fill-in never wrote are untouched by the undo", same(2) and same(3) and MediaFile(path(15)).initial_key == "Em" and tags(3).get("key") == ["Cm"])
t1, p1 = raw(1)
check("file 01 is back to the tags it had, picture and sound too, at the size it was",
      t1 == t0 and p1 == p0 and all(audio_md5(n) == sound[n] for n in ALL) and stat(1)[0] == size_1, (t0, t1))
time.sleep(1.1)
helper("songkeys-on")
r4 = helper("backfill", "--no-bpm", "--no-lyrics")
check("and switched on again the fill-in puts them back", r4.get("ok") and r4["key"]["written"] == 13 and MediaFile(path(1)).initial_key == "Em", r4)
ld.inbox.after_backfill()
check("the \"It's fine\" mark followed the file through all of it", "playok:%s:%d:%d" % (relp(12), *stat(12)) in json.load(open(ld.IGNORE_FILE)))
sys.exit(1 if bad else 0)
PY
rm -rf $T

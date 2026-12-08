#!/bin/sh
# Artists' English names (their sort names), with real beets and Doctor's own code, run by tools/nas-check.sh inside a
# throwaway copy of Doctor's container (no network). /plugins holds plugins/engtitles.py, /doctor holds doctor/.
# Atlas's editor (Doctor's artist_english -> atlas_beets.py artist) and the carry-over on import (engtitles).
# Prints one line per check and exits 1 if any failed.
set -e
T=$(mktemp -d)
cat > $T/config.yaml <<CFG
directory: $T/lib
library: $T/lib.db
pluginpath: /plugins
plugins: []
paths:
  default: \$albumartist/(\$year) \$album%aunique{}/\$track \$title
import:
  write: yes
  copy: yes
  quiet: yes
  duplicate_action: keep
CFG
printf 'plugins: [engtitles]\n' > $T/plug.yaml
for d in D G E W K H L M N; do mkdir -p $T/in/$d; done
mkdir -p $T/data $T/review
fl() { ffmpeg -loglevel error -f lavfi -i anullsrc=r=44100:cl=stereo -t 1 "$1"; }
fl $T/in/D/01.flac; fl $T/in/D/02.flac; fl $T/in/G/01.flac; fl $T/in/W/01.flac; fl $T/in/K/01.flac; fl $T/in/H/01.flac
fl $T/in/L/01.flac; fl $T/in/M/01.flac; fl $T/in/N/01.flac
ffmpeg -loglevel error -f lavfi -i anullsrc=r=44100:cl=stereo -t 1 -c:a libmp3lame -q:a 9 $T/in/E/01.mp3
ffmpeg -loglevel error -f lavfi -i anullsrc=r=44100:cl=stereo -t 1 -c:a aac -b:a 64k $T/in/E/02.m4a
/venv/bin/python - "$T" <<'PY'
import sys, mutagen
T = sys.argv[1]
X = "11111111-1111-4111-8111-111111111111"     # 草東沒有派對 on MusicBrainz
Y = "33333333-3333-4333-8333-333333333333"     # a different 上山, on MusicBrainz
def tag(path, easy=False, **kw):
    f = mutagen.File(path, easy=easy)
    if f.tags is None:
        f.add_tags()
    f.update(**kw)
    f.save()
tag(T + "/in/D/01.flac", album="山歌", albumartist="上山", artist="上山", title="一", tracknumber="1", date="2019")
tag(T + "/in/D/02.flac", album="山歌", albumartist="上山", artist="上山, 某人", artists=["上山", "某人"], title="二",
    tracknumber="2", date="2019")
tag(T + "/in/G/01.flac", album="Other", albumartist="上山", artist="上山", title="x", tracknumber="1", date="2001",
    musicbrainz_albumartistid=Y, musicbrainz_artistid=Y, albumartistsort="Kamiyama", artistsort="Kamiyama")
tag(T + "/in/E/01.mp3", True, album="醜奴兒", albumartist="草東沒有派對", artist="草東沒有派對", title="醜", tracknumber="1",
    date="2016", musicbrainz_albumartistid=X, musicbrainz_artistid=X, albumartistsort="No Party For Cao Dong",
    artistsort="No Party For Cao Dong")
tag(T + "/in/E/02.m4a", True, album="醜奴兒", albumartist="草東沒有派對", artist="草東", title="爛泥", tracknumber="2",
    date="2016", musicbrainz_albumartistid=X, musicbrainz_artistid=X, albumartistsort="No Party For Cao Dong")
tag(T + "/in/W/01.flac", album="Blue", albumartist="Weezer", artist="Weezer", title="Undone", tracknumber="1",
    date="1994", artistsort="Weezer", albumartistsort="Weezer")
tag(T + "/in/K/01.flac", album="Ночь", albumartist="досвидошь", artist="досвидошь", title="а", tracknumber="1", date="2020")
tag(T + "/in/H/01.flac", album="Dash", albumartist="-M-", artist="-M-", title="d", tracknumber="1", date="2000")
tag(T + "/in/L/01.flac", album="День", albumartist="досвидошь", artist="досвидошь", title="б", tracknumber="1", date="2022")
tag(T + "/in/M/01.flac", album="新", albumartist="上山", artist="上山", title="三", tracknumber="1", date="2023")
tag(T + "/in/N/01.flac", album="瓦合", albumartist="草東沒有派對", artist="草東沒有派對", title="山海", tracknumber="1",
    date="2023", musicbrainz_albumartistid=X, musicbrainz_artistid=X)
# the multi-value credits beets' MusicBrainz and Spotify imports leave (K and L have none, like a bare as-is import)
from mediafile import MediaFile
def lists(path, **kw):
    f = MediaFile(path)
    for k, v in kw.items():
        setattr(f, k, v)
    f.save()
lists(T + "/in/D/01.flac", artists=["上山"], albumartists=["上山"])
lists(T + "/in/D/02.flac", albumartists=["上山"])
lists(T + "/in/E/01.mp3", artists=["草東沒有派對"], mb_artistids=[X], artists_sort=["No Party For Cao Dong"],
      albumartists=["草東沒有派對"], mb_albumartistids=[X], albumartists_sort=["No Party For Cao Dong"])
lists(T + "/in/E/02.m4a", artists=["草東"], mb_artistids=[X], albumartists=["草東沒有派對"], mb_albumartistids=[X],
      albumartists_sort=["No Party For Cao Dong"])
PY
for d in D G E W K H; do BEETSDIR=$T /venv/bin/beet -c $T/config.yaml import -A $T/in/$d >/dev/null 2>&1; done
BEETSDIR=$T DOCTOR_DATA=$T/data DOCTOR_REVIEW=$T/review DOCTOR_INBOX_TRASH=$T/inbox-trash DOCTOR_INTAKE=$T/intake \
DOCTOR_QUARANTINE=$T/quarantine DOCTOR_SLSKD_DONE=$T/complete DOCTOR_PY=/venv/bin/python ND_USER= \
DOCTOR_ATLAS_URL=http://127.0.0.1:9 /venv/bin/python - "$T" <<'PY'
import importlib.util, os, subprocess, sys
T = sys.argv[1]
X = "11111111-1111-4111-8111-111111111111"
sys.path.insert(0, "/doctor")
spec = importlib.util.spec_from_file_location("library_doctor", "/doctor/library_doctor.py")
ld = importlib.util.module_from_spec(spec)
sys.modules["__main__"] = ld          # the inbox and intake reach Doctor through __main__
spec.loader.exec_module(ld)
from mediafile import MediaFile
import mutagen
bad = 0
def check(name, ok, detail=""):
    global bad
    bad += not ok
    print("  %s %s%s" % ("ok  " if ok else "FAIL", name, "" if ok else "  " + str(detail)))
def album(name):
    return next(a for a in ld.LIB.albums() if a.album == name)
def items(name):
    return sorted(album(name).items(), key=lambda i: i.track)
def mf(i):
    return MediaFile(os.fsdecode(i.path))
def everything():
    return sorted((os.fsdecode(i.path), i.artist, i.albumartist, i.title, i.album) for i in ld.LIB.items())
def sorts(i):
    return (i.artist_sort, list(i.artists_sort or []), i.albumartist_sort, list(i.albumartists_sort or []))

start = everything()
weezer = [sorts(i) for i in items("Blue")]
other = [sorts(i) for i in items("Other")]

# ---- an artist without a MusicBrainz id (上山): only their own credits, not the other 上山's
msg, after = ld.artist_english("上山", None, "  Shangshan\n")
check("no MBID: Doctor says so", msg.startswith("English name saved."), msg)
check("no MBID: Atlas gets the name back, and what it was", after == {"name": "上山", "english": "Shangshan", "before": ""}, after)
d1, d2 = items("山歌")
check("no MBID: the album's sort names", album("山歌").albumartist_sort == "Shangshan"
      and list(album("山歌").albumartists_sort) == ["Shangshan"], (album("山歌").albumartist_sort, album("山歌").albumartists_sort))
check("no MBID: a song by them alone", sorts(d1) == ("Shangshan", ["Shangshan"], "Shangshan", ["Shangshan"]), sorts(d1))
check("no MBID: a shared song: theirs set, the other artist's left empty, the joined credit's left alone",
      sorts(d2) == ("", ["Shangshan", ""], "Shangshan", ["Shangshan"]), sorts(d2))
m1 = mf(d1)
check("no MBID: in the files", (m1.artist_sort, m1.albumartist_sort, m1.artists_sort, m1.albumartists_sort)
      == ("Shangshan", "Shangshan", ["Shangshan"], ["Shangshan"]),
      (m1.artist_sort, m1.albumartist_sort, m1.artists_sort, m1.albumartists_sort))
raw = mutagen.File(os.fsdecode(d1.path))
check("no MBID: FLAC tags ARTISTSORT and ALBUMARTISTSORT", raw.get("artistsort") == ["Shangshan"]
      and raw.get("albumartistsort") == ["Shangshan"], (raw.get("artistsort"), raw.get("albumartistsort")))
check("no MBID: the other 上山 (on MusicBrainz) is untouched", [sorts(i) for i in items("Other")] == other,
      [sorts(i) for i in items("Other")])
check("names, titles and folders stay", everything() == start, everything())
msg, _ = ld.artist_english("上山", None, "Shangshan")
check("same name again: nothing to change", msg == "Nothing to change.", msg)

# ---- an artist on MusicBrainz: every credit with their id, whatever spelling it uses
msg, after = ld.artist_english("草東沒有派對", X, "No Party")
e1, e2 = items("醜奴兒")
check("MBID: Doctor says so", msg.startswith("English name saved.") and after["before"] == "No Party For Cao Dong", (msg, after))
check("MBID: MP3 song", sorts(e1) == ("No Party", ["No Party"], "No Party", ["No Party"]), sorts(e1))
check("MBID: a song credited as 草東 with their id counts too", sorts(e2) == ("No Party", ["No Party"], "No Party", ["No Party"]), sorts(e2))
m1, m2 = mf(e1), mf(e2)
check("MBID: MP3 and M4A tags", (m1.artist_sort, m1.albumartist_sort, m2.artist_sort, m2.albumartist_sort)
      == ("No Party",) * 4, (m1.artist_sort, m1.albumartist_sort, m2.artist_sort, m2.albumartist_sort))
raw = mutagen.File(os.fsdecode(e1.path))
check("MBID: ID3 TSOP and TSO2", str(raw.tags.get("TSOP")) == "No Party" and str(raw.tags.get("TSO2")) == "No Party",
      (raw.tags.get("TSOP"), raw.tags.get("TSO2")))
check("a Latin artist is untouched", [sorts(i) for i in items("Blue")] == weezer, [sorts(i) for i in items("Blue")])
check("still: names, titles and folders stay", everything() == start)

# ---- the action Atlas sends, refusals
msg = ld.do_action({"op": "artist_english", "name": "досвидошь", "english": "dosvidosh"})
check("action: saved", msg.startswith("English name saved.") and items("Ночь")[0].artist_sort == "dosvidosh", msg)
msg = ld.do_action({"op": "artist_english", "name": "досвидошь"})
check("action: no English name sent: refused, nothing taken off", msg.startswith(ld.API_REFUSED)
      and items("Ночь")[0].artist_sort == "dosvidosh", msg)
msg, _ = ld.artist_english("Nobody At All", None, "x")
check("an artist beets doesn't have: refused", msg.startswith(ld.API_REFUSED) and "No songs by that artist" in msg, msg)
msg, _ = ld.artist_english("-M-", None, "-Em-")
check("a name that starts with a dash is a name", items("Dash")[0].artist_sort == "-Em-", msg)

# ---- on import: a new album by an artist the library has an English name for gets it (as-is: beets writes no tags)
def imp(d):
    r = subprocess.run(["/venv/bin/beet", "-c", T + "/config.yaml", "-c", T + "/plug.yaml", "import", "-A", T + "/in/" + d],
                       env=dict(os.environ, BEETSDIR=T), capture_output=True, text=True)
    return r.stdout + r.stderr
out = imp("L")
l1 = items("День")[0]
check("import: carried over (no MBID)", sorts(l1) == ("dosvidosh", [], "dosvidosh", []), (sorts(l1), out[-400:]))
check("import: in the file too", mf(l1).artist_sort == "dosvidosh" and mf(l1).albumartist_sort == "dosvidosh",
      (mf(l1).artist_sort, mf(l1).albumartist_sort))
out = imp("N")
n1 = items("瓦合")[0]
check("import: carried over by MusicBrainz id", sorts(n1)[0] == "No Party" and sorts(n1)[2] == "No Party", (sorts(n1), out[-400:]))
out = imp("M")
m1 = items("新")[0]
check("import: two artists called 上山: not guessed", sorts(m1) == ("", [], "", []), sorts(m1))

# ---- taking it off
msg, after = ld.artist_english("上山", None, "")
d1, d2 = items("山歌")
check("take off: Doctor says so", msg == "English name taken off." and after["before"] == "Shangshan", (msg, after))
check("take off: gone from beets", sorts(d1) == ("", [], "", []) and sorts(d2) == ("", [], "", []), (sorts(d1), sorts(d2)))
check("take off: and from the file", not mf(d1).artist_sort and not mf(d1).albumartist_sort, (mf(d1).artist_sort, mf(d1).albumartist_sort))
check("take off: the other 上山 still untouched", [sorts(i) for i in items("Other")] == other)
sys.exit(1 if bad else 0)
PY

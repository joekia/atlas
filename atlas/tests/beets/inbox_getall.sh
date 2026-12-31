#!/bin/sh
# One press for the songs of a playlist's "Get all" (getall1), with real beets and Doctor's own code, run by tools/nas-check.sh
# inside a throwaway copy of Doctor's container (no network). /doctor holds doctor/ from the repo.
#  - a song alone in its folder is ready, though beets calls it a poor match for its album
#  - two songs of one album in two folders, both pressed at once: the album comes in with the first, the second joins it
#  - a live version, a song that is here and a folder nobody asked for stay, each with its reason
#  - an import that fails leaves the others alone, and can be pressed again
#  - a start of Doctor in between: nothing is imported twice
# Prints one line per check, exits 1 if any failed.
set -e
T=$(mktemp -d)
mkdir -p $T/plugins $T/review $T/data $T/atlas
cat > $T/plugins/fakeall.py <<'PY'
from beets.autotag.hooks import AlbumInfo, TrackInfo
from beets.metadata_plugins import MetadataSourcePlugin

LOVE, SINGLE, HATE, STAGE = ("%d1111111-1111-4111-8111-111111111111" % n for n in (1, 2, 3, 4))
# As beets' own MusicBrainz plugin has it: a live album is an "album" with "live" among its kinds.
ALBUMS = {STAGE: ("Stop Making Sense", "Album; Live", ["Tune %d" % i for i in range(1, 11)]),
          LOVE: ("Love", "Album", ["Song %d" % i for i in range(1, 13)]), SINGLE: ("Song 4", "Single", ["Song 4"]), HATE: ("Hate", "Album", ["Other %d" % i for i in range(1, 11)])}


class FakeAllPlugin(MetadataSourcePlugin):
    def _album(self, album_id):
        name, kind, songs = ALBUMS[album_id]
        tracks = [TrackInfo(title=t, index=i, medium=1, medium_index=i, medium_total=len(songs), length=1.0, track_id="%s-%d" % (name, i), artist="X")
                  for i, t in enumerate(songs, 1)]
        return AlbumInfo(tracks, album=name, album_id=album_id, artist="X", artist_id="fake-artist", mediums=1, albumtype=kind.lower().split("; ")[0], albumtypes=kind.lower().split("; "), data_source="FakeAll")

    def candidates(self, items, artist, album, va_likely):
        return [self._album(a) for a, (_, _, songs) in ALBUMS.items() if any((i.title or "").startswith(s) for i in items for s in songs)]

    def item_candidates(self, item, artist, title):
        return []

    def album_for_id(self, album_id):
        return self._album(album_id) if album_id in ALBUMS else None

    def track_for_id(self, track_id):
        return None
PY
cat > $T/config.yaml <<CFG
directory: $T/lib
library: $T/lib.db
pluginpath: [$T/plugins]
plugins: [fakeall]
import:
  write: yes
  copy: yes
  quiet: yes
CFG
song() {  # song FOLDER ALBUM NUMBER TITLE
  mkdir -p "$T/review/$1"
  ffmpeg -loglevel error -f lavfi -i anullsrc=r=44100:cl=stereo -t 1 "$T/review/$1/0$3.flac"
  /venv/bin/python - "$T/review/$1/0$3.flac" "$2" "$3" "$4" <<'PY'
import sys, mutagen
f = mutagen.File(sys.argv[1])
f.update(album=sys.argv[2], albumartist="X", artist="X", title=sys.argv[4], tracknumber=sys.argv[3])
f.save()
PY
}
song "Four" Love 4 "Song 4"
song "Seven" Love 7 "Song 7"
song "Live" Love 5 "Song 5 (Live)"
song "Unasked" Hate 2 "Other 2"
song "Stage" "Stop Making Sense" 2 "Tune 2"
song "Broken" Hate 3 "Other 3"
cat > $T/atlas/wants.json <<'J'
{"items": [{"kind": "song", "artist": "X", "title": "Song 4", "album": "Love"}, {"kind": "song", "artist": "X", "title": "Song 7", "album": "Love"},
 {"kind": "song", "artist": "X", "title": "Song 5", "album": "Love"}, {"kind": "song", "artist": "X", "title": "Other 3", "album": "Hate"},
 {"kind": "song", "artist": "X", "title": "Tune 2", "album": "77"}]}
J
BEETSDIR=$T /venv/bin/beet -c $T/config.yaml ls >/dev/null 2>&1
PATH=/usr/local/bin:/usr/bin:/bin BEETSDIR=$T DOCTOR_DATA=$T/data DOCTOR_REVIEW=$T/review \
DOCTOR_INBOX_TRASH=$T/inbox-trash DOCTOR_INTAKE=$T/intake DOCTOR_QUARANTINE=$T/quarantine DOCTOR_SLSKD_DONE=$T/complete \
DOCTOR_PY=/venv/bin/python ND_USER= /venv/bin/python - "$T" <<'PY'
import os, sys
T = sys.argv[1]
LOVE = "11111111-1111-4111-8111-111111111111"
from doctor_here import check, done, ld
inbox = ld.inbox

def fresh():
    inbox._st["list"], inbox._st["songs"] = (0, None), (0, None)
def look_up():
    fresh()
    for e in inbox.entries():
        inbox.do_lookup(e)
def tell():
    fresh()
    return {i["name"]: i for i in inbox.api_inbox()["items"]}
def work():
    """What Doctor's worker does with the queue."""
    said = []
    while inbox._st["jobs"]:
        job = inbox._st["jobs"].pop(0)
        said.append(inbox.run_import(job))
        fresh()
    return said
def library():
    return sorted((i.album, i.track, i.title) for i in ld.LIB.items())

check("not looked up yet: not known", all(i["single"] is None and i["song"] is None for i in tell().values()), tell())
look_up()
now = tell()
check("each stands as it should", {k: v["single"] for k, v in now.items()} == {"Four": "ready", "Seven": "ready", "Live": "look", "Unasked": "look", "Stage": "look", "Broken": "ready"},
      {k: (v["single"], v["best"]) for k, v in now.items()})
check("  and is called by its song", {k: v["song"] for k, v in now.items()} == {"Four": "Song 4", "Seven": "Song 7", "Live": "Song 5 (Live)", "Unasked": "Other 2", "Stage": "Tune 2", "Broken": "Other 3"}, {k: v["song"] for k, v in now.items()})
check("  beets itself calls none of them ready", all(v["state"] == "look" for k, v in now.items() if k != "Four"), {k: v["state"] for k, v in now.items()})
into = lambda all: {k: v["into"] and v["into"]["album"] for k, v in all.items()}
named = {"Four": "Love", "Seven": "Love", "Live": None, "Unasked": None, "Stage": None, "Broken": "Hate"}
check("  the album each goes into is named (into1), also where beets likes the song's single better", into(now) == named and now["Four"]["best"][0]["album"] == "Song 4", (into(now), now["Four"]["best"]))
keys = [now[k]["key"] for k in ("Four", "Seven", "Live", "Unasked", "Broken")]
msg, started, left = inbox.import_bundle(keys)
check("one press: three go in, two stay with their reason", msg == "Importing 3…" and started == [keys[0], keys[1], keys[4]]
      and left == [{"key": keys[2], "why": "look"}, {"key": keys[3], "why": "look"}], (msg, started, left))
check("  while they are being worked on the page is told nothing about them", [tell()[k]["single"] for k in ("Four", "Seven", "Broken")] == [None] * 3)
check("  but still which album they go into", into(tell()) == named, into(tell()))
check("  pressed again meanwhile: nothing is queued twice", inbox.import_bundle(keys)[1] == [] and len(inbox._st["jobs"]) == 3)
# The third can't come in: its file is no music any more when its turn comes.
broken = os.path.join(T, "review", "Broken", "03.flac")
whole = open(broken, "rb").read()
st = os.stat(broken)
with open(broken, "r+b") as f:
    f.write(b"\0" * len(whole))
os.utime(broken, ns=(st.st_atime_ns, st.st_mtime_ns))
said = work()
check("the first brings its album, the one that was named, though it is in the queue as a single song", library() == [("Love", 4, "Song 4"), ("Love", 7, "Song 7")], (library(), said))
albums = list(ld.LIB.albums())
check("  and the second joins that one: one album, not two", len(albums) == 1 and albums[0].mb_albumid == LOVE and said[1].startswith("Added 1 song to X"), said)
check("one that can't come in says so, and stays", said[2].startswith("Couldn't import Broken") and "Broken" in tell(), said)
with open(broken, "wb") as f:
    f.write(whole)
fresh()
check("  its folder changed: looked up again first, not imported blindly", tell()["Broken"]["single"] is None and inbox.import_bundle([keys[4]])[2] == [{"key": keys[4], "why": "waits"}])
look_up()
check("  then it can be pressed again", inbox.import_bundle([keys[4]])[1] == [keys[4]] and work()[0].startswith("Imported X") and ("Hate", 3, "Other 3") in library(), library())

# Doctor starts anew: its queue is gone, what was imported is in the library, the lookups are on disk.
inbox._st["jobs"].clear()
shutil = __import__("shutil")
os.makedirs(os.path.join(T, "review", "Four again"))
src = next(os.fsdecode(i.path) for i in ld.LIB.items() if i.title == "Song 4")
shutil.copy(src, os.path.join(T, "review", "Four again", "04.flac"))
look_up()
again = tell()["Four again"]
check("a second copy of a song that is here: said, and not taken in", again["single"] == "here" and inbox.import_bundle([again["key"]])[2] == [{"key": again["key"], "why": "here"}], again)
check("  with the album it is on", again["into"]["album"] == "Love", again["into"])
n = len(library())
job = {"op": "import", "key": again["key"], "name": "Four again", "single": True}
said = inbox.run_import(job)
check("  also when it was queued before the first came in", said == "Couldn't import Four again: the song is in your library already." and len(library()) == n, said)
check("a folder that is gone", inbox.import_bundle(["0123456789ab"])[2] == [{"key": "0123456789ab", "why": "gone"}])
done()
PY

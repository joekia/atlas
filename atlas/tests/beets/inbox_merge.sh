#!/bin/sh
# "Merge into the album you have" from the Inbox, with real beets and Doctor's own code, run by tools/nas-check.sh
# inside a throwaway copy of Doctor's container (no network). /doctor holds doctor/ from the repo.
#  - the copies you already have are asked for on every read, not kept from when the folder was looked up
#  - a folder with the two missing songs of an album you have: they go in, tagged as the release you have, even
#    when the match picked for the folder is another edition
#  - a folder with a song the album already has: nothing is added, the file goes to the trash
#  - a folder whose songs aren't on the album's release by name: the merge refuses, nothing moves
#  - a song whose title is written in signs on the release: it is known by its length, and one that is only as long as its track
#    is asked about, and goes in after a yes
#  - two copies of the album already: the merge asks you to settle those first
# Prints one line per check, exits 1 if any failed.
set -e
T=$(mktemp -d)
mkdir -p $T/plugins $T/review $T/data
# Two editions of one album, as MusicBrainz would offer them: the 5-song one you have and a 3-song one.
cat > $T/plugins/fakemerge.py <<'PY'
from beets.autotag.hooks import AlbumInfo, TrackInfo
from beets.metadata_plugins import MetadataSourcePlugin

LONG, SHORT = "11111111-1111-4111-8111-111111111111", "22222222-2222-4222-8222-222222222222"
DRAWN = "33333333-3333-4333-8333-333333333333"
SIGNS = ["D ☰ ☰ P $ P Λ C E", "W0RLD VISI0N", "Aquarius", "Dreamcast"]


class FakeMergePlugin(MetadataSourcePlugin):
    def _album(self, album_id):
        if album_id == DRAWN:
            tracks = [TrackInfo(title=t, index=i, medium=1, medium_index=i, medium_total=4, length=float(i), track_id="d%d" % i, artist="X")
                      for i, t in enumerate(SIGNS, 1)]
            return AlbumInfo(tracks, album="Zero", album_id=DRAWN, artist="X", artist_id="fake-artist", mediums=1, data_source="FakeMerge")
        n = 5 if album_id == LONG else 3
        tracks = [TrackInfo(title="Song %d" % i, index=i, medium=1, medium_index=i, medium_total=n, length=1.0,
                            track_id="t%d" % i, artist="X") for i in range(1, n + 1)]
        return AlbumInfo(tracks, album="Love", album_id=album_id, artist="X", artist_id="fake-artist", mediums=1,
                         albumdisambig="long" if album_id == LONG else "", data_source="FakeMerge")

    def candidates(self, items, artist, album, va_likely):
        return [self._album(DRAWN if album == "Zero" else SHORT)]

    def item_candidates(self, item, artist, title):
        return []

    def album_for_id(self, album_id):
        return self._album(album_id) if album_id in (LONG, SHORT, DRAWN) else None

    def track_for_id(self, track_id):
        return None
PY
cat > $T/config.yaml <<CFG
directory: $T/lib
library: $T/lib.db
pluginpath: [$T/plugins]
plugins: [fakemerge]
import:
  write: yes
  copy: yes
  quiet: yes
CFG
song() {  # song FOLDER NUMBER [TITLE [ALBUM SECONDS]]
  mkdir -p "$T/review/$1"
  ffmpeg -loglevel error -f lavfi -i anullsrc=r=44100:cl=stereo -t "${5:-1}" "$T/review/$1/0$2.flac"
  /venv/bin/python - "$T/review/$1/0$2.flac" "$2" "${3:-Song $2}" "${4:-Love}" <<'PY'
import sys, mutagen
f = mutagen.File(sys.argv[1])
f.update(album=sys.argv[4], albumartist="X", artist="X", title=sys.argv[3], tracknumber=sys.argv[2], date="2013")
f.save()
PY
}
for n in 1 2 3 5; do song Have $n; done      # the album you have: 4 of 5, song 4 missing
song Part 4; song Part 2                      # a part of it: the missing song, and one you have
song Same 1                                   # only a song you have
song Odd 4 "Something Else" Love 9; song Odd 5 "Another One" Love 9
song Zero 1 "D ☰ ☰ P \$ P Λ C E" Zero 1; song Zero 2 "W0RLD VISI0N" Zero 2      # an album with its titles drawn, 2 of 4
song Deep 1 "DEEP SPACE" Zero 1; song Vision 2 "World Vision" Zero 2
song Water 3 "The Water Bearer" Zero 3; song Globe 2 "The Globe" Zero 2; song Far 4 "Something Else" Zero 20
BEETSDIR=$T /venv/bin/beet -c $T/config.yaml ls >/dev/null 2>&1
PATH=/usr/local/bin:/usr/bin:/bin BEETSDIR=$T DOCTOR_DATA=$T/data DOCTOR_REVIEW=$T/review \
DOCTOR_INBOX_TRASH=$T/inbox-trash DOCTOR_INTAKE=$T/intake DOCTOR_QUARANTINE=$T/quarantine DOCTOR_SLSKD_DONE=$T/complete \
DOCTOR_PY=/venv/bin/python ND_USER= /venv/bin/python - "$T" <<'PY'
import json, os, sys
T = sys.argv[1]
LONG, SHORT = "11111111-1111-4111-8111-111111111111", "22222222-2222-4222-8222-222222222222"
from doctor_here import check, done, ld
inbox = ld.inbox

def entry(key):
    path = os.path.join(T, "review", key)
    if not os.path.isdir(path):
        return None
    return {"key": key, "name": key, "path": path, "sig": "s", "size": 1, "changed": 1, "files": sorted(f for f in os.listdir(path) if f.endswith(".flac"))}
inbox.entry = entry
def saved(key):
    """A lookup as the helper saves it: one album, the 3-song edition as its match, and no word on copies."""
    inbox.write_json(inbox.lookup_file(key), {"sig": "s", "result": {"albums": [
        {"n": 0, "tags": {"artist": "X", "album": "Love"}, "candidates": [{"pct": 68, "missing": 1, "info": {"id": SHORT, "artist": "X", "album": "Love"}}]}]}})
def songs(aid):
    a = ld.LIB.get_album(aid)
    return sorted((i.track, i.title, i.mb_albumid) for i in a.items()) if a else None
def trash():
    return sorted(f for b in inbox.api_bin()["batches"] if b["origin"] == "library"
                  for _, _, fs in os.walk(inbox.batch_path(b["id"])) for f in fs if f.endswith(".flac"))

for k in ("Have", "Part", "Same", "Odd"):
    saved(k)
DRAWN = "33333333-3333-4333-8333-333333333333"
def drawn(key, title, length):
    inbox.write_json(inbox.lookup_file(key), {"sig": "s", "result": {"albums": [{"n": 0, "tags": {"artist": "X", "album": "Zero"}, "files": [
        {"file": f, "path": os.path.join(T, "review", key, f), "title": title, "artist": "X", "length": length} for f in entry(key)["files"]],
        "candidates": [{"pct": 55, "missing": 3, "info": {"id": DRAWN, "artist": "X", "album": "Zero"}}]}]}})
def press(key, **more):
    """Import as the page sends it, and the job done as the worker does it."""
    said = inbox.action({"op": "inbox_import", "key": key, "dup": "merge", "_multi": dict({"choice": ["0=" + DRAWN]}, **more)})
    job = inbox._st["jobs"].pop()
    return said, inbox.run_import(job)
rec = inbox.lookup_of(entry("Part"))
check("nothing in the library yet: no copies", rec["result"]["albums"][0]["asisDups"] == [] and rec["result"]["albums"][0]["candidates"][0]["dups"] == [])
msg = inbox.run_import({"key": "Have", "choices": ["0=" + LONG], "dup": "skip"})
have = next(iter(ld.LIB.albums()), None)
check("the album you have goes in as the 5-song release, 4 songs", have is not None and have.mb_albumid == LONG
      and [s[0] for s in songs(have.id)] == [1, 2, 3, 5], msg)

a = inbox.lookup_of(entry("Part"))["result"]["albums"][0]
check("the same saved lookup now names the copy you have (by artist and title, another release)",
      [d["id"] for d in a["candidates"][0]["dups"]] == [have.id] and [d["id"] for d in a["asisDups"]] == [have.id]
      and a["candidates"][0]["dups"][0]["tracks"] == 4, a)
check("  and the Inbox lists the folder as already in the library",
      inbox.state_of(entry("Part"), {"sig": "s"}, inbox.best_of(inbox.lookup_of(entry("Part")))) == "dupe")

msg = inbox.run_import({"key": "Part", "choices": ["0=" + SHORT], "dup": "skip"})
check("without a choice beets skips it, and says why", "you already have this album" in msg and len(list(ld.LIB.albums())) == 1, msg)

msg = inbox.run_import({"key": "Part", "choices": ["0=" + SHORT], "dup": "merge"})
check("merge: the missing song goes into the album you have", msg.startswith("Added 1 song to X – Love: it now has 5 of 5 songs.")
      and [s[0] for s in songs(have.id)] == [1, 2, 3, 4, 5] and len(list(ld.LIB.albums())) == 1, (msg, songs(have.id)))
check("  tagged as the release you have, not the one picked for the folder", {s[2] for s in songs(have.id)} == {LONG})
d = os.path.dirname(os.fsdecode(next(iter(have.items())).path))
check("  its file is in the album's folder", sorted(f for f in os.listdir(d) if f.endswith(".flac")) ==
      ["01 Song 1.flac", "02 Song 2.flac", "03 Song 3.flac", "04 Song 4.flac", "05 Song 5.flac"], os.listdir(d))
check("  the song the album already had is in the trash, and said so", trash() == ["02 Song 2.flac"]
      and "The one it already had went to the trash" in msg, (trash(), msg))
check("  the folder has left the Inbox", entry("Part") is None)
h = inbox.api_history()["imports"][0]
check("  the history names the album it went into, as merged, with no Undo", h["dup"] == "merge" and not h["undoable"]
      and h["albums"][0]["albumId"] == have.id and h["merged"][0]["moved"] == 1 and h["merged"][0]["trashed"] == 1, h)

msg = inbox.run_import({"key": "Same", "choices": ["0=asis"], "dup": "merge"})
check("merge with nothing new: nothing is added", msg.startswith("X – Love already has every song in this folder, so nothing was added.")
      and len(songs(have.id)) == 5 and len(list(ld.LIB.albums())) == 1, msg)
check("  and the file is in the trash", trash() == ["01 Song 1.flac", "02 Song 2.flac"], trash())

# Songs that aren't on the release you have: beets would rename them to fit it. The merge refuses instead.
msg = inbox.run_import({"key": "Odd", "choices": ["0=" + SHORT], "dup": "merge"})
left = entry("Odd")
check("songs that aren't on the album's release under that name: the merge refuses", msg.startswith("Couldn't import Odd")
      and "isn’t on the release you have under that name" in msg, msg)
check("  the album is untouched, the files are still in the Inbox with their own titles, nothing new in the trash",
      len(songs(have.id)) == 5 and len(list(ld.LIB.albums())) == 1 and left is not None and len(left["files"]) == 2
      and trash() == ["01 Song 1.flac", "02 Song 2.flac"], (songs(have.id), left, trash()))

# Titles written in signs (Dec 30: Blank Banshee's "D ☰ ☰ P $ P Λ C E", downloaded as "DEEP SPACE").
drawn("Zero", "x", 1.0)
inbox.run_import({"key": "Zero", "choices": ["0=" + DRAWN], "dup": "skip"})
zero = next(a for a in ld.LIB.albums() if a.album == "Zero")
for key, title, length in (("Deep", "DEEP SPACE", 1.0), ("Vision", "World Vision", 2.0), ("Water", "The Water Bearer", 3.0), ("Globe", "The Globe", 2.0), ("Far", "Something Else", 20.0)):
    drawn(key, title, length)
inbox._st["songs"] = (0, None)
at = inbox.api_item("Deep")["lookup"]["albums"][0]
check("a song that is there under a title in signs is known: the copy says which it is", [d["there"] for d in at["asisDups"] + at["candidates"][0]["dups"]] ==
      [[{"title": "D ☰ ☰ P $ P Λ C E", "disc": 1, "track": 1, "length": 1.0, "rel": "01.flac"}]] * 2, at)
at = inbox.api_item("Water")
check("  a song that isn't says nothing, and nothing is asked before it was tried", at["lookup"]["albums"][0]["candidates"][0]["dups"][0]["there"] == [] and at["ask"] == [], at)
said, msg = press("Deep")
check("  adding it anyway finds that it is there", msg.startswith("X – Zero already has every song in this folder"), msg)
said, msg = press("Water")
ask = inbox.api_item("Water")["ask"]
check("a song as long as its track, under another name: nothing goes in, and it is asked about", msg.startswith("Couldn't import Water") and len(ask) == 1
      and (ask[0]["rel"], ask[0]["title"], ask[0]["length"], ask[0]["is"]["title"], ask[0]["is"]["medium_index"], ask[0]["here"]) ==
      ("03.flac", "The Water Bearer", 3.0, "Aquarius", 3, False), (msg, ask))
said, msg = press("Water", same=["../../lib.db"])
check("  a yes to something that wasn't asked counts for nothing", msg.startswith("Couldn't import Water"), msg)
said, msg = press("Water", same=["03.flac"])
check("  a yes brings it in, as that song", msg.startswith("Added 1 song to X – Zero: it now has 3 of 4 songs.") and [s[:2] for s in songs(zero.id)] ==
      [(1, "D ☰ ☰ P $ P Λ C E"), (2, "W0RLD VISI0N"), (3, "Aquarius")], (msg, songs(zero.id)))
said, msg = press("Globe")
check("  a song the album has under another name says so", [(q["is"]["title"], q["here"]) for q in inbox.api_item("Globe")["ask"]] == [("W0RLD VISI0N", True)], msg)
said, msg = press("Globe", same=["02.flac"])
check("    and after a yes the file goes to the trash", msg.startswith("X – Zero already has every song in this folder") and entry("Globe") is None and len(songs(zero.id)) == 3, msg)
said, msg = press("Far")
check("one that is much longer than its track isn't asked about", msg.startswith("Couldn't import Far") and inbox.api_item("Far")["ask"] == [], (msg, inbox.api_item("Far")["ask"]))

# Two copies already: merge asks you to settle them first.
import shutil
shutil.copytree(d, os.path.join(T, "review", "Twin"))
saved("Twin")
msg = inbox.run_import({"key": "Twin", "choices": ["0=" + LONG], "dup": "keep"})
n = len(list(ld.LIB.albums()))
song_dir = os.path.join(T, "review", "Late")
os.makedirs(song_dir)
shutil.copy(os.path.join(d, "04 Song 4.flac"), os.path.join(song_dir, "04.flac"))
saved("Late")
msg = inbox.run_import({"key": "Late", "choices": ["0=" + SHORT], "dup": "merge"})
check("two copies already: merge stops and nothing moves", "more than one copy" in msg and entry("Late") is not None
      and len(list(ld.LIB.albums())) == n, (msg, n))
done()
PY

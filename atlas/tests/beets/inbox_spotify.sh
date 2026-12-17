#!/bin/sh
# Spotify album links in the Inbox (spotlink1), with real beets and Doctor's own code, run by tools/nas-check.sh inside
# a throwaway copy of Doctor's container (no network). A stand-in metadata source answers the way beets' Spotify plugin
# would: from the tags it offers a MusicBrainz release, and by ID it knows one Spotify album (IDs are case-sensitive).
#  - the helper looks a folder up by a Spotify album link (with a country part and ?si=), a spotify:album: URI or the
#    bare ID, keeps the ID as it is, and refuses a song link
#  - the Inbox's search takes a Spotify album link, and says so when a Spotify link isn't an album's
#  - an import with a Spotify match: the album comes in with Spotify's ID and says it came from Spotify
#  - a Spotify ID nobody knows: nothing comes in, and the message names it
#  - a merge into an album that came from Spotify
# Prints one line per check, exits 1 if any failed.
set -e
T=$(mktemp -d)
mkdir -p $T/plugins $T/review $T/data
cat > $T/plugins/fakespot.py <<'PY'
from beets.autotag.hooks import AlbumInfo, TrackInfo
from beets.metadata_plugins import MetadataSourcePlugin

MB, SP = "33333333-3333-4333-8333-333333333333", "4aawyAB9vmqN3uQ7FjRGTy"


class FakeSpotPlugin(MetadataSourcePlugin):
    def _album(self, album_id):
        tracks = [TrackInfo(title="Song %d" % i, index=i, medium=1, medium_index=i, medium_total=3, length=1.0,
                            track_id="t%d" % i, artist="X") for i in (1, 2, 3)]
        return AlbumInfo(tracks, album="Wave", album_id=album_id, artist="X", artist_id="fake-artist", mediums=1,
                         data_source="Spotify" if album_id == SP else "MusicBrainz")

    def candidates(self, items, artist, album, va_likely):
        return [self._album(MB)]

    def item_candidates(self, item, artist, title):
        return []

    def album_for_id(self, album_id):
        return self._album(album_id) if album_id in (MB, SP) else None

    def track_for_id(self, track_id):
        return None
PY
cat > $T/config.yaml <<CFG
directory: $T/lib
library: $T/lib.db
pluginpath: [$T/plugins]
plugins: [fakespot]
import:
  write: yes
  copy: yes
  quiet: yes
CFG
song() {  # song FOLDER NUMBER
  mkdir -p "$T/review/$1"
  ffmpeg -loglevel error -f lavfi -i anullsrc=r=44100:cl=stereo -t 1 "$T/review/$1/0$2.flac"
  /venv/bin/python - "$T/review/$1/0$2.flac" "$2" <<'PY'
import sys, mutagen
f = mutagen.File(sys.argv[1])
f.update(album="Wave", albumartist="X", artist="X", title="Song " + sys.argv[2], tracknumber=sys.argv[2], date="2012")
f.save()
PY
}
song One 1; song One 2          # two songs of the album
song Two 3                      # the third, for a merge into it later
song Bad 1                      # for an ID nobody knows
BEETSDIR=$T /venv/bin/beet -c $T/config.yaml ls >/dev/null 2>&1
PATH=/usr/local/bin:/usr/bin:/bin BEETSDIR=$T DOCTOR_DATA=$T/data DOCTOR_REVIEW=$T/review \
DOCTOR_INBOX_TRASH=$T/inbox-trash DOCTOR_INTAKE=$T/intake DOCTOR_QUARANTINE=$T/quarantine DOCTOR_SLSKD_DONE=$T/complete \
DOCTOR_PY=/venv/bin/python ND_USER= /venv/bin/python - "$T" <<'PY'
import importlib.util, os, sys
T = sys.argv[1]
MB, SP = "33333333-3333-4333-8333-333333333333", "4aawyAB9vmqN3uQ7FjRGTy"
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

def entry(key):
    path = os.path.join(T, "review", key)
    if not os.path.isdir(path):
        return None
    return {"key": key, "name": key, "path": path, "sig": "s", "files": sorted(f for f in os.listdir(path) if f.endswith(".flac"))}
inbox.entry = entry
def saved(key):
    """A lookup as the helper saves it: one album, beets' MusicBrainz match from the tags."""
    inbox.write_json(inbox.lookup_file(key), {"sig": "s", "result": {"albums": [
        {"n": 0, "tags": {"artist": "X", "album": "Wave"}, "candidates": [{"pct": 90, "missing": 1, "info": {"id": MB, "artist": "X", "album": "Wave", "source": "MusicBrainz"}}]}]}})
def songs(aid):
    a = ld.LIB.get_album(aid)
    return sorted((i.track, i.title, i.mb_albumid) for i in a.items()) if a else None
def lookup(form):
    return inbox.helper(["lookup", entry("One")["path"], "--id", form], 300)

LINK = "https://open.spotify.com/intl-de/album/%s?si=0a1b2c3d" % SP
out = lookup(LINK)
c = (out.get("albums") or [{}])[0].get("candidates") or []
check("a Spotify album link (with a country part and ?si=) finds that album, its ID as it is",
      out.get("ok") and len(c) == 1 and c[0]["info"]["id"] == SP and c[0]["info"]["source"] == "Spotify"
      and out["searched"]["id"] == SP, out)
for name, form in (("a spotify:album: URI", "spotify:album:" + SP), ("the bare ID", SP),
                   ("a plain open.spotify.com/album/ link", "https://open.spotify.com/album/" + SP)):
    out = lookup(form)
    c = (out.get("albums") or [{}])[0].get("candidates") or []
    check("  and so does " + name, out.get("ok") and [x["info"]["id"] for x in c] == [SP], out)
out = lookup("https://open.spotify.com/track/" + SP)
check("a Spotify song link is refused, and the message says what it takes",
      not out.get("ok") and "Spotify album" in (out.get("error") or ""), out)
out = lookup("https://musicbrainz.org/release/" + MB.upper())
c = (out.get("albums") or [{}])[0].get("candidates") or []
check("a MusicBrainz link still works (its ID lowercased)", out.get("ok") and [x["info"]["id"] for x in c] == [MB], out)

msg = inbox.action({"op": "inbox_lookup", "key": "One", "id": LINK})
check("the Inbox's search takes a Spotify album link", msg.startswith("Looking it up with that release"), msg)
for what, form in (("a song link", "https://open.spotify.com/track/" + SP), ("a short spotify.link", "https://spotify.link/AbCdEfGh"),
                   ("a playlist URI", "spotify:playlist:" + SP)):
    msg = inbox.action({"op": "inbox_lookup", "key": "One", "id": form})
    check("  %s: it asks for the album's own link" % what, "isn't to an album" in msg, msg)
msg = inbox.action({"op": "inbox_lookup", "key": "One", "id": "https://example.com/album/1"})
check("  anything else: it names both kinds of link", "MusicBrainz release link or a Spotify album link" in msg, msg)
check("the import takes a Spotify ID as the match (and nothing longer or shorter)",
      bool(inbox.CHOICE.match("0=" + SP)) and not inbox.CHOICE.match("0=" + SP + "x") and not inbox.CHOICE.match("0=" + SP[:-1]))

for k in ("One", "Two", "Bad"):
    saved(k)
msg = inbox.run_import({"key": "One", "choices": ["0=" + SP], "dup": "keep"})
al = next(iter(ld.LIB.albums()), None)
check("an import with a Spotify match: the album comes in with Spotify's ID, marked as from Spotify",
      al is not None and al.mb_albumid == SP and al.get("data_source") == "Spotify", (msg, al and dict(al)))
check("  its songs are on that album's tracklist", al is not None and songs(al.id) == [(1, "Song 1", SP), (2, "Song 2", SP)],
      al and songs(al.id))
check("  and the history keeps the ID as it is", inbox.api_history()["imports"][0]["albums"][0]["mbid"] == SP,
      inbox.api_history()["imports"][0])

msg = inbox.run_import({"key": "Bad", "choices": ["0=ZZZZZZZZZZZZZZZZZZZZZZ"], "dup": "keep"})
check("a Spotify ID nobody knows: nothing comes in, and the message names it",
      "Spotify didn't return album ZZZZZZZZZZZZZZZZZZZZZZ" in msg and entry("Bad") is not None and len(list(ld.LIB.albums())) == 1, msg)

msg = inbox.run_import({"key": "Two", "choices": ["0=" + MB], "dup": "merge"})
check("merge into the album that came from Spotify: the missing song goes in, as that album's",
      msg.startswith("Added 1 song to X – Wave") and al is not None and [s[0] for s in songs(al.id)] == [1, 2, 3]
      and {s[2] for s in songs(al.id)} == {SP} and len(list(ld.LIB.albums())) == 1, (msg, al and songs(al.id)))
sys.exit(1 if bad else 0)
PY

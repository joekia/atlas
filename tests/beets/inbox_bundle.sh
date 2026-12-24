#!/bin/sh
# Songs of one album that were downloaded one by one, with real files, real tags, real beets and Doctor's own code, run
# by tools/nas-check.sh inside a throwaway copy of Doctor's container (no network). /doctor holds doctor/ from the repo.
#  - three folders with a song each (FLAC, MP3, M4A, tagged by different people) become one, and beets sees one album
#  - it comes in as one import, and Undo brings it back as one folder
#  - Take apart, through the JSON API, puts every song back
#  - merged into the album you have, a song that isn't on that release stays in the Inbox and the others go in
# Prints one line per check, exits 1 if any failed.
set -e
T=$(mktemp -d)
mkdir -p $T/plugins $T/review $T/data
cat > $T/plugins/fakebundle.py <<'PY'
from beets.autotag.hooks import AlbumInfo, TrackInfo
from beets.metadata_plugins import MetadataSourcePlugin

ID = "11111111-1111-4111-8111-111111111111"


class FakeBundlePlugin(MetadataSourcePlugin):
    def _album(self):
        tracks = [TrackInfo(title="Song %d" % i, index=i, medium=1 + (i > 4), medium_index=i - 4 * (i > 4), medium_total=4, length=1.0,
                            track_id="t%d" % i, artist="Aphex Twin") for i in range(1, 9)]
        return AlbumInfo(tracks, album="Drukqs", album_id=ID, artist="Aphex Twin", artist_id="fake-artist", mediums=2, data_source="FakeBundle")

    def candidates(self, items, artist, album, va_likely):
        return [self._album()]

    def item_candidates(self, item, artist, title):
        return []

    def album_for_id(self, album_id):
        return self._album() if album_id == ID else None

    def track_for_id(self, track_id):
        return None
PY
cat > $T/config.yaml <<CFG
directory: $T/lib
library: $T/lib.db
pluginpath: [$T/plugins]
plugins: [fakebundle]
import:
  write: yes
  copy: yes
  quiet: yes
CFG
song() {  # song PATH NUMBER TITLE ALBUM [TOTAL]
  mkdir -p "$T/review/$(dirname "$1")"
  ffmpeg -loglevel error -f lavfi -i anullsrc=r=44100:cl=stereo -t 1 "$T/review/$1"
  /venv/bin/python - "$T/review/$1" "$2" "$3" "$4" "$5" <<'PY'
import sys, mutagen
path, n, title, album, total = sys.argv[1:6]
f = mutagen.File(path, easy=True)
if f.tags is None:
    f.add_tags()
flac = path.endswith(".flac")
f.update(dict({"album": album, "albumartist": "Aphex Twin", "artist": "Aphex Twin", "title": title, "date": "2001",
               "tracknumber": n if flac or not total else "%s/%s" % (n, total)}, **({"tracktotal": total} if flac and total else {})))
f.save()
PY
}
song "Drukqs (2001)/Disc 3/05 - Song 5.flac" 5 "Song 5" "Drukqs" 4
song "[2001-10-22] drukqs/02 Song 2.mp3" 2 "Song 2" "drukqs" 4
song "drukQs - Aphex/07.m4a" 7 "Song 7" "Drukqs (Disc 2)" ""
song "Whole EP/1.flac" 1 "Song 1" "An EP" 1
BEETSDIR=$T /venv/bin/beet -c $T/config.yaml ls >/dev/null 2>&1
PATH=/usr/local/bin:/usr/bin:/bin BEETSDIR=$T DOCTOR_DATA=$T/data DOCTOR_REVIEW=$T/review DOCTOR_INBOX_SETTLE=0 \
DOCTOR_INBOX_TRASH=$T/inbox-trash DOCTOR_INTAKE=$T/intake DOCTOR_QUARANTINE=$T/quarantine DOCTOR_SLSKD_DONE=$T/complete \
DOCTOR_PY=/venv/bin/python ND_USER= /venv/bin/python - "$T" <<'PY'
import importlib.util, json, os, shutil, sys, threading, urllib.request, http.server
T = sys.argv[1]
ID = "11111111-1111-4111-8111-111111111111"
sys.path.insert(0, "/doctor")
spec = importlib.util.spec_from_file_location("library_doctor", "/doctor/library_doctor.py")
ld = importlib.util.module_from_spec(spec)
sys.modules["__main__"] = ld          # the inbox and intake reach Doctor through __main__
spec.loader.exec_module(ld)
inbox, R = ld.inbox, os.path.join(T, "review")
bad = 0
def check(name, ok, detail=""):
    global bad
    bad += not ok
    print("  %s %s%s" % ("ok  " if ok else "FAIL", name, "" if ok else "  " + str(detail)))
def files():
    return sorted(os.path.relpath(os.path.join(r, f), R) for r, _, fs in os.walk(R) for f in fs)
def look():
    inbox._st["list"] = (0, None)
    return inbox.bundle_pass()
def songs():
    return sorted((a.album, a.mb_albumid, sorted(i.title for i in a.items())) for a in ld.LIB.albums())
srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), ld.Handler)
threading.Thread(target=srv.serve_forever, daemon=True).start()
def get(path):
    with urllib.request.urlopen("http://127.0.0.1:%d%s" % (srv.server_address[1], path), timeout=60) as r:
        return json.loads(r.read())
def post(body):
    req = urllib.request.Request("http://127.0.0.1:%d/api/action" % srv.server_address[1], method="POST",
                                 data=json.dumps(dict(body, token=ld.TOKEN)).encode(), headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=60) as r:
        return json.loads(r.read())

before, NAME = files(), "Aphex Twin - Drukqs"
t = {os.path.basename(f): inbox.song_tags(os.path.join(R, f)) for f in before}
check("tags are read from FLAC, MP3 and M4A", [(t[f]["artist"], t[f]["title"], t[f]["total"], t[f]["years"]) for f in ("05 - Song 5.flac", "02 Song 2.mp3", "07.m4a")]
      == [("Aphex Twin", "Song 5", 4, ["2001"]), ("Aphex Twin", "Song 2", 4, ["2001"]), ("Aphex Twin", "Song 7", 0, ["2001"])], t)
check("three downloads become one folder", look() == 1 and files() == [NAME + "/" + f for f in ("02 Song 2.mp3", "05 - Song 5.flac", "07.m4a")] + ["Whole EP/1.flac"], files())
key = inbox.key_of(NAME)
rec = inbox.do_lookup(inbox.entry(key))
al = (rec.get("result") or {}).get("albums") or []
check("beets sees one album with three songs in it, each on its own track", len(al) == 1 and len(al[0]["files"]) == 3 and
      sorted(r["track"]["title"] for r in al[0]["candidates"][0]["rows"] if r["file"]) == ["Song 2", "Song 5", "Song 7"], rec)
it = next(i for i in get("/api/inbox")["items"] if i["name"] == NAME)
check("the Inbox's list says it was put together", (it["bundle"]["downloads"], it["bundle"]["songs"]) == (3, 3), it)
d = get("/api/inbox/item/" + inbox.key_of("drukQs - Aphex"))
check("  and so does its page, also under the address of a folder that went into it", d["key"] == key and d["bundle"]["downloads"] == 3, d)

ans = post({"op": "inbox_split", "key": key})
job = inbox._st["jobs"].pop()
check("Take apart is asked for through the API", job["op"] == "split" and "apart" in json.dumps(ans), (ans, job))
msg = inbox.RUN["split"](job)
check("  every song is back where it came in", files() == before, (msg, files()))
check("  and stays there", look() == 0 and files() == before)
book = inbox.book_load(); book["apart"] = {}; inbox.book_save(book)

look()
inbox.do_lookup(inbox.entry(key))
msg = inbox.run_import({"key": key, "choices": ["0=" + ID], "dup": "skip"})
check("it comes in as one album", msg.startswith("Imported Aphex Twin – Drukqs.") and songs() == [("Drukqs", ID, ["Song 2", "Song 5", "Song 7"])], (msg, songs()))
check("  and has left the Inbox", files() == ["Whole EP/1.flac"], files())
h = inbox.api_history()["imports"][0]
check("  one line in the history", h["name"] == NAME and h["albums"][0]["tracks"] == 3 and h["undoable"], h)
msg = inbox.run_undo({"hid": h["id"]})
check("  Undo brings it back as one folder", len([f for f in files() if f.startswith(NAME + "/") and f.endswith((".flac", ".mp3", ".m4a"))]) == 3 and not songs(), (msg, files(), songs()))
look()
inbox._st["list"] = (0, None)
inbox.do_lookup(inbox.entry(key))
msg = inbox.run_import({"key": key, "choices": ["0=" + ID], "dup": "skip"})
check("  and it can come in again", songs() == [("Drukqs", ID, ["Song 2", "Song 5", "Song 7"])], (msg, songs()))

# More songs of it, one of them not on that release.
src = os.path.join(R, "Whole EP", "1.flac")
import mutagen
def more(folder, n, title):
    os.makedirs(os.path.join(R, folder))
    p = shutil.copy(src, os.path.join(R, folder, "%d.flac" % n))
    f = mutagen.File(p); f.update(album="Drukqs", title=title, tracknumber=str(n)); f.pop("tracktotal", None); f.save()
more("one", 1, "Song 1"); more("two", 3, "Song 3"); more("three", 6, "Song 6 half speed alternative version")
check("the next three songs are a folder of their own", look() == 1 and len([f for f in files() if f.startswith(NAME)]) == 3, files())
inbox.do_lookup(inbox.entry(key))
msg = inbox.run_import({"key": key, "choices": ["0=" + ID], "dup": "merge"})
check("merged into the album you have: the two that are on it go in", songs() == [("Drukqs", ID, ["Song 1", "Song 2", "Song 3", "Song 5", "Song 7"])], (msg, songs()))
check("  the third stays in the Inbox, and it says so", "1 stayed in the Inbox" in msg and "half speed" in msg
      and [f for f in files() if f.startswith(NAME) and f.endswith(".flac")] != [], (msg, files()))
sys.exit(1 if bad else 0)
PY

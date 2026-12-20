#!/bin/sh
# A file beets puts on a track that isn't its own, with real beets and Doctor's own code, run by tools/nas-check.sh
# inside a throwaway copy of Doctor's container (no network). Dec 18: an Inbox folder had a second copy of track 1 (an
# MP3 beside the FLAC) and no file for a later track; beets put the MP3 on that track, so the album looked complete,
# the match was over 90% and the folder read as ready, and "Import all ready" would have brought the copy in under the
# other song's title. Now Doctor marks that row with the track the file's title names, and the folder needs a look.
# Prints one line per check, exits 1 if any failed.
set -e
T=$(mktemp -d)
mkdir -p $T/plugins $T/review $T/data
cat > $T/plugins/oddsource.py <<'PY'
from beets.autotag.hooks import AlbumInfo, TrackInfo
from beets.metadata_plugins import MetadataSourcePlugin

TITLES = ["Opening", "Second Song", "Third", "Fourth", "Fifth", "Closer"]
LENGTHS = [21, 25, 23, 27, 22, 30]


class OddSourcePlugin(MetadataSourcePlugin):
    def _album(self):
        tracks = [TrackInfo(title=t, index=n, medium=1, medium_index=n, medium_total=6, length=float(LENGTHS[n - 1]),
                            track_id="odd-t%d" % n, artist="Odd Band") for n, t in enumerate(TITLES, 1)]
        return AlbumInfo(tracks, album="Odd Album", album_id="0e5ef7aa-0000-4000-8000-0000000000dd", artist="Odd Band",
                         artist_id="odd-artist", year=2024, mediums=1, data_source="MusicBrainz")

    def candidates(self, items, artist, album, va_likely):
        return [self._album()]

    def item_candidates(self, item, artist, title):
        return []

    def album_for_id(self, album_id):
        return self._album()

    def track_for_id(self, track_id):
        return None
PY
cat > $T/config.yaml <<CFG
directory: $T/lib
library: $T/lib.db
pluginpath: [$T/plugins]
plugins: [oddsource]
import:
  write: yes
  copy: yes
  quiet: yes
CFG
song() {  # song FOLDER FILE NUMBER TITLE SECONDS FORMAT
  mkdir -p "$T/review/$1"
  ffmpeg -loglevel error -f lavfi -i anullsrc=r=44100:cl=stereo -t "$5" -f "$6" "$T/review/$1/$2"
  /venv/bin/python - "$T/review/$1/$2" "$3" "$4" <<'PY'
import sys, mutagen
f = mutagen.File(sys.argv[1], easy=True)
if f.tags is None:
    f.add_tags()
f.update(album="Odd Album", albumartist="Odd Band", artist="Odd Band", title=sys.argv[3], tracknumber=sys.argv[2], date="2024")
f.save()
PY
}
n=1
for t in Opening "Second Song" Third Fourth Fifth; do
  len=$(echo "21 25 23 27 22" | cut -d' ' -f$n)
  song Copy "0$n - $t.flac" $n "$t" $len flac
  song Whole "0$n - $t.flac" $n "$t" $len flac
  n=$((n + 1))
done
song Copy "01 - Opening.mp3" 1 Opening 21 mp3     # the second copy, and no file for 6 "Closer"
song Whole "06 - Closer.flac" 6 Closer 30 flac     # every song once: this one is ready
BEETSDIR=$T /venv/bin/beet -c $T/config.yaml ls >/dev/null 2>&1
PATH=/usr/local/bin:/usr/bin:/bin BEETSDIR=$T DOCTOR_DATA=$T/data DOCTOR_REVIEW=$T/review \
DOCTOR_INBOX_TRASH=$T/inbox-trash DOCTOR_INTAKE=$T/intake DOCTOR_QUARANTINE=$T/quarantine DOCTOR_SLSKD_DONE=$T/complete \
DOCTOR_PY=/venv/bin/python ND_USER= /venv/bin/python - "$T" <<'PY'
import copy, importlib.util, os, sys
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

def look(name):
    e = inbox.entry(inbox.key_of(name))
    rec = inbox.do_lookup(e)
    e = inbox.entry(e["key"])
    rec = inbox.lookup_of(e)
    best = inbox.best_of(rec) if rec and not rec.get("error") else None
    return e, rec, best

e, rec, best = look("Copy")
c = rec["result"]["albums"][0]["candidates"][0]
on = {r["track"]["title"]: (r["file"] or {}).get("file") for r in c["rows"]}
check("beets, as on Dec 18: the MP3 copy of 1 'Opening' on 6 'Closer', no track missing, over 90%",
      on.get("Closer") == "01 - Opening.mp3" and c["missing"] == 0 and c["pct"] >= inbox.READY_PCT, (on, c["missing"], c["pct"]))
check("Doctor counts one file on the wrong track", best[0]["misplaced"] == 1, best)
check("  so the folder needs a look, not ready", inbox.state_of(e, rec, best) == "look", inbox.state_of(e, rec, best))
it = inbox.api_item(e["key"])
rows = it["lookup"]["albums"][0]["candidates"][0]["rows"]
odd = [(r["track"]["title"], r["looksLike"]) for r in rows if r.get("looksLike")]
check("  the page's row for 6 'Closer' says it's a second copy of 1 'Opening'",
      odd == [("Closer", {"title": "Opening", "index": 1, "medium": 1, "medium_index": 1, "copy": True})], odd)
check("  and the candidate says how many", it["lookup"]["albums"][0]["candidates"][0]["misplaced"] == 1)
lst = {x["name"]: x for x in inbox.api_inbox()["items"]}
check("  the Inbox list agrees", lst["Copy"]["state"] == "look" and lst["Copy"]["best"][0]["misplaced"] == 1, lst["Copy"])

w, wrec, wbest = look("Whole")
check("a folder with every song once is still ready", inbox.state_of(w, wrec, wbest) == "ready" and wbest[0]["misplaced"] == 0
      and not any(r.get("looksLike") for r in inbox.api_item(w["key"])["lookup"]["albums"][0]["candidates"][0]["rows"]),
      (inbox.state_of(w, wrec, wbest), wbest))

queued = []
inbox.queue = lambda job: queued.append(job) or job
msg = inbox.action({"op": "inbox_import_best", "_multi": {"keys": [e["key"], w["key"]]}})
check("Import all ready takes the whole folder and leaves the one with the copy",
      [j["key"] for j in queued] == [w["key"]] and msg == "Importing 1… Left 1 for you to look at.", (msg, queued))
queued.clear()
msg = inbox.action({"op": "inbox_import_best", "_multi": {"keys": [e["key"]]}})
check("  on its own, nothing goes, and the message says why", not queued and "no file on another song’s track" in msg, msg)

msg, bid = inbox.trash_file_action({"key": e["key"], "rel": "01 - Opening.mp3"})
check("trash the copy", bid and not os.path.exists(os.path.join(e["path"], "01 - Opening.mp3")), msg)
e, rec, best = look("Copy")
c = rec["result"]["albums"][0]["candidates"][0]
check("  beets looks again: 6 'Closer' is missing, nothing on the wrong track",
      c["missing"] == 1 and best[0]["misplaced"] == 0 and [r["track"]["title"] for r in c["rows"] if not r["file"]] == ["Closer"],
      (c["missing"], best))

# The rule on its own, rows as the helper writes them.
T6 = ["Opening", "Interlude", "Third", "Interlude", "Fifth", "Closer"]
def cand(files):
    return {"rows": [{"track": {"title": t, "index": i + 1, "medium": 1, "medium_index": i + 1}, "file": f}
                     for i, (t, f) in enumerate(zip(T6, files))]}
F = lambda title, name="x.flac", **k: dict({"file": name, "title": title}, **k)
base = [F("Opening"), F("Interlude"), F("Third"), F("Interlude"), F("Fifth"), F("Closer")]
def odd_of(files):
    c = cand(files)
    n = inbox.misplaced(c)
    return n, [(r["track"]["index"], r["looksLike"]["index"], r["looksLike"]["copy"]) for r in c["rows"] if r.get("looksLike")]
check("rule: every file on its own track: nothing", odd_of(base) == (0, []), odd_of(base))
check("rule: a title that comes twice on the release (Interlude): nothing", odd_of(base) == (0, []))
f = copy.deepcopy(base); f[5] = F("", "01 - Opening.mp3")
check("rule: no title tag: the file's name without its number counts (01 - Opening.mp3)", odd_of(f) == (1, [(6, 1, True)]), odd_of(f))
f = copy.deepcopy(base); f[5] = F("Opening (2019 Remaster)")
check("rule: a bracketed note doesn't hide it", odd_of(f) == (1, [(6, 1, True)]), odd_of(f))
f = copy.deepcopy(base); f[0] = F("OPENING!")
check("rule: case and punctuation don't make one", odd_of(f) == (0, []), odd_of(f))
f = copy.deepcopy(base); f[5] = F("Schluss")
check("rule: a title that names no track (another language, a typo) is beets' call, as before", odd_of(f) == (0, []), odd_of(f))
f = copy.deepcopy(base); f[0], f[2] = F("Third"), F("Opening")
check("rule: two files swapped: both marked", odd_of(f) == (2, [(1, 3, True), (3, 1, True)]), odd_of(f))
f = copy.deepcopy(base); f[0] = None; f[5] = F("Opening")
check("rule: the right track has no file: marked, not a copy", odd_of(f) == (1, [(6, 1, False)]), odd_of(f))
f = copy.deepcopy(base); f[5] = F("Opening", gone=True)
check("rule: a file already in the trash isn't counted", odd_of(f) == (0, []), odd_of(f))
f = copy.deepcopy(base); f[5] = F("Opening"); f[0] = F("Opening", gone=True)
check("rule: its twin in the trash: marked, not a copy", odd_of(f) == (1, [(6, 1, False)]), odd_of(f))
sys.exit(1 if bad else 0)
PY

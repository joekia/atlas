#!/bin/sh
# Trash one file out of an Inbox folder and put it back, with Doctor's own code and its JSON API, run by
# tools/nas-check.sh inside a throwaway copy of Doctor's container (no network). /doctor holds doctor/ from the repo.
# The bin icon on a file's row in Atlas (Inbox -> a folder -> Track by track) sends inbox_trash_file {key, rel};
# the toast's Undo and Inbox -> Trash -> Restore put it back (restore_batch).
# Prints one line per check and exits 1 if any failed.
set -e
T=$(mktemp -d)
cat > $T/config.yaml <<CFG
directory: $T/lib
library: $T/lib.db
plugins: []
CFG
mkdir -p "$T/review/Album/CD2" "$T/review/Album/.hidden" "$T/review/Other" $T/data
for f in "Album/01 - Song.flac" "Album/01 - Song.mp3" "Album/CD2/02 - Two.flac" "Album/.hidden/x.flac" "Other/01.flac"; do
  ffmpeg -loglevel error -f lavfi -i anullsrc=r=44100:cl=stereo -t 1 -f flac "$T/review/$f"
done
echo "scan" > "$T/review/Album/cover.jpg"
echo "not music" > $T/outside.flac
ln -s $T/outside.flac "$T/review/Album/link.flac"
cp "$T/review/Other/01.flac" "$T/review/loose.mp3"
BEETSDIR=$T /venv/bin/beet -c $T/config.yaml ls >/dev/null 2>&1
BEETSDIR=$T DOCTOR_DATA=$T/data DOCTOR_REVIEW=$T/review DOCTOR_INBOX_TRASH=$T/inbox-trash DOCTOR_INTAKE=$T/intake \
DOCTOR_QUARANTINE=$T/quarantine DOCTOR_SLSKD_DONE=$T/complete DOCTOR_PY=/venv/bin/python ND_USER= \
/venv/bin/python - "$T" <<'PY'
import importlib.util, json, os, sys, threading, time, urllib.request, urllib.error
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

R = os.path.join(T, "review")
A = os.path.join(R, "Album")
key = inbox.key_of("Album")
e = inbox.entry(key)
MBID = "11111111-2222-3333-4444-555555555555"
row = lambda rel: {"file": os.path.basename(rel), "path": os.path.join(A, rel), "title": "Song", "length": 1.0}
inbox.write_json(inbox.lookup_file(key), {
    "key": key, "name": "Album", "sig": e["sig"], "at": time.time(), "searched": {"id": MBID},
    "result": {"albums": [{"n": 0, "dir": ".", "tags": {}, "files": [row("01 - Song.flac"), row("01 - Song.mp3"), row("CD2/02 - Two.flac")],
                           "candidates": [{"pct": 97, "info": {"id": MBID, "album": "Album", "artist": "X"}, "missing": 0,
                                           "rows": [{"track": {"title": "Song"}, "file": row("01 - Song.flac")},
                                                    {"track": {"title": "Two"}, "file": row("CD2/02 - Two.flac")}],
                                           "extra": [row("01 - Song.mp3")]}]}]}})

srv = ld.ThreadingHTTPServer(("127.0.0.1", 0), ld.Handler) if hasattr(ld, "ThreadingHTTPServer") else None
if srv is None:
    import http.server
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), ld.Handler)
threading.Thread(target=srv.serve_forever, daemon=True).start()
def post(body):
    req = urllib.request.Request("http://127.0.0.1:%d/api/action" % srv.server_address[1], method="POST",
                                 data=json.dumps(dict(body, token=ld.TOKEN)).encode(), headers={"Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=20) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as x:
        return x.code, json.loads(x.read())

def files():
    return sorted(os.path.relpath(os.path.join(r, f), R) for r, _, fs in os.walk(R) for f in fs)
before = files()
for rel, why in (("../Other/01.flac", "a path out of the folder"), (os.path.join(R, "Other/01.flac"), "an absolute path"),
                 ("", "nothing"), ("CD2", "a folder"), ("link.flac", "a link"), (".hidden/x.flac", "a hidden folder"),
                 ("nope.flac", "a file that isn't there"), ("CD2/../../Other/01.flac", "a way out further down")):
    code, j = post({"op": "inbox_trash_file", "key": key, "rel": rel})
    check("refused: " + why, code == 400 and not j["ok"] and j["msg"].startswith("That file isn't") and j.get("undo") is None, (code, j))
check("  and nothing moved", files() == before and os.path.exists(os.path.join(T, "outside.flac")))
code, j = post({"op": "inbox_trash_file", "key": "000000000000", "rel": "01 - Song.mp3"})
check("refused: a folder that isn't in the Inbox", code == 400 and j["msg"].startswith("That folder isn't"), j)
lk = inbox.key_of("loose.mp3")
check("refused: a file that sits in the Inbox on its own (trash the whole thing instead)",
      inbox.trash_file_action({"key": lk, "rel": "loose.mp3"})[0].startswith("That file isn't") and os.path.exists(os.path.join(R, "loose.mp3")))
inbox._st["running"] = {"op": "import", "key": key, "name": "Album"}
code, j = post({"op": "inbox_trash_file", "key": key, "rel": "01 - Song.mp3"})
check("refused while the folder is being imported", code == 400 and j["msg"].startswith("That folder is already being worked on"), j)
inbox._st["running"] = None

code, j = post({"op": "inbox_trash_file", "key": key, "rel": "01 - Song.mp3"})
check("trash the mp3: Doctor says so", code == 200 and j["ok"] and j["msg"].startswith("Moved 01 - Song.mp3 to the trash (kept 14 days)"), (code, j))
undo = j.get("undo") or {}
check("  with an Undo that restores its trash batch", undo.get("op") == "bin_restore" and str(undo.get("id", "")).startswith("i:"), undo)
check("  the mp3 left the folder, the flac and the rest stayed", not os.path.exists(os.path.join(A, "01 - Song.mp3"))
      and all(os.path.exists(os.path.join(A, f)) for f in ("01 - Song.flac", "CD2/02 - Two.flac", "cover.jpg")))
b = [x for x in inbox.api_bin()["batches"] if x["id"] == undo.get("id")]
check("  Inbox -> Trash lists it: one song, from the folder, 14 days",
      len(b) == 1 and b[0]["origin"] == "file" and b[0]["label"] == "01 - Song.mp3" and b[0]["audio"] == 1
      and b[0]["sample"] == ["Album/01 - Song.mp3"] and b[0]["daysLeft"] == 14, b)
it = inbox.api_item(key)
ex = it["lookup"]["albums"][0]["candidates"][0]["extra"][0]
fl = it["lookup"]["albums"][0]["candidates"][0]["rows"][0]["file"]
check("  the page marks it gone until beets looks again", ex["gone"] is True and ex["rel"] == "01 - Song.mp3" and fl["gone"] is False
      and fl["rel"] == "01 - Song.flac" and it["stale"] is True, (ex, fl, it["stale"]))
check("  beets looks the folder up again first, with the same release", key in inbox._st["prio"]
      and inbox._st["search"].get(key) == {"id": MBID}, (inbox._st["prio"], inbox._st["search"]))
check("  the form route answers with the message too", ld.do_action({"op": "inbox_trash_file", "key": key, "rel": "01 - Song.mp3"})
      .startswith("That file isn't"))

msg = inbox.run_restore({"bid": undo["id"]})
check("Undo: back in its folder, same name", msg == "Back in the Inbox: Album/01 - Song.mp3" and os.path.exists(os.path.join(A, "01 - Song.mp3")), msg)
check("  the batch is gone", not [x for x in inbox.api_bin()["batches"] if x["id"] == undo["id"]])

msg, bid = inbox.trash_file_action({"key": key, "rel": "CD2/02 - Two.flac"})
check("a file in a subfolder: trashed", bid and not os.path.exists(os.path.join(A, "CD2/02 - Two.flac")), msg)
msg = inbox.restore_batch(bid)
check("  and back in the subfolder", os.path.exists(os.path.join(A, "CD2/02 - Two.flac")), msg)

msg, bid = inbox.trash_file_action({"key": key, "rel": "01 - Song.mp3"})
open(os.path.join(A, "01 - Song.mp3"), "w").write("a new copy came in since")
msg = inbox.restore_batch(bid)
check("its place is taken: it comes back beside, as (2)", os.path.exists(os.path.join(A, "01 - Song (2).mp3"))
      and open(os.path.join(A, "01 - Song.mp3")).read() == "a new copy came in since", (msg, files()))

ok = inbox.key_of("Other")
msg, bid = inbox.trash_file_action({"key": ok, "rel": "01.flac"})
inbox.trash_folder(inbox.entry(ok))
check("the folder went since (imported or trashed): no Other in the Inbox", not os.path.exists(os.path.join(R, "Other")))
msg = inbox.restore_batch(bid)
check("  restoring the file brings it back in a folder with the old name", os.path.exists(os.path.join(R, "Other", "01.flac")), (msg, files()))
srv.shutdown()
sys.exit(1 if bad else 0)
PY

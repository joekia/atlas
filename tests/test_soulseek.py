"""The Soulseek page's server side (server/atlas.py: slskd_view, slskd_search, slskd_action and the routes), against a
fake slskd.

  python3 tests/test_soulseek.py

The fake answers like slskd 0.26.2 where Atlas reads it (checked against the real one on Dec 14, 2026): downloads
and uploads by user, then folder, each file with a state such as "Completed, Rejected"; times in UTC, some without
the Z; search answers whose file names are peers' paths with backslashes; 401 for a wrong key; a plain JSON string
when it refuses ("The server connection must be connected and logged in…"). Standard library only.
"""
import http.client
import http.server
import importlib.util
import json
import os
import re
import shutil
import sys
import tempfile
import threading
import time
import urllib.parse

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TMP = tempfile.mkdtemp(prefix="atlas-soulseek-test-")
HOME = os.path.join(TMP, "atlas")
os.makedirs(HOME)
os.environ.update(ATLAS_HOME=HOME, ATLAS_DOCTOR_DIR=os.path.join(TMP, "doctor"))
spec = importlib.util.spec_from_file_location("atlas", os.path.join(ROOT, "server", "atlas.py"))
atlas = importlib.util.module_from_spec(spec)
try:
    spec.loader.exec_module(atlas)
except SyntaxError as e:
    print("  skipped: server/atlas.py needs a newer Python than %d.%d (%s)" % (sys.version_info[0], sys.version_info[1], e))
    sys.exit(0)
atlas.log = lambda *a: None

PASSED, FAILED = [], []
KEY = "k" * 64
SID = "5d0c1c8e-4d7e-4c39-9d43-0c6e2f2f6a11"


def check(name, cond, detail=""):
    (PASSED if cond else FAILED).append(name)
    print("  %s %s%s" % ("ok  " if cond else "FAIL", name, "" if cond else "  " + str(detail)))


def tf(user, d, name, state, size=1000, got=None, **more):
    f = {"id": "%s-%s" % (user, name), "username": user, "direction": "Download", "filename": d + "\\" + name,
         "size": size, "state": state, "requestedAt": "2026-12-11T06:01:21.1115184",
         "bytesTransferred": size if got is None else got, "averageSpeed": 2000000.5, "percentComplete": 0}
    f.update(more)
    return f


class Fake:
    def __init__(self):
        self.reset()

    def reset(self):
        self.calls, self.offline, self.lock_word = [], False, None
        self.busy, self.busy_starts = 0, False   # refuse the next N searches as busy; whether a refused one still runs
        self.stamp_now = False                   # new searches start "now" (the same-words check looks at that)
        self.hist_q = []
        D = "@@f\\Music\\X\\Wave"
        self.dirs = {"free one": [{"filename": n, "size": 30000000, "extension": "", "length": 200} for n in
                                  ("01 a.flac", "02 b.flac", "03 locked c.flac", "04 d.flac", "05 e.flac", "cover.jpg")]}
        A, B, C = "@@aa\\Music\\X\\Wave", "@@bb\\Music\\Y\\Dawn", "@@cc\\Music\\Z\\Dusk"
        self.downloads = [
            {"username": "done guy", "directories": [{"directory": A, "fileCount": 2, "files": [
                tf("done guy", A, "01 a.flac", "Completed, Succeeded", endedAt="2026-12-11T06:01:28.1995276Z"),
                tf("done guy", A, "02 b.flac", "Completed, Succeeded")]}]},
            {"username": "half/way", "directories": [{"directory": B, "fileCount": 3, "files": [
                tf("half/way", B, "01 a.flac", "Completed, Succeeded"),
                tf("half/way", B, "02 b.flac", "Completed, Rejected", got=0),
                tf("half/way", B, "03 c.flac", "Completed, TimedOut", got=10)]}]},
            {"username": "busy", "directories": [{"directory": C, "fileCount": 3, "files": [
                tf("busy", C, "01 a.flac", "InProgress", got=500, startedAt="2026-12-14T10:00:00Z"),
                tf("busy", C, "02 b.flac", "Queued, Remotely", got=0, placeInQueue=4),
                tf("busy", C, "03 c.flac", "Completed, Succeeded")]}]},
        ]
        self.uploads = [{"username": "u1", "directories": [{"directory": "d", "files": [
            {"state": "InProgress"}, {"state": "Queued, Locally"}, {"state": "Queued, Locally"}, {"state": "Completed, Succeeded"}]}]}]
        f = lambda d, n, size=30000000, **m: dict({"filename": d + "\\" + n, "size": size, "extension": "", "code": 1, "isLocked": False}, **m)
        self.searches = {SID: {"id": SID, "searchText": "x wave", "isComplete": True, "state": "Completed, TimedOut", "responses": [],
                               "startedAt": "2026-12-19T04:21:27.1Z", "endedAt": "2026-12-19T04:21:51.4Z", "responseCount": 4, "fileCount": 12,
                               "lockedFileCount": 0, "token": 7, "responses_full": [
            {"username": "queued one", "hasFreeUploadSlot": False, "queueLength": 40, "uploadSpeed": 9000000, "fileCount": 2, "files": [
                f("@@q\\Music\\X - Wave [24-96]", "01 a.flac", bitDepth=24, sampleRate=96000, length=200),
                f("@@q\\Music\\X - Wave [24-96]", "02 b.flac", bitDepth=24, sampleRate=96000, length=210)]},
            {"username": "free one", "hasFreeUploadSlot": True, "queueLength": 0, "uploadSpeed": 1000000, "fileCount": 5, "files": [
                f("@@f\\Music\\X\\Wave", "01 a.flac", bitDepth=16, sampleRate=44100, length=200),
                f("@@f\\Music\\X\\Wave", "02 b.flac", bitDepth=16, sampleRate=44100, length=210),
                f("@@f\\Music\\X\\Wave", "cover.jpg", size=90000),
                f("@@f\\Music\\X\\Wave", "03 locked c.flac", bitDepth=16, sampleRate=44100, length=10),
                f("@@f\\Music\\X\\Other", "readme.txt", size=10)]},
            {"username": "mp3 one", "hasFreeUploadSlot": True, "queueLength": 0, "uploadSpeed": 5000000, "fileCount": 2, "files": [
                f("@@m\\mp3\\Wave", "01 a.mp3", bitRate=320, length=200),
                f("@@m\\mp3\\Wave", "02 b.mp3", bitRate=320, length=210)]},
            {"username": "vbr one", "hasFreeUploadSlot": True, "queueLength": 0, "uploadSpeed": 5000000, "fileCount": 3, "files": [
                f("@@v\\Wave", "01 a.mp3", bitRate=245, isVariableBitRate=True),
                f("@@v\\Wave", "02 b.mp3", bitRate=230, isVariableBitRate=True),
                f("@@v\\Wave", "03 c.mp3", bitRate=260, isVariableBitRate=True)]},
        ]}}


FAKE = Fake()


class SlskdHandler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def reply(self, code, body=None):
        raw = b"" if body is None else json.dumps(body).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

    def handle_any(self, method):
        n = int(self.headers.get("Content-Length") or 0)
        body = json.loads(self.rfile.read(n)) if n else None
        u = urllib.parse.urlsplit(self.path)
        FAKE.calls.append((method, u.path, urllib.parse.parse_qs(u.query), body))
        if self.headers.get("X-API-Key") != KEY:
            return self.reply(401)
        p = u.path[len("/api/v0"):]
        if method == "GET" and p == "/application":
            return self.reply(200, {"version": {"current": "0.26.2.0"}, "server": {"state": "Connected, LoggedIn", "isConnected": True, "isLoggedIn": True},
                                    "user": {"username": "joey-secret-name"}, "shares": {"files": 4752, "directories": 447, "scanning": False}})
        if method == "GET" and p == "/transfers/downloads":
            return self.reply(200, FAKE.downloads)
        if method == "GET" and p == "/transfers/uploads":
            return self.reply(200, FAKE.uploads)
        if method == "POST" and p == "/searches":
            if FAKE.offline:
                return self.reply(409, "The server connection must be connected and logged in to perform a search (currently: Disconnected)")
            new = {"id": body["id"], "searchText": body["searchText"], "isComplete": False, "state": "InProgress", "responses": [],
                   "startedAt": "2026-12-19T04:2%d:00Z" % (len(FAKE.searches) % 10), "responseCount": 0, "fileCount": 0, "responses_full": []}
            if FAKE.stamp_now:
                new["startedAt"] = time.strftime("%Y-%m-%dT%H:%M:%S", time.gmtime())
            if FAKE.busy:     # slskd 0.26 when another request is still going: sometimes the search runs all the same
                FAKE.busy -= 1
                if FAKE.busy_starts:
                    FAKE.searches[body["id"]] = new
                return self.reply(500, "Only one concurrent operation is permitted. Wait until the previous request completes")
            FAKE.searches[body["id"]] = new
            return self.reply(200, new)
        if method == "GET" and p == "/searches":
            return self.reply(200, [dict((k, v) for k, v in x.items() if k != "responses_full") for x in FAKE.searches.values()])
        m = re.match(r"^/searches/([^/]+)(/responses)?$", p)
        if method == "GET" and m:
            s = FAKE.searches.get(m.group(1))
            if not s:
                return self.reply(404)
            return self.reply(200, s["responses_full"] if m.group(2) else dict((k, v) for k, v in s.items() if k != "responses_full"))
        m = re.match(r"^/searches/([^/]+)$", p)
        if method in ("PUT", "DELETE") and m:
            if m.group(1) not in FAKE.searches:
                return self.reply(404)
            if method == "PUT":
                FAKE.searches[m.group(1)]["isComplete"] = True
            else:
                if not FAKE.searches[m.group(1)].get("isComplete"):
                    return self.reply(409, "A search can't be removed while it's running")
                del FAKE.searches[m.group(1)]
            return self.reply(204)
        m = re.match(r"^/users/([^/]+)/directory$", p)
        if method == "POST" and m:
            user = urllib.parse.unquote(m.group(1))
            if user not in FAKE.dirs:
                return self.reply(500, "Failed to establish a direct or indirect message connection")
            return self.reply(200, [{"name": body["directory"], "fileCount": len(FAKE.dirs[user]), "files": FAKE.dirs[user]}])
        if method == "GET" and p.startswith("/telemetry/reports/transfers/"):
            kind = p.rsplit("/", 1)[-1]
            ok = lambda b, n, u: {"Succeeded": {"totalBytes": b, "count": n, "distinctUsers": u}, "Rejected": {"totalBytes": 9, "count": 9, "distinctUsers": 9}}
            if kind == "summary":
                return self.reply(200, {"Download": ok(1000, 10, 3), "Upload": ok(2290, 20, 4)})
            if kind == "histogram":
                FAKE.hist_q.append(urllib.parse.parse_qs(u.query))
                return self.reply(200, {"2026-12-01T00:00:00Z": {}, "2026-12-02T00:00:00Z": {"Download": ok(600, 6, 2)},
                                        "2026-12-03T00:00:00Z": {"Download": ok(400, 4, 1), "Upload": ok(2290, 20, 4)}})
        if method == "POST" and p == "/transfers/downloads/batches":
            fails = [{"filename": x["filename"], "message": "File not shared."} for x in body["files"] if FAKE.lock_word and FAKE.lock_word in x["filename"]]
            return self.reply(200, {"batch": {"id": "b1"}, "failures": fails})
        if method == "DELETE" and p.startswith("/transfers/downloads/"):
            return self.reply(204)
        return self.reply(404)

    def do_GET(self):
        self.handle_any("GET")

    def do_POST(self):
        self.handle_any("POST")

    def do_DELETE(self):
        self.handle_any("DELETE")

    def do_PUT(self):
        self.handle_any("PUT")


fake_srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), SlskdHandler)
threading.Thread(target=fake_srv.serve_forever, daemon=True).start()
FAKE_URL = "http://127.0.0.1:%d" % fake_srv.server_address[1]
CONF = os.path.join(HOME, "slskd.json")


def set_conf(key=KEY, url=None):
    with open(CONF, "w") as f:
        json.dump({"key": key, "url": url or FAKE_URL}, f)


def err(fn, *a):
    try:
        fn(*a)
    except atlas.SlskdError as e:
        return e
    return None


print("Small pieces")
check("a peer's path splits on backslashes", atlas.slsk_dir("@@aa\\Music\\X\\01 a.flac") == "@@aa\\Music\\X"
      and atlas.slsk_base("@@aa\\Music\\X\\01 a.flac") == "01 a.flac" and atlas.slsk_base("@@aa\\Music\\X\\") == "X")
check("a name without a folder has none", atlas.slsk_dir("song.flac") == "")
check("slskd's times are UTC with or without the Z",
      atlas.slskd_time("2026-12-11T06:01:21.1115184") == atlas.slskd_time("2026-12-11T06:01:21Z") == 1796968881
      and atlas.slskd_time(None) == 0, atlas.slskd_time("2026-12-11T06:01:21Z"))
check("transfer states in one word", [atlas.slskd_state(s) for s in ("Completed, Succeeded", "Completed, Rejected", "InProgress", "Initializing", "Queued, Remotely", "Requested", "None")]
      == ["done", "failed", "active", "active", "queued", "queued", "queued"])
with open(os.path.join(TMP, "route"), "w") as f:
    f.write("Iface\tDestination\tGateway\tFlags\nbr0\t0006A8C0\t00000000\t0001\neth0\t00000000\t010610AC\t0003\n")
check("the NAS is the container's default gateway", atlas.default_gateway(os.path.join(TMP, "route")) == "172.16.6.1")

print("\nNo key, a wrong key, no slskd")
if os.path.exists(CONF):
    os.remove(CONF)
e = err(atlas.slskd_view)
check("no key file: says so, as a missing key", e is not None and e.nokey and e.code == 503 and "no key" in str(e), e)
set_conf(key="wrong")
e = err(atlas.slskd_view)
check("a key slskd refuses: says so", e is not None and e.nokey and str(e) == "slskd refused Atlas's key.", e)
closed = http.server.HTTPServer(("127.0.0.1", 0), SlskdHandler)
port = closed.server_address[1]
closed.server_close()
set_conf(url="http://127.0.0.1:%d" % port)
e = err(atlas.slskd_view)
check("slskd not there: says it didn't answer", e is not None and not e.nokey and str(e) == "slskd didn't answer.", e)
set_conf()

print("\nStatus and downloads")
v = atlas.slskd_view()
check("signed in, the version, what it shares", v["status"] == {"connected": True, "loggedIn": True, "state": "Connected, LoggedIn", "version": "0.26.2.0",
                                                               "files": 4752, "folders": 447, "scanning": False}, v["status"])
check("Joey's own Soulseek name isn't passed on", "joey-secret-name" not in json.dumps(v))
check("uploads counted, not named", v["uploads"] == {"active": 1, "queued": 2}, v["uploads"])
D = v["downloads"]
check("one row per folder, the busy one first, then failed, then done", [g["state"] for g in D] == ["active", "partial", "done"], [g["state"] for g in D])
busy, half, done = D
check("a busy folder: its counts, bytes so far and speed", busy["count"] == {"active": 1, "queued": 1, "done": 1} and busy["got"] == 500 + 0 + 1000
      and busy["pct"] == 50.0 and busy["speed"] == 2000000, busy)
check("a waiting file keeps its place in the queue", [f["place"] for f in busy["files"]] == [None, 4, None])
check("failed files say why: refused, timed out", [f["why"] for f in half["files"]] == ["", "refused", "timed out"] and half["count"] == {"done": 1, "failed": 2})
check("the folder's name is the last part of the path, and the full path stays for actions", half["folder"] == "Dawn" and half["dir"] == "@@bb\\Music\\Y\\Dawn" and half["user"] == "half/way")
check("a finished file counts as all there, whatever slskd says it moved", done["got"] == done["size"] == 2000 and done["pct"] == 100.0)
check("when: the latest time any file moved", done["at"] == atlas.slskd_time("2026-12-11T06:01:28Z"))

print("\nSearch")
FAKE.calls = []
r = atlas.slskd_search_start("  x   wave  ")
post = [c for c in FAKE.calls if c[0] == "POST"]
check("a search goes to slskd with Atlas's own id and the words tidied", atlas.is_uuid(r["id"]) and r["q"] == "x wave"
      and post and post[0][1] == "/api/v0/searches" and post[0][3] == {"id": r["id"], "searchText": "x wave"}, (r, post))
check("too short: refused before slskd sees it", (err(atlas.slskd_search_start, " a b ") or atlas.SlskdError("")).code == 400)
FAKE.offline = True
e = err(atlas.slskd_search_start, "x wave")
check("slskd not signed in: its refusal in plain words", e is not None and "isn't signed in to Soulseek" in str(e), e)
FAKE.offline = False
FAKE.calls, FAKE.busy, FAKE.busy_starts = [], 1, True
n0 = len(FAKE.searches)
r = atlas.slskd_search_start("tweaker poem", wait=0.01)
posts = [c for c in FAKE.calls if c[0] == "POST"]
check("slskd says it's busy but started the search: Atlas follows it, no second search", r["ok"] and r["id"] in FAKE.searches
      and len(posts) == 1 and len(FAKE.searches) == n0 + 1, (r, posts))
FAKE.calls, FAKE.busy, FAKE.busy_starts = [], 1, False
r = atlas.slskd_search_start("tweaker poem", wait=0.01)
posts = [c for c in FAKE.calls if c[0] == "POST"]
check("busy and it didn't start: asked again with the same id, one search", r["ok"] and len(posts) == 2
      and posts[0][3]["id"] == posts[1][3]["id"] == r["id"] and len(FAKE.searches) == n0 + 2, (r, posts))
FAKE.calls, FAKE.busy, FAKE.busy_starts = [], 9, False
e = err(atlas.slskd_search_start, "tweaker poem", 0.01)
posts = [c for c in FAKE.calls if c[0] == "POST"]
check("busy every time: three tries, then plain words and a pointer to the list", e is not None and e.code == 503
      and "busy" in str(e) and "listed below" in str(e) and len(posts) == atlas.SLSKD_TRIES == 3 and len(FAKE.searches) == n0 + 2, (e, posts))
FAKE.busy = 0
L = atlas.slskd_searches()
S3 = L["searches"]
check("the searches: running ones first, newest first, then the finished one", [x["done"] for x in S3] == [False, False, False, True]
      and [x["started"] for x in S3[:3]] == sorted([x["started"] for x in S3[:3]], reverse=True)
      and S3[-1]["id"] == SID and L["running"] == 3 and L["total"] == 4, L)
x = L["searches"][-1]
check("each says its words, state, answers, files and times", x["q"] == "x wave" and x["people"] == 4 and x["files"] == 12
      and x["started"] == atlas.slskd_time("2026-12-19T04:21:27Z") and x["ended"] == atlas.slskd_time("2026-12-19T04:21:51Z")
      and "responses" not in x and "token" not in x, x)
check("a search name that isn't one: 404 without asking slskd", (err(atlas.slskd_search, "../../x") or atlas.SlskdError("")).code == 404)
s = atlas.slskd_search(SID)
R = s["results"]
check("answers as folders: songs only, a folder with no songs left out", [(x["user"], x["folder"]) for x in R]
      == [("free one", "Wave"), ("mp3 one", "Wave"), ("vbr one", "Wave"), ("queued one", "X - Wave [24-96]")], [(x["user"], x["folder"]) for x in R])
check("free slot first, then the better format: lossless, 320, VBR", [x["quality"] for x in R] == ["FLAC 16/44.1", "MP3 320", "MP3 ~245", "FLAC 24/96"], [x["quality"] for x in R])
free = R[0]
check("a folder: its songs, all its files, size, length, where it sits", free["songs"] == 3 and free["files"] == 4 and free["length"] == 420
      and free["parent"] == "X" and free["size"] == 30000000 * 3 + 90000, free)
check("its songs are listed by name, without the cover", [x["name"] for x in free["list"]] == ["01 a.flac", "02 b.flac", "03 locked c.flac"])
check("the search's state comes along", s["done"] and s["people"] == 4 and s["q"] == "x wave")

print("\nThe same words twice (dupsearch1)")
keep = dict(FAKE.searches)
FAKE.calls, FAKE.stamp_now = [], True
r1 = atlas.slskd_search_start("The Living Faces Jane!")
r2 = atlas.slskd_search_start("  the living   faces JANE! ")
posts = [c for c in FAKE.calls if c[0] == "POST"]
check("asked again while it runs: the page follows the first search, slskd gets one", r1["id"] == r2["id"] and r2.get("again")
      and len(posts) == 1, (r1, r2, posts))
FAKE.searches[r1["id"]]["isComplete"] = True
r3 = atlas.slskd_search_start("The Living Faces Jane!")
check("once it's finished, the same words search again", r3["id"] != r1["id"] and not r3.get("again"), r3)
FAKE.searches[r3["id"]]["startedAt"] = "2026-01-01T00:00:00Z"
r4 = atlas.slskd_search_start("The Living Faces Jane!")
check("a search for the same words that started long ago doesn't count", r4["id"] != r3["id"], r4)
FAKE.calls = []
got = []
ths = [threading.Thread(target=lambda: got.append(atlas.slskd_search_start("ivri Tower of Memories")["id"])) for _ in range(6)]
[t.start() for t in ths]
[t.join() for t in ths]
posts = [c for c in FAKE.calls if c[0] == "POST"]
check("six presses at once: one search, all six follow it", len(posts) == 1 and len(set(got)) == 1 and len(got) == 6, (posts, got))
FAKE.searches.clear(); FAKE.searches.update(keep); FAKE.stamp_now = False

print("\nGet, stop, try again, remove, clear")
FAKE.calls = []
r = atlas.slskd_action({"action": "get", "search": SID, "user": "free one", "dir": "@@f\\Music\\X\\Wave"})
b = [c for c in FAKE.calls if c[0] == "POST"][-1]
check("get asks slskd for the whole folder (songs and cover), named and sized as the peer sent them",
      b[1] == "/api/v0/transfers/downloads/batches" and b[3]["username"] == "free one" and b[3]["searchId"] == SID
      and sorted(x["filename"].split("\\")[-1] for x in b[3]["files"]) == ["01 a.flac", "02 b.flac", "03 locked c.flac", "cover.jpg"]
      and all(x["size"] for x in b[3]["files"]), b)
check("and says how many", r["ok"] and r["queued"] == 4 and r["msg"] == "Asked for Wave: 4 files.", r)
FAKE.lock_word = "locked"
r = atlas.slskd_action({"action": "get", "search": SID, "user": "free one", "dir": "@@f\\Music\\X\\Wave"})
check("a file slskd couldn't queue is left out of the count", r["queued"] == 3, r)
FAKE.lock_word = "\\"
e = err(atlas.slskd_action, {"action": "get", "search": SID, "user": "free one", "dir": "@@f\\Music\\X\\Wave"})
check("none queued: slskd's reason", e is not None and str(e) == "File not shared.", e)
FAKE.lock_word = None
e = err(atlas.slskd_action, {"action": "get", "search": SID, "user": "free one", "dir": "@@f\\Music\\Nope"})
check("a folder that isn't in the answers: 404, nothing queued", e is not None and e.code == 404)
e = err(atlas.slskd_action, {"action": "get", "search": "nope", "user": "free one", "dir": "@@f\\Music\\X\\Wave"})
check("a search name that isn't one: 404", e is not None and e.code == 404)

FAKE.calls = []
r = atlas.slskd_action({"action": "cancel", "user": "busy", "dir": "@@cc\\Music\\Z\\Dusk"})
dels = [c for c in FAKE.calls if c[0] == "DELETE"]
check("stop cancels only what's still going or waiting, and keeps it in the list",
      sorted(urllib.parse.unquote(c[1].split("/")[-1]) for c in dels) == ["busy-01 a.flac", "busy-02 b.flac"] and all(c[2]["remove"] == ["false"] for c in dels), dels)
FAKE.calls = []
atlas.slskd_action({"action": "retry", "user": "half/way", "dir": "@@bb\\Music\\Y\\Dawn"})
dels = [c for c in FAKE.calls if c[0] == "DELETE"]
post = [c for c in FAKE.calls if c[0] == "POST"]
check("a user name is one piece of the address, slashes and all", dels and all(c[1].startswith("/api/v0/transfers/downloads/half%2Fway/") for c in dels), dels)
check("try again: the failed files' old records go, then just those are asked for again",
      len(dels) == 2 and all(c[2]["remove"] == ["true"] for c in dels)
      and [x["filename"].split("\\")[-1] for x in post[0][3]["files"]] == ["02 b.flac", "03 c.flac"] and "searchId" not in post[0][3], (dels, post))
r = atlas.slskd_action({"action": "retry", "user": "done guy", "dir": "@@aa\\Music\\X\\Wave"})
check("try again with nothing failed: says so", r["msg"] == "Nothing in Wave failed.")
FAKE.calls = []
r = atlas.slskd_action({"action": "forget", "user": "busy", "dir": "@@cc\\Music\\Z\\Dusk"})
dels = [c for c in FAKE.calls if c[0] == "DELETE"]
check("remove from the list: only finished files, and nothing is deleted on disk", [urllib.parse.unquote(c[1].split("/")[-1]) for c in dels] == ["busy-03 c.flac"]
      and dels[0][2]["remove"] == ["true"] and "files stay" in r["msg"], (dels, r))
FAKE.calls = []
atlas.slskd_action({"action": "clear"})
check("clear finished: slskd's own clear", [(c[0], c[1]) for c in FAKE.calls] == [("DELETE", "/api/v0/transfers/downloads/all/completed")])
e = err(atlas.slskd_action, {"action": "cancel", "user": "busy", "dir": "@@cc\\gone"})
check("a folder slskd doesn't have: 404", e is not None and e.code == 404)
e = err(atlas.slskd_action, {"action": "delete", "user": "busy", "dir": "x"})
check("anything else: refused", e is not None and e.code == 400)
e = err(atlas.slskd_action, {"action": "cancel", "user": "", "dir": "x"})
check("no user: refused", e is not None and e.code == 400)

print("\nSort numbers, a folder's other files, the whole folder, clearing searches, stats (slskmerge1)")
R = atlas.slskd_search(SID)["results"]
q24 = next(x for x in R if x["user"] == "queued one")
check("each folder says its bit depth, sample rate and bitrate", q24["depth"] == 24 and q24["rate"] == 96000, q24)
check("a lossless folder's bitrate comes from size and length", q24["kbps"] == round(30000000 * 8 / 205 / 1000) or q24["kbps"] == round(30000000 * 8 / 200 / 1000), q24["kbps"])
m3 = next(x for x in R if x["user"] == "mp3 one")
check("an MP3 folder's bitrate is what the files say", m3["kbps"] == 320 and m3["depth"] == 0, m3)
FAKE.calls = []
b = atlas.slskd_action({"action": "browse", "user": "free one", "dir": "@@f\\Music\\X\\Wave"})
post = [c for c in FAKE.calls if c[0] == "POST"]
check("browse asks the person for the folder by its full path", post and post[0][1] == "/api/v0/users/free%20one/directory"
      and post[0][3] == {"directory": "@@f\\Music\\X\\Wave"}, post)
check("and lists its songs (5) and other files (the cover)", b["songs"] == 5 and b["files"] == 6 and [x["name"] for x in b["other"]] == ["cover.jpg"]
      and b["list"][3]["name"] == "04 d.flac", b)
e = err(atlas.slskd_action, {"action": "browse", "user": "queued one", "dir": "@@q\\x"})
check("someone who can't be reached: slskd's reason", e is not None and "connection" in str(e), e)
FAKE.calls = []
r = atlas.slskd_action({"action": "get", "search": SID, "user": "free one", "dir": "@@f\\Music\\X\\Wave", "whole": True})
bt = [c for c in FAKE.calls if c[1].endswith("/batches")][-1]
check("get with the whole folder: every file in it, by full path", sorted(x["filename"] for x in bt[3]["files"]) == sorted(
      "@@f\\Music\\X\\Wave\\" + n for n in ("01 a.flac", "02 b.flac", "03 locked c.flac", "04 d.flac", "05 e.flac", "cover.jpg")), bt[3])
check("and says how many more than the search showed", r["queued"] == 6 and "2 more than the search showed" in r["msg"], r)
r = atlas.slskd_action({"action": "get", "search": SID, "user": "mp3 one", "dir": "@@m\\mp3\\Wave", "whole": True})
check("the folder can't be listed: what the search showed, and why", r["queued"] == 2 and "only what the search showed" in r["msg"], r)
keep = dict(FAKE.searches)
FAKE.searches["11111111-2222-3333-4444-555555555555"] = {"id": "11111111-2222-3333-4444-555555555555", "searchText": "running", "isComplete": False, "responses_full": []}
FAKE.calls = []
r = atlas.slskd_action({"action": "forget-search", "id": SID})
check("forget one search: only that one goes", r["cleared"] == 1 and SID not in FAKE.searches and len(FAKE.searches) == len(keep), (r, list(FAKE.searches)))
e = err(atlas.slskd_action, {"action": "forget-search", "id": SID})
check("a search that's gone already: 404", e is not None and e.code == 404, e)
FAKE.calls = []
r = atlas.slskd_action({"action": "clear-searches"})
ways = [(c[0], c[1].rsplit("/", 1)[-1][:8]) for c in FAKE.calls if c[0] in ("PUT", "DELETE")]
check("clear all: a running search is stopped first, then every one is forgotten", not FAKE.searches and r["cleared"] == len(keep)
      and ("PUT", "11111111") in ways and ways.index(("PUT", "11111111")) < ways.index(("DELETE", "11111111")), (r, ways))
check("and no download or file is touched", not [c for c in FAKE.calls if "/transfers/" in c[1] and c[0] != "GET"])
r = atlas.slskd_action({"action": "clear-searches"})
check("nothing left: says so", r["cleared"] == 0 and r["msg"] == "No searches to clear.", r)
FAKE.searches.update(keep)
FAKE.hist_q = []
st_ = atlas.slskd_stats("30d", now=atlas.slskd_time("2026-12-19T00:00:00Z"))
check("stats as slskd adds them up: every transfer, finished or not, and the finished part apart",
      st_["down"] == {"bytes": 1009, "files": 19, "okBytes": 1000, "okFiles": 10} and st_["up"] == {"bytes": 2299, "files": 29, "okBytes": 2290, "okFiles": 20}, st_)
check("  the ratio is slskd's (all up over all down), people are those a transfer finished with", st_["ratio"] == round(2299 / 1009, 2) and st_["peers"] == 7, st_)
check("the chart: one point per bucket, oldest first, empty days at 0", [(b["down"], b["up"]) for b in st_["buckets"]] == [(0, 0), (609, 0), (409, 2299)], st_["buckets"])
check("30 days: 30 buckets from 30 days back", FAKE.hist_q[-1]["buckets"] == ["30"] and FAKE.hist_q[-1]["start"][0].startswith("2026-11-19"), FAKE.hist_q)
check("and it says if slskd is signed in, and the uploads", st_["status"]["loggedIn"] and st_["uploads"] == {"active": 1, "queued": 2}, st_["status"])
FAKE.hist_q = []
st_ = atlas.slskd_stats("all", now=atlas.slskd_time("2026-12-19T00:00:00Z"))
check("all of it: starts on the first day slskd kept anything", st_["start"] == atlas.slskd_time("2026-12-02T00:00:00Z") and len(FAKE.hist_q) == 2, (st_["start"], FAKE.hist_q))
check("an unknown range is 30 days", atlas.slskd_stats("forever")["range"] == "30d")

print("\nThrough Atlas's own server")
srv = atlas.ThreadingHTTPServer(("127.0.0.1", 0), atlas.Handler)
threading.Thread(target=srv.serve_forever, daemon=True).start()


def req(method, path, body=None, headers=None):
    c = http.client.HTTPConnection("127.0.0.1", srv.server_address[1], timeout=10)
    h = {"Content-Type": "application/json"} if body is not None else {}
    h.update(headers or {})
    c.request(method, path, json.dumps(body) if body is not None else None, h)
    r = c.getresponse()
    raw = r.read().decode()
    c.close()
    return r.status, raw


code, raw = req("GET", "/atlas/api/slskd")
check("GET api/slskd: status and downloads", code == 200 and json.loads(raw)["status"]["files"] == 4752, (code, raw[:200]))
check("the key never goes to the browser", KEY not in raw)
code, raw = req("GET", "/atlas/api/slskd/searches")
check("GET api/slskd/searches: the list", code == 200 and len(json.loads(raw)["searches"]) == 4 and KEY not in raw, (code, raw[:200]))
code, raw = req("GET", "/atlas/api/slskd/search/" + SID)
check("GET api/slskd/search/<id>: the folders", code == 200 and len(json.loads(raw)["results"]) == 4, (code, raw[:200]))
code, raw = req("POST", "/atlas/api/slskd", {"action": "clear"}, {"Sec-Fetch-Site": "cross-site"})
check("an action from another site: refused before slskd hears of it", code == 403)
code, raw = req("GET", "/atlas/api/slskd/stats?range=7d")
check("GET api/slskd/stats?range=7d", code == 200 and json.loads(raw)["range"] == "7d" and KEY not in raw, (code, raw[:200]))
code, raw = req("POST", "/atlas/api/slskd", {"action": "get", "search": SID, "user": "mp3 one", "dir": "@@m\\mp3\\Wave"}, {"Sec-Fetch-Site": "same-origin"})
check("POST api/slskd from Atlas's page works", code == 200 and json.loads(raw)["queued"] == 2, (code, raw))
os.remove(CONF)
code, raw = req("GET", "/atlas/api/slskd")
j = json.loads(raw)
check("no key: 503 with nokey, so the page can explain", code == 503 and j["nokey"] and not j["ok"], (code, raw))
srv.shutdown()
fake_srv.shutdown()
shutil.rmtree(TMP, ignore_errors=True)

print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)

"""Atlas's Playlists page on the server (server/atlas.py: playlists_view, playlist_wish, wants_add_many, the API).

  python3 tests/test_playlists.py

tools/apple_import.py writes the Apple Music playlists to atlas/playlists/apple.json. Atlas works out, on every look,
which songs are in the library, on the wishlist or missing, and puts a playlist's missing songs on the wishlist in one
go ("mass wishlist"), with an Undo. The library index (match.json) and the playlists are made up. Standard library only.
"""
import http.client
import importlib.util
import json
import os
import shutil
import sys
import tempfile
import threading

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TMP = tempfile.mkdtemp(prefix="atlas-playlists-test-")
HOME = os.path.join(TMP, "atlas")
os.makedirs(os.path.join(HOME, "playlists"))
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


def check(name, cond, detail=""):
    (PASSED if cond else FAILED).append(name)
    print("  %s %s%s" % ("ok  " if cond else "FAIL", name, "" if cond else "  " + str(detail)))


f, n = atlas.fold, atlas.norm_title
LIB = {"t1": ["Ode to Sleep", "twenty one pilots", "ar1", "rock", "a10", None],
       "t2": ["There There. (The Boney King of Nowhere.)", "Radiohead", "ar2", "rock", "a11", None],
       "t3": ["Hula Girl", "The Neighbourhood", "ar3", "rock", "a12", None]}
json.dump({"t": LIB, "rec": {}, "rg": {}, "albums": {},
           "at": {f(v[1]) + "|" + n(v[0]): k for k, v in LIB.items()}}, open(os.path.join(HOME, "match.json"), "w"))
SONGS = [
    {"artist": "Twenty One Pilots", "title": "Ode to Sleep", "album": "Regional at Best", "year": 2011, "length": 308},
    {"artist": "Radiohead", "title": "There There", "album": "Hail to the Thief", "year": 2003},
    {"artist": "Neighbourhood", "title": "Hula Girl", "album": "(((((ultraSOUND)))))"},
    {"artist": "Molchat Doma", "title": "Sudno", "album": "Etazhi", "year": 2018},
    {"artist": "Molchat Doma", "title": "Toska", "album": "Etazhi", "year": 2018},
    {"artist": "Tame Impala", "title": "Let It Happen", "album": "Currents", "year": 2015},
    {"artist": "Arctic Monkeys", "title": "505", "album": "Favourite Worst Nightmare"},
    {"artist": "", "title": "No artist"},
]
json.dump({"source": "Apple Music", "playlists": [
    {"id": "am1", "name": "Chill - Side A", "kind": "Playlist", "added": "2024-01-02", "items": SONGS},
    {"id": "am2", "name": "Rock", "kind": "Playlist", "items": SONGS[:2]},
    {"bad": "no id"}]}, open(os.path.join(HOME, "playlists", "apple.json"), "w"))
atlas.save_wants([{"id": "w1", "kind": "album", "artist": "Tame Impala", "title": "Currents", "status": "wanted"}])

print("What's in each playlist")
v = atlas.playlists_view()
names = [p["name"] for p in v["playlists"]]
check("both playlists, the broken entry left out", names == ["Chill - Side A", "Rock"], names)
p = atlas.playlists_view("am1")
st = {r["title"]: r["state"] for r in p["items"]}
check("in the library: same artist and title, case aside", st["Ode to Sleep"] == "have")
check("  a title with a subtitle in the library (loose)", st["There There"] == "have")
check("  an artist without \"The\"", st["Hula Girl"] == "have")
check("  with its album key, for the link", p["items"][0]["albumKey"] == "a10" and p["items"][0]["track"] == "t1", p["items"][0])
check("on the wishlist: its album is wanted", st["Let It Happen"] == "wanted")
check("missing: the rest", [t for t, s in st.items() if s == "missing"] == ["Sudno", "Toska", "505", "No artist"], st)
check("counts", (p["n"], p["have"], p["wanted"], p["missing"]) == (8, 3, 1, 4), p)
check("the covers of its albums in the library, each once", v["playlists"][0]["covers"] == ["a10", "a11", "a12"], v["playlists"][0])
check("a playlist that isn't there: None", atlas.playlists_view("nope") is None)

print("Mass wishlist")
r = atlas.playlist_wish("am1")
w = atlas.load_wants()
added = [x for x in w if x.get("source") == "playlists"]
check("adds the missing songs that have an artist", r["added"] == 3 and len(added) == 3, r)
check("  as songs, with album, year and where they came from", all(x["kind"] == "song" for x in added)
      and added[0]["album"] == "Etazhi" and added[0]["year"] == "2018"
      and added[0]["note"] == "From your Apple Music playlist “Chill - Side A”", added[0])
check("  and they show as on the wishlist now", atlas.playlists_view("am1")["wanted"] == 4)
r2 = atlas.playlist_wish("am1")
check("again: nothing new", r2["added"] == 0 and len(atlas.load_wants()) == 4, r2)
check("Undo takes back exactly those", atlas.wants_remove({"ids": r["ids"]}) == 3
      and [x["id"] for x in atlas.load_wants()] == ["w1"])
try:
    atlas.playlist_wish("nope")
    check("a playlist that isn't there: a plain error", False)
except ValueError as e:
    check("a playlist that isn't there: a plain error", "isn't there" in str(e))

print("The 5,000 cap")
atlas.save_wants([{"id": "x%d" % i, "kind": "song", "artist": "A", "title": "S%d" % i, "status": "wanted"} for i in range(4999)])
new, already, full = atlas.wants_add_many([{"kind": "song", "artist": "B", "title": "T%d" % i} for i in range(3)])
check("fills up to 5,000 and says how many didn't fit", len(new) == 1 and full == 2 and len(atlas.load_wants()) == 5000)
atlas.save_wants([])

print("Through the API")
srv = atlas.ThreadingHTTPServer(("127.0.0.1", 0), atlas.Handler) if hasattr(atlas, "ThreadingHTTPServer") else None
if srv is None:
    import http.server
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), atlas.Handler)
threading.Thread(target=srv.serve_forever, daemon=True).start()
port = srv.server_address[1]


def call(method, path, body=None):
    c = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
    c.request(method, path, body=json.dumps(body) if body is not None else None,
              headers={"Content-Type": "application/json", "Origin": "http://127.0.0.1:%d" % port, "Host": "127.0.0.1:%d" % port})
    r = c.getresponse()
    return r.status, json.loads(r.read() or b"{}")


code, j = call("GET", "/api/playlists")
check("GET /api/playlists lists them with counts", code == 200 and j["playlists"][1]["have"] == 2, (code, j))
code, j = call("GET", "/api/playlists/am1")
check("GET /api/playlists/am1 has the songs", code == 200 and len(j["items"]) == 8, code)
code, j = call("GET", "/api/playlists/nope")
check("an unknown one: 404", code == 404)
code, j = call("POST", "/api/playlists", {"action": "wish", "id": "am1"})
check("POST wish adds them", code == 200 and j["added"] == 4, (code, j))
code, j2 = call("POST", "/api/playlists", {"action": "unwish", "ids": j.get("ids", [])})
check("POST unwish takes them back", code == 200 and j2["removed"] == 4 and atlas.load_wants() == [], (code, j2))
srv.shutdown()

shutil.rmtree(TMP, ignore_errors=True)
print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)

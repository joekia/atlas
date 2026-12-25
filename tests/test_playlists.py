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

print("A title spelled otherwise (plgap1)")
near = lambda a, b: bool(atlas.near_title(a, b))
check("the same song: the rest of its name, other signs, a letter off", near("Jynweythek", "Jynweythek Ylow") and near("Wavestep", "W∆VESTEP")
      and near("Photosynthesis", "PH0T0SYNTHESIS") and near("Tu m'as Tué", "Tu m’as tuée") and near("Bitter F**k", "Bitter Fuck")
      and near("Polyethylene, Pts. 1 & 2 (Remastered)", "Polyethylene (Parts 1 & 2)"))
check("two songs: another number, a live take, a remix, a short name, another name", not near("Recorder 21", "Recorder 22")
      and not near("Pyramid Song", "Pyramid Song (live)") and not near("Ageispolis", "Ageispolis (Mix)") and not near("#3", "#19")
      and not near("QKThr", "hat 2b 2012b") and not near("I", "Isle"))
LIB["t4"] = ["Jynweythek Ylow", "Aphex Twin", "ar4", "electronic", "a13", None]
LIB["t5"] = ["Minipops 67", "Aphex Twin", "ar4", "electronic", "a13", None]
ND = {"t1": "nd1", "t2": "nd2", "t3": "nd3", "t4": "nd4", "t5": "nd5"}
json.dump({"t": LIB, "rec": {}, "rg": {}, "albums": {"a13": ["Drukqs", "Aphex Twin"]}, "nd": ND,
           "at": {f(v[1]) + "|" + n(v[0]): k for k, v in LIB.items()}}, open(os.path.join(HOME, "match.json"), "w"))
os.utime(os.path.join(HOME, "match.json"), (1, 1))
json.dump({"albums": [], "tracks": [["t4", "Jynweythek Ylow", "a13", None, None, 1, 143], ["t5", "Minipops 67", "a13", None, None, 2, 287]]},
          open(os.path.join(HOME, "lib.json"), "w"))
idx = atlas.have_index()
check("found when it is as long, not without a length or with another one", atlas.song_in_library("Aphex Twin", "Jynweythek", idx, 144) == "t4"
      and atlas.song_in_library("Aphex Twin", "Jynweythek", idx) is None and atlas.song_in_library("Aphex Twin", "Jynweythek", idx, 150) is None
      and atlas.song_in_library("Somebody", "Jynweythek", idx, 144) is None)

print("The playlist behind one in Navidrome, for the desktop app (plgap1)")
GAPS = [SONGS[0], {"artist": "Aphex Twin", "title": "Avril 14th", "album": "Drukqs", "year": 2001, "length": 126},
        {"artist": "Aphex Twin", "title": "Jynweythek", "album": "Drukqs", "length": 144}, SONGS[5], SONGS[3], {"artist": "", "title": ""}]
json.dump({"source": "Spotify", "playlists": [{"id": "spotify-G", "name": "Gaps", "items": GAPS}]}, open(os.path.join(HOME, "playlists", "gaps.json"), "w"))
atlas.save_wants([{"id": "w1", "kind": "album", "artist": "Tame Impala", "title": "Currents", "status": "wanted", "hold": True},
                  {"id": "w2", "kind": "song", "artist": "Molchat Doma", "title": "Sudno", "status": "wanted"},
                  {"id": "w3", "kind": "album", "artist": "Aphex Twin", "title": "Drukqs", "status": "wanted"}])
check("not one Doctor keeps: nothing", atlas.playlist_behind("pl-9") == {"playlist": None} and atlas.playlist_behind("") == {"playlist": None})
os.makedirs(os.path.join(TMP, "doctor"), exist_ok=True)
json.dump({"playlists": [{"key": "spotify-G", "since": "s"}]}, open(os.path.join(HOME, "nd-playlists.json"), "w"))
dfile = os.path.join(TMP, "doctor", "nd-playlists.json")
json.dump({"playlists": {"spotify-G": {"since": "s", "id": "pl-9"}, "old": {"since": "s"}}}, open(dfile, "w"))
g = atlas.playlist_behind("pl-9")["playlist"]
check("its songs in order: an id for each that is here, the rest by name", [x if isinstance(x, str) else x["title"] for x in g["songs"]]
      == ["nd1", "Avril 14th", "nd4", "Let It Happen", "Sudno"], g["songs"])
check("  with what is on the wishlist for each: the song, or its album", g["songs"][3]["want"]["id"] == "w1" and g["songs"][3]["want"]["hold"] is True
      and g["songs"][4]["want"]["id"] == "w2" and g["songs"][4]["want"]["kind"] == "song", g["songs"])
check("  an album that came without the song brings it no more", g["songs"][1]["want"] is None
      and [r["state"] for r in atlas.playlists_view("spotify-G")["items"]][:2] == ["have", "missing"], g["songs"][1])
check("  and what it is", (g["id"], g["name"], g["source"], g["hunting"]) == ("spotify-G", "Gaps", "Spotify", False), g)
json.dump({"playlists": {"spotify-G": {"since": "s", "id": "pl-9", "gone": "x"}}}, open(dfile, "w"))
check("one deleted in Navidrome: nothing", atlas.playlist_behind("pl-9") == {"playlist": None})
json.dump({"playlists": {"spotify-G": {"since": "s", "id": "pl-9"}}}, open(dfile, "w"))
json.dump({"playlists": []}, open(os.path.join(HOME, "nd-playlists.json"), "w"))
check("one that isn't kept filled any more: nothing", atlas.playlist_behind("pl-9") == {"playlist": None})
json.dump({"playlists": [{"key": "spotify-G", "since": "s"}]}, open(os.path.join(HOME, "nd-playlists.json"), "w"))
GAP_ANSWER = atlas.playlist_behind("pl-9")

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
check("GET /api/playlists?nd= answers with the one behind it", call("GET", "/api/playlists?nd=pl-9")[1]["playlist"]["name"] == "Gaps"
      and [type(x) for x in call("GET", "/api/playlists?nd=pl-9")[1]["playlist"]["songs"]] == [type(x) for x in GAP_ANSWER["playlist"]["songs"]]
      and call("GET", "/api/playlists?nd=nope") == (200, {"playlist": None}))
os.remove(os.path.join(HOME, "playlists", "gaps.json"))
os.remove(os.path.join(HOME, "nd-playlists.json"))
code, j = call("GET", "/api/playlists/am1")
check("GET /api/playlists/am1 has the songs", code == 200 and len(j["items"]) == 8, code)
code, j = call("GET", "/api/playlists/nope")
check("an unknown one: 404", code == 404)
code, j = call("POST", "/api/playlists", {"action": "wish", "id": "am1"})
check("POST wish adds them", code == 200 and j["added"] == 4, (code, j))
code, j2 = call("POST", "/api/playlists", {"action": "unwish", "ids": j.get("ids", [])})
check("POST unwish takes them back", code == 200 and j2["removed"] == 4 and atlas.load_wants() == [], (code, j2))

print("Deleting one that isn't imported (plhold1)")
before = open(os.path.join(HOME, "playlists", "apple.json")).read()
code, j = call("POST", "/api/playlists", {"action": "remove", "id": "am2"})
v = call("GET", "/api/playlists")[1]
check("POST remove takes it off the list", code == 200 and [p["id"] for p in v["playlists"]] == ["am1"], (code, j, v))
check("  and keeps it under removed, with its counts", [(p["id"], p["n"], p["have"]) for p in v["removed"]] == [("am2", 2, 2)], v["removed"])
check("  it can't be opened, wished for or imported", call("GET", "/api/playlists/am2")[0] == 404
      and call("POST", "/api/playlists", {"action": "wish", "id": "am2"})[0] == 400
      and call("POST", "/api/playlists", {"action": "import", "id": "am2"})[0] == 400 and "am2" not in atlas.ndpl_on())
check("  the file it came from is as it was", open(os.path.join(HOME, "playlists", "apple.json")).read() == before)
os.utime(os.path.join(HOME, "playlists", "apple.json"), (1, 1))
check("  a new import of the same file doesn't bring it back", [p["id"] for p in atlas.playlists_view()["playlists"]] == ["am1"])
check("  twice is fine", call("POST", "/api/playlists", {"action": "remove", "id": "am2"})[0] == 200)
code, j = call("POST", "/api/playlists", {"action": "restore", "id": "am2"})
v = call("GET", "/api/playlists")[1]
check("POST restore puts it back", code == 200 and [p["id"] for p in v["playlists"]] == ["am1", "am2"] and v["removed"] == [], v)
check("one that isn't there: 400", call("POST", "/api/playlists", {"action": "remove", "id": "nope"})[0] == 400)
atlas.ndpl_write(on="am2")
code, j = call("POST", "/api/playlists", {"action": "remove", "id": "am2"})
check("one that is imported: refused, and still there", code == 400 and "imported" in j["error"]
      and len(atlas.playlists_view()["playlists"]) == 2, (code, j))
atlas.ndpl_write(off="am2")

print("Several at once, and copies, for the desktop app (amtab1)")
wants = len(atlas.load_wants())
code, j = call("POST", "/api/playlists", {"action": "import", "ids": ["am2", "nope"]})
check("import with ids: kept for Navidrome, and nothing goes on the wishlist", code == 200 and j["ids"] == ["am2"] and list(atlas.ndpl_on()) == ["am2"]
      and len(atlas.load_wants()) == wants, (code, j))
check("  none of them there: 400", call("POST", "/api/playlists", {"action": "import", "ids": ["nope"]})[0] == 400)
code, j = call("POST", "/api/playlists", {"action": "remove", "ids": ["am1", "am2", "nope", "am1"]})
check("remove with ids: passes over the imported one, and says which went", code == 200 and j["ids"] == ["am1"]
      and [p["id"] for p in atlas.playlists_view()["playlists"]] == ["am2"], (code, j))
check("  one that is deleted can't be imported", call("POST", "/api/playlists", {"action": "import", "ids": ["am1"]})[0] == 400)
check("  again: none went", call("POST", "/api/playlists", {"action": "remove", "ids": ["am1"]})[1] == {"ok": True, "ids": []})
code, j = call("POST", "/api/playlists", {"action": "restore", "ids": ["am1", "nope"]})
check("restore with ids", code == 200 and [p["id"] for p in atlas.playlists_view()["playlists"]] == ["am1", "am2"], (code, j))
atlas.ndpl_write(off="am2")
turn = []
def copies(*lists, on=()):
    p = os.path.join(HOME, "playlists", "copies.json")
    json.dump({"source": "Apple Music", "playlists": [{"id": i, "name": name, "modified": when, "items": [{"artist": "A", "title": t} for t in songs]}
                                                       for i, name, when, songs in lists]}, open(p, "w"))
    turn.append(1)
    os.utime(p, (len(turn), len(turn)))          # two in one tick of the clock would pass for the same file
    for i in on:
        atlas.ndpl_write(on=i)
    got = {p["id"]: p["within"] for p in atlas.playlists_view()["playlists"] if p["within"]}
    for i in on:
        atlas.ndpl_write(off=i)
    os.remove(p)
    return got
got = copies(("c1", "Mix", "2024-01-01", "ab"), ("c2", "mix ", "2024-02-01", "abc"), ("c3", "Mix", "2024-03-01", "abcd"), ("c4", "Mix", "2024-04-01", "xy"), ("c5", "Other", "2024-04-01", "ab"))
check("an older one is inside the newest by its name, not in another name's", got == {"c1": "c3", "c2": "c3"}, got)
same = [("c1", "Mix", "2024-01-01", "ab"), ("c2", "Mix", "2024-02-01", "ab"), ("c3", "Mix", "2024-02-01", "")]
check("of two the same the last changed stands, and an empty one is no copy", copies(*same) == {"c1": "c2"}, copies(*same))
check("  or the imported one", copies(*same, on=["c1"]) == {"c2": "c1"})
idx = json.load(open(os.path.join(HOME, "match.json")))
json.dump(dict(idx, nd={"t1": "nd-1", "t3": "nd-3"}), open(os.path.join(HOME, "match.json"), "w"))
os.utime(os.path.join(HOME, "match.json"), (5, 5))
check("its covers as songs of Navidrome's", atlas.playlists_view()["playlists"][0]["faces"] == ["nd-1", "nd-3"], atlas.playlists_view()["playlists"][0])
json.dump(idx, open(os.path.join(HOME, "match.json"), "w"))
os.utime(os.path.join(HOME, "match.json"), (6, 6))

print("A playlist's own cover (plcovers1)")
check("no cover file: no art, so the page draws its albums' covers", atlas.playlists_view()["playlists"][0]["art"] is None)
os.makedirs(atlas.PL_COVER_DIR)
JPG = b"\xff\xd8\xff\xe0" + b"x" * 100
with open(os.path.join(atlas.PL_COVER_DIR, "am1.jpg"), "wb") as f:
    f.write(JPG)
open(os.path.join(atlas.PL_COVER_DIR, "am2.jpg"), "wb").close()
v = {p["id"]: p for p in atlas.playlists_view()["playlists"]}
check("with one: its address, changed with the file", (v["am1"]["art"] or "").startswith("plcovers/am1.jpg?v="), v["am1"]["art"])
check("an empty file isn't a cover", v["am2"]["art"] is None, v["am2"]["art"])
check("the one playlist's page has it too", atlas.playlists_view("am1")["art"] == v["am1"]["art"])
check("an ID that can't be a file name: none", atlas.playlist_art("../x") is None and atlas.playlist_art("a/b") is None)


def raw(path):
    c = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
    c.request("GET", path, headers={"Host": "127.0.0.1:%d" % port})
    r = c.getresponse()
    return r.status, r.getheader("Content-Type"), r.read()


code, ctype, body = raw("/" + v["am1"]["art"])
check("GET plcovers/am1.jpg: the picture", code == 200 and ctype == "image/jpeg" and body == JPG, (code, ctype))
code, ctype, body = raw("/atlas/" + v["am1"]["art"])
check("  under /atlas/ too", code == 200 and body == JPG, code)
for bad in ("/plcovers/nope.jpg", "/plcovers/..%2Fapple.json", "/plcovers/../apple.json", "/plcovers/apple.json", "/plcovers/"):
    code, ctype, body = raw(bad)
    check("  %s: 404, nothing else handed out" % bad, code == 404 and b"Rock" not in body, code)
srv.shutdown()

print("tools/apple_covers.py, with a made-up Apple")
spec2 = importlib.util.spec_from_file_location("apple_covers", os.path.join(ROOT, "tools", "apple_covers.py"))
ac = importlib.util.module_from_spec(spec2)
spec2.loader.exec_module(ac)
EXP = os.path.join(TMP, "export", "Apple Music Library Playlists.json")
os.makedirs(EXP)
json.dump([{"Container Identifier": 2, "Title": "Mine", "Public Playlist Identifier": "pl.u-a"},
           {"Container Identifier": 3, "Title": "Grid", "Public Playlist Identifier": "pl.u-b"},
           {"Container Identifier": 4, "Title": "Private"},
           {"Container Identifier": 5, "Title": "Elsewhere", "Public Playlist Identifier": "pl.u-c"},
           {"Container Identifier": 6, "Title": "Gone", "Public Playlist Identifier": "pl.u-d"},
           {"Container Identifier": 7, "Title": "Not a JPEG", "Public Playlist Identifier": "pl.u-e"}],
          open(os.path.join(EXP, "Apple Music Library Playlists.json"), "w"))
ART = {"pl.u-a": {"url": "https://is1-ssl.mzstatic.com/image/thumb/x/{w}x{h}bb.jpg", "width": 2400, "height": 2400},
       "pl.u-c": {"url": "https://evil.example/{w}x{h}bb.jpg", "width": 2400, "height": 2400},
       "pl.u-e": {"url": "https://is1-ssl.mzstatic.com/image/thumb/e/{w}x{h}bb.jpg", "width": 500, "height": 400}}


class FakeApple:
    asked = []

    def ask(self, path):
        self.asked.append(path)
        pid = path.rsplit("/", 1)[1]
        if pid == "pl.u-d":
            return None
        return {"data": [{"attributes": {"name": pid, "artwork": ART.get(pid)}}]}


fetched = []


def fake_get(url, headers=None, timeout=60):
    fetched.append(url)
    if "/x/" in url and fetched.count(url) == 1:
        raise OSError("refused for a moment")
    return JPG if "/x/" in url else b"<html>"


OUT = os.path.join(TMP, "covers-out")
rep = {r["id"]: r for r in ac.main([os.path.dirname(EXP), "--out", OUT], apple=FakeApple(), get=fake_get, pause=0)}
check("a shared playlist with a cover: saved as am<ID>.jpg", rep["am2"]["got"] == "cover"
      and open(os.path.join(OUT, "am2.jpg"), "rb").read() == JPG, rep["am2"])
check("  asked at 800 pixels, as a JPEG, and again when Apple refused once", fetched[:2] == [fetched[0]] * 2
      and fetched[0].endswith("/800x800bb.jpg"), fetched)
check("  a small cover isn't asked bigger than it is", any(u.endswith("/500x500bb.jpg") for u in fetched), fetched)
check("shared, no cover of its own", rep["am3"]["got"] == "no cover of its own")
check("never shared: Apple isn't asked", rep["am4"]["got"] == "never shared" and not any("None" in a for a in FakeApple.asked))
check("an image anywhere but Apple's servers is never fetched", rep["am5"]["got"] == "no cover of its own"
      and not any("evil" in u for u in fetched), rep["am5"])
check("Apple doesn't know it", rep["am6"]["got"].startswith("Apple doesn't know"))
check("an answer that isn't a JPEG isn't kept", rep["am7"]["got"] == "Apple's answer wasn't a JPEG"
      and not os.path.exists(os.path.join(OUT, "am7.jpg")), rep["am7"])
check("only the public IDs go to Apple", sorted(FakeApple.asked) == ["/v1/catalog/us/playlists/pl.u-%s" % x for x in "abcde"],
      FakeApple.asked)
check("the report is written", len(json.load(open(os.path.join(OUT, "covers-report.json")))) == 6)

shutil.rmtree(TMP, ignore_errors=True)
print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)

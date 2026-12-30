"""The quick add page and the match for what was added as is (quickadd1, Joey Dec 18): /atlas/add, typed_loop's
MusicBrainz lookups, and the wishlist's match / unmatch / nomatch actions.

  python3 tests/test_quickadd.py

A fake MusicBrainz on 127.0.0.1 answers recording and release-group searches. Nothing here reaches the internet.
Standard library only.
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
import urllib.parse

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TMP = tempfile.mkdtemp(prefix="atlas-quickadd-test-")
HOME = os.path.join(TMP, "atlas")
os.makedirs(os.path.join(HOME, "app6", "js"))
R = lambda i: "%08x-2222-4222-8222-%012x" % (i, i)
G = lambda i: "%08x-3333-4333-8333-%012x" % (i, i)
SABRINA, OTHER, KNOWN = "aaaaaaaa-0000-4000-8000-000000000001", "aaaaaaaa-0000-4000-8000-000000000002", "aaaaaaaa-0000-4000-8000-000000000003"


def rec(i, title, artist, aid, year, album=None, dis="", score=100, feat=None, on=1):
    credit = [{"name": artist, "joinphrase": " feat. " if feat else "", "artist": {"id": aid, "name": artist}}]
    if feat:
        credit.append({"name": feat, "joinphrase": "", "artist": {"id": OTHER, "name": feat}})
    r = {"id": R(i), "title": title, "score": score, "artist-credit": credit, "first-release-date": "%s-05-01" % year if year else ""}
    if dis:
        r["disambiguation"] = dis
    if album:
        r["releases"] = [{"id": G(i), "title": album, "status": "Official", "date": "%s-05-01" % year,
                          "release-group": {"id": G(i), "primary-type": "Single"}}] * on
    return r


RECORDINGS = [
    rec(9, "Espresso (espressooooo version)", "Sabrina Carpenter", SABRINA, "2024", album="Espresso EP"),
    rec(1, "Espresso", "Sabrina Carpenter", SABRINA, "2024", album="Espresso", dis="explicit", on=12),   # the original
    rec(2, "Espresso", "Sabrina Carpenter", SABRINA, "2024", album="Short n' Sweet", dis="live, 2024-10-01"),
    rec(3, "Espresso (Remix)", "Sabrina Carpenter", SABRINA, "2024", album="Espresso Remixes"),
    rec(4, "Espresso Macchiato", "Tommy Cash", OTHER, "2025", album="Espresso Macchiato"),
    rec(5, "Espresso", "Some Café Band", OTHER, "1998", album="Coffee", score=90),
    rec(10, "Espresso", "Sabrina Carpenter", SABRINA, "2024", album="Short n' Sweet", dis="Dolby Atmos mix", on=20),
    rec(6, "Espresso", "Old Friend", KNOWN, "2010", album="Morning", score=80),
    rec(7, "Espresso (live)", "Sabrina Carpenter", SABRINA, "2024", album="Live"),
    rec(8, "Run", "Joji", KNOWN, "2020", album="Run", feat="Someone"),
]
RGS = [{"id": G(50), "title": "Short n' Sweet", "primary-type": "Album", "first-release-date": "2024-08-23",
        "artist-credit": [{"name": "Sabrina Carpenter", "artist": {"id": SABRINA, "name": "Sabrina Carpenter"}}], "score": 100}]
SEEN, FAIL = [], {"hard": 0}


class FakeMB(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        u = urllib.parse.urlsplit(self.path)
        q = urllib.parse.parse_qs(u.query)
        SEEN.append((u.path, q.get("query", [""])[0], self.headers.get("User-Agent", ""), q.get("limit", [""])[0]))
        if FAIL["hard"]:
            FAIL["hard"] -= 1
            return self.answer(400, {"error": "bad query"})
        words = set(re.findall(r"[a-z]+", q.get("query", [""])[0].lower()))
        hit = lambda name: bool(set(re.findall(r"[a-z]+", name.lower())) & words)
        if u.path == "/ws/2/recording":
            rs = [r for r in RECORDINGS if hit(r["title"]) or hit(r["artist-credit"][0]["name"])]
            return self.answer(200, {"count": len(rs), "recordings": rs})
        if u.path == "/ws/2/release-group":
            gs = [g for g in RGS if hit(g["title"]) or hit(g["artist-credit"][0]["name"])]
            return self.answer(200, {"count": len(gs), "release-groups": gs})
        self.answer(404, {"error": "unexpected"})

    def answer(self, code, body):
        raw = json.dumps(body).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

    def log_message(self, *a):
        pass


mb = http.server.ThreadingHTTPServer(("127.0.0.1", 0), FakeMB)
threading.Thread(target=mb.serve_forever, daemon=True).start()
os.environ.update(ATLAS_HOME=HOME, ATLAS_MB_URL="http://127.0.0.1:%d/ws/2" % mb.server_address[1])
spec = importlib.util.spec_from_file_location("atlas", os.path.join(ROOT, "server", "atlas.py"))
atlas = importlib.util.module_from_spec(spec)
try:
    spec.loader.exec_module(atlas)
except SyntaxError as e:
    print("  skipped: server/atlas.py needs a newer Python than %d.%d (%s)" % (sys.version_info[0], sys.version_info[1], e))
    sys.exit(0)
atlas.log = lambda *a: None
atlas.mb_gate = lambda: None
atlas.time.sleep = lambda s: None       # mb_lookup's wait before asking again

PASSED, FAILED = [], []


def check(name, cond, detail=""):
    (PASSED if cond else FAILED).append(name)
    print("  %s %s%s" % ("ok  " if cond else "FAIL", name, "" if cond else "  " + str(detail)))


# the library: one artist Joey has (KNOWN); the wishlist starts empty
json.dump({"albums": [["a1", "Morning", "Old Friend", KNOWN]], "tracks": [], "artists": []}, open(os.path.join(HOME, "lib.json"), "w"))
json.dump({"items": []}, open(os.path.join(HOME, "wants.json"), "w"))

print("What was typed")
W = lambda artist, title, kind="song": {"kind": kind, "artist": artist, "title": title}
check("Artist - Song is two sides", atlas.typed_parts(W("Sabrina Carpenter", "Espresso"))[0] == [["sabrina", "carpenter"], ["espresso"]])
check("  a song alone (Unknown artist) is one", atlas.typed_parts(W("Unknown artist", "Espresso"))[0] == [["espresso"]])
check("  so is \"Song by Artist\"", atlas.typed_parts(W("Unknown artist", "Espresso by Sabrina Carpenter"))[0] == [["espresso"], ["sabrina", "carpenter"]])
sc = lambda title, artist, typed: atlas.typed_score({"title": title, "artist": artist}, *atlas.typed_parts(typed))
check("the song by the artist typed scores highest", sc("Espresso", "Sabrina Carpenter", W("Sabrina Carpenter", "Espresso")) == 3)
check("  TikTok's way round (Song - Artist) too", sc("Espresso", "Sabrina Carpenter", W("Espresso", "Sabrina Carpenter")) == 3)
check("  a lead artist with a feat. counts", sc("Run", "Joji feat. Someone", W("Joji", "Run")) == 3)
check("  accents and & don't matter", sc("Café Lights", "Beyoncé & Jay-Z", W("Beyonce and Jay Z", "Cafe Lights")) == 3)
check("a remix, a live take, a slowed edit aren't the song", sc("Espresso (Remix)", "Sabrina Carpenter", W("Sabrina Carpenter", "Espresso")) == 0
      and sc("Espresso (live)", "Sabrina Carpenter", W("Sabrina Carpenter", "Espresso")) == 0
      and sc("Espresso (sped up)", "Sabrina Carpenter", W("Sabrina Carpenter", "Espresso")) == 0)
check("  unless that's what was typed", sc("Espresso (Remix)", "Sabrina Carpenter", W("Sabrina Carpenter", "Espresso Remix")) > 0)
check("a longer title isn't the song", sc("Espresso Macchiato", "Tommy Cash", W("Sabrina Carpenter", "Espresso")) == 0)
check("  nor the song by someone else when an artist was typed", sc("Espresso", "Some Café Band", W("Sabrina Carpenter", "Espresso")) == 0)
check("a song alone fits any song of that name", sc("Espresso", "Some Café Band", W("Unknown artist", "Espresso")) == 1)

print("Asking MusicBrainz")
opts = atlas.typed_options(W("Sabrina Carpenter", "Espresso"))
check("one search, for the recording", len(SEEN) == 1 and SEEN[0][0] == "/ws/2/recording", SEEN)
check("  both ways round in the query", "recording:(espresso) AND artist:(sabrina carpenter)" in SEEN[-1][1]
      and "recording:(sabrina carpenter) AND artist:(espresso)" in SEEN[-1][1], SEEN[-1][1])
check("  with Atlas's own User-Agent", SEEN[-1][2].startswith("AtlasMusicCompanion/"), SEEN[-1][2])
check("the plain recording, not the live one, the remix or a version (even when MusicBrainz lists that first)", [o["mbid"] for o in opts] == [R(1)], opts)
check("  with its single, year and release group", opts and opts[0]["album"] == "Espresso" and opts[0]["year"] == "2024" and opts[0]["rg"] == G(1), opts)
opts = atlas.typed_options(W("Unknown artist", "Espresso"))
check("a song alone is looked for by its title only, 100 at a time (not every artist called Espresso)",
      SEEN[-1][1] == "recording:(espresso)" and SEEN[-1][3] == "100", SEEN[-1][1:])
check("a song alone: up to three, one per artist", len(opts) == 3 and len({o["artist"] for o in opts}) == 3, [(o["artist"], o["title"]) for o in opts])
check("  someone in the library first", opts[0]["artist"] == "Old Friend" and opts[0]["known"], opts[0])
check("  then the one on the most releases (the original, not an earlier song of the same name)", [o["artist"] for o in opts[1:]] == ["Sabrina Carpenter", "Some Café Band"], [o["artist"] for o in opts])
check("  a mix MusicBrainz labels as one isn't picked, a label like \"explicit\" doesn't count against one", opts[1]["mbid"] == R(1), opts[1])
check("an album typed as is asks for release groups", atlas.typed_options(W("Sabrina Carpenter", "Short n' Sweet", "album"))[0]["mbid"] == G(50)
      and SEEN[-1][0] == "/ws/2/release-group")
check("nothing that fits: no options", atlas.typed_options(W("Nobody", "Nothing Here")) == [])
check("the page's own search reads \"Song - Artist\" both ways round too", atlas.mb_two_fields("Espresso - Sabrina Carpenter", "recording")
      == "(recording:(sabrina carpenter) AND artist:(espresso)) OR (recording:(espresso) AND artist:(sabrina carpenter))", atlas.mb_two_fields("Espresso - Sabrina Carpenter", "recording"))
check("  and an album's", atlas.mb_two_fields("BRAT - Charli xcx", "releasegroup") == "(releasegroup:(charli xcx) AND artist:(brat)) OR (releasegroup:(brat) AND artist:(charli xcx))", atlas.mb_two_fields("BRAT - Charli xcx", "releasegroup"))
check("  a search kept from before it isn't used", '"2|" + (norm if kind == "album"' in open(os.path.join(ROOT, "server", "atlas.py"), encoding="utf-8").read())
rel = lambda title, kind, date, sec=None: {"title": title, "status": "Official", "date": date, "release-group": {"primary-type": kind, "secondary-types": sec}}
check("the album a song is from: its single before a compilation dated only by its year", atlas.pick_release([
    rel("Bravo: The Hits 2024", "Album", "2024", ["Compilation"]), rel("Good Luck, Babe!", "Single", "2024-06-28")])["title"] == "Good Luck, Babe!")
check("  its own album before its single, the earliest of two", atlas.pick_release([rel("Single", "Single", "2024-04-01"), rel("Album", "Album", "2024-08-23"),
    rel("Album (deluxe)", "Album", "2025-02-14")])["title"] == "Album")

print("Adding as is")
srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), atlas.Handler)
threading.Thread(target=srv.serve_forever, daemon=True).start()
port = srv.server_address[1]


def call(method, path, body=None, origin=True):
    c = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
    h = {"Content-Type": "application/json", "Host": "127.0.0.1:%d" % port}
    if origin:
        h["Origin"] = "http://127.0.0.1:%d" % port
    c.request(method, path, body=json.dumps(body) if body is not None else None, headers=h)
    r = c.getresponse()
    raw = r.read()
    try:
        return r.status, json.loads(raw or b"{}"), dict(r.getheaders())
    except ValueError:
        return r.status, raw.decode("utf-8", "replace"), dict(r.getheaders())


atlas.TYPED_KICK.clear()
code, j, _ = call("POST", "/api/wants", {"action": "add", "kind": "song", "artist": "Espresso", "title": "Sabrina Carpenter", "typed": True,
                                         "note": "Added as typed", "source": "quickadd", "link": "https://www.tiktok.com/t/ZT9abc/"})
w1 = j.get("item", {})
check("a song added as is from the quick add page", code == 200 and w1.get("typed") is True and w1.get("source") == "quickadd", (code, j))
check("  keeps the TikTok link it came with", w1.get("link") == "https://www.tiktok.com/t/ZT9abc/", w1)
check("  and wakes the matcher", atlas.TYPED_KICK.is_set())
code, j, _ = call("POST", "/api/wants", {"action": "add", "kind": "song", "artist": "X", "title": "Y", "typed": True,
                                         "mbid": R(99), "link": "javascript:alert(1)"})
check("one with a MusicBrainz ID isn't typed, and a link that isn't http(s) is dropped", code == 200 and "typed" not in j["item"] and "link" not in j["item"], j)
call("POST", "/api/wants", {"action": "remove", "id": j["item"]["id"]})
old = {"id": "old1", "kind": "song", "artist": "Unknown artist", "title": "Espresso", "note": "Added as typed", "source": "manual",
       "added": "2026-12-01T00:00:00Z", "status": "wanted"}
rep = {"id": "rep1", "kind": "album", "artist": "A", "title": "B", "why": "replace", "note": "Added as typed", "added": "2026-12-01T00:00:00Z", "status": "wanted"}
none = {"id": "none1", "kind": "song", "artist": "Nobody", "title": "Nothing Here", "typed": True, "added": "2026-12-01T00:00:00Z", "status": "wanted"}
items = atlas.load_wants()
atlas.save_wants(items + [old, rep, none])
check("one added as typed before quickadd1 (the note) counts", atlas.want_typed(old) and not atlas.want_typed(rep))

print("The matcher")
n = atlas.typed_pass(1000)
by = {w["id"]: w for w in atlas.load_wants()}
check("looks up each typed item once", n == 3, n)
check("  keeps the match on the item", [o["mbid"] for o in by[w1["id"]]["match"]["options"]] == [R(1)], by[w1["id"]].get("match"))
check("  the old one gets its three options", len(by["old1"]["match"]["options"]) == 3, by["old1"].get("match"))
check("  nothing that fits says so", by["none1"]["match"] == {"at": 1000, "none": True}, by["none1"].get("match"))
check("  a clean copy from Doctor is left alone", "match" not in by["rep1"])
check("  nothing else about the items changes", by[w1["id"]]["artist"] == "Espresso" and by[w1["id"]]["title"] == "Sabrina Carpenter" and not by[w1["id"]].get("mbid"))
check("asked again: nothing is due", atlas.typed_pass(2000) == 0)
check("  nothing that fits is asked again a week later", atlas.typed_due(by["none1"], 1000 + 7 * 86400) and not atlas.typed_due(by["none1"], 1000 + 86400))
check("  options and \"none of these\" never are", not atlas.typed_due(by["old1"], 10 ** 10) and not atlas.typed_due({"typed": True, "kind": "song", "match": {"no": True}}, 10 ** 10))
FAIL["hard"] = 3
items = atlas.load_wants()
for w in items:
    if w["id"] == "none1":
        w.pop("match")
atlas.save_wants(items)
atlas.typed_pass(5000)
e = next(w for w in atlas.load_wants() if w["id"] == "none1")["match"]
check("MusicBrainz not answering is kept as an error, asked again ten minutes later", e.get("error") and atlas.typed_due({"typed": True, "kind": "song", "match": e}, 5000 + 601)
      and not atlas.typed_due({"typed": True, "kind": "song", "match": e}, 5000 + 60), e)
FAIL["hard"] = 0

real = atlas.typed_options
atlas.typed_options = lambda w: (rename(), real(w))[1]


def rename():
    items = atlas.load_wants()
    for w in items:
        if w["id"] == "none1":
            w["title"] = "Something Else"
    atlas.save_wants(items)


items = atlas.load_wants()
for w in items:
    if w["id"] == "none1":
        w.pop("match")
atlas.save_wants(items)
atlas.typed_pass(9000)
atlas.typed_options = real
check("an item renamed while MusicBrainz was asked keeps no stale match", "match" not in next(w for w in atlas.load_wants() if w["id"] == "none1"))

print("Through the API")
code, j, _ = call("GET", "/api/wants")
v = {w["id"]: w for w in j["items"]}
check("GET /api/wants carries the matches", v[w1["id"]]["match"]["options"][0]["mbid"] == R(1) and "dc" not in v[w1["id"]])
code, j, _ = call("POST", "/api/wants", {"action": "match", "id": w1["id"], "mbid": R(5)})
check("a match that wasn't suggested is refused", code == 400 and "suggested" in j.get("error", ""), (code, j))
# the item had gone to deepcrate under the typed name, and a download was working on it
items = atlas.load_wants()
for w in items:
    if w["id"] == w1["id"]:
        w["dc"] = {"id": "dc-entry-1", "sent": "2026-12-18T00:00:00Z"}
atlas.save_wants(items)
atlas.DC["states"][w1["id"]] = {"state": "searching", "task": "task-1"}
atlas.DC_KICK.clear()
code, j, _ = call("POST", "/api/wants", {"action": "match", "id": w1["id"], "mbid": R(1)})
m = next(w for w in atlas.load_wants() if w["id"] == w1["id"])
check("Use this: the item takes MusicBrainz's title, artist, ID, single and year", code == 200 and m["artist"] == "Sabrina Carpenter"
      and m["title"] == "Espresso" and m["mbid"] == R(1) and m["album"] == "Espresso" and m["year"] == "2024", (code, m))
check("  says so, isn't typed any more, keeps its link", m["note"] == "Matched on MusicBrainz" and "typed" not in m and m.get("link") and m["match"]["chosen"] == R(1), m)
check("  the answer is the item, without deepcrate's bookkeeping", j.get("ok") and j["item"]["title"] == "Espresso" and "dc" not in j["item"], j)
check("deepcrate's entry under the typed name goes, with the download working on it", "dc" not in m and "dc-entry-1" in atlas.DC_DELETE
      and "task-1" in atlas.DC_STOP and atlas.DC_KICK.is_set())
code, j, _ = call("POST", "/api/wants", {"action": "unmatch", "id": w1["id"]})
u = next(w for w in atlas.load_wants() if w["id"] == w1["id"])
check("Undo puts the typed words back", code == 200 and u["artist"] == "Espresso" and u["title"] == "Sabrina Carpenter" and u["typed"]
      and not u.get("mbid") and not u.get("album") and u["note"] == "Added as typed" and "was" not in u, u)
check("  and the matches are still there to pick from", u["match"]["options"][0]["mbid"] == R(1) and "chosen" not in u["match"])
code, j, _ = call("POST", "/api/wants", {"action": "unmatch", "id": w1["id"]})
check("  nothing to undo twice", code == 400)
code, j, _ = call("POST", "/api/wants", {"action": "nomatch", "id": "old1"})
o = next(w for w in atlas.load_wants() if w["id"] == "old1")
check("None of these: kept as typed, no more suggestions", code == 200 and o["match"].get("no") and not atlas.typed_due(o, 10 ** 10) and o["title"] == "Espresso", o)
# the same song already on the list (added from MusicBrainz): using the match folds the typed one into it
call("POST", "/api/wants", {"action": "add", "kind": "song", "artist": "Sabrina Carpenter", "title": "Espresso", "mbid": R(1), "source": "musicbrainz"})
code, j, _ = call("POST", "/api/wants", {"action": "match", "id": w1["id"], "mbid": R(1)})
ids = [w["id"] for w in atlas.load_wants()]
check("a match for a song that's on the list already keeps that one", code == 200 and j.get("merged") and j["merged"] in ids and w1["id"] not in ids, (code, j))
code, j, _ = call("POST", "/api/wants", {"action": "match", "id": "nope", "mbid": R(1)})
check("an id that isn't on the list: 400", code == 400)
code, j, _ = call("POST", "/api/wants", {"action": "match", "id": "rep1", "mbid": R(1)}, origin=False)
check("  nor one that wasn't added as typed", code == 400)
c = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
c.request("POST", "/api/wants", body=json.dumps({"action": "nomatch", "id": "none1"}),
          headers={"Content-Type": "application/json", "Origin": "http://evil.example", "Host": "127.0.0.1:%d" % port})
check("a POST from another site is refused", c.getresponse().status == 403)

print("A whole list (listin1)")
json.dump({"albums": {"a1": ["Morning (Deluxe Edition)", "Old Friend"]}}, open(atlas.MATCH_FILE, "w"))
asked = len(SEEN)
before = atlas.load_wants()
WORDS = "\ufeff1. Radiohead - Kid A (2000)\n- Old Friend \u2013 Morning\n\n* Beatles, The \u2014 Abbey Road [2LP] $24.99\n" \
        "Radiohead - KID A\nCan\tTago Mago\njust some words\nGodspeed You! Black Emperor - F# A# \u221e\nBlink-182 - Enema of the State, 19,99 \u20ac\n" \
        "[x] Low - Double Negative (Vinyl) (2018)\n - Nobody\n10,000 Maniacs - In My Tribe\n7 Year Bitch - Viva Zapata!"
code, j, _ = call("POST", "/api/wants", {"action": "read", "text": WORDS})
rows = [(r["artist"], r["title"], r["year"]) for r in j.get("rows", [])]
check("each line is an artist and an album, without number, year, price and what it is pressed on", code == 200 and rows == [
    ("Radiohead", "Kid A", "2000"), ("Old Friend", "Morning", ""), ("The Beatles", "Abbey Road", ""), ("Can", "Tago Mago", ""),
    ("Godspeed You! Black Emperor", "F# A# \u221e", ""), ("Blink-182", "Enema of the State", ""), ("Low", "Double Negative", "2018"),
    ("10,000 Maniacs", "In My Tribe", ""), ("7 Year Bitch", "Viva Zapata!", "")], rows)
check("  one that came twice is there once, and what has no artist and album is named", j["twice"] == 1 and j["unclear"] == ["just some words", "- Nobody"], (j["twice"], j["unclear"]))
check("  what is in the library is marked, whatever its edition", [r["title"] for r in j["rows"] if r["owned"]] == ["Morning"])
check("  reading it keeps nothing and asks nobody", atlas.load_wants() == before and len(SEEN) == asked)
code, j, _ = call("POST", "/api/wants", {"action": "read", "text": 'Catalog#,Artist,Title,Label,Released\nXL 1,"Tyler, The Creator",Igor,Columbia,2019\nSP 2,Nirvana (2),Bleach,Sub Pop,1989\n,,,,\n'})
check("a table with names on top is read by its columns (Discogs)", [(r["artist"], r["title"], r["year"]) for r in j["rows"]] == [("Tyler, The Creator", "Igor", "2019"), ("Nirvana", "Bleach", "1989")], j)
code, j, _ = call("POST", "/api/wants", {"action": "read", "text": "\n".join("Artist %d - Album %d" % (i, i) for i in range(620))})
check("500 are the most, and it says how many more there are", len(j["rows"]) == 500 and j["over"] == 120)
code, j, _ = call("POST", "/api/wants", {"action": "read", "text": ""})
check("nothing in it is an empty list, not an error", code == 200 and j["rows"] == [] and j["unclear"] == [])
atlas.TYPED_KICK.clear()
code, j, _ = call("POST", "/api/wants", {"action": "list", "hold": True, "items": [{"artist": "Radiohead", "title": "Kid A", "year": "2000"}, {"artist": "Can", "title": "Tago Mago"}, {"artist": "", "title": "x"}]})
new = [w for w in atlas.load_wants() if w["id"] in j.get("added", [])]
check("what is left ticked goes on the wishlist, his to find when he says so", code == 200 and [(w["title"], w["kind"], w["source"], w.get("hold")) for w in new]
      == [("Kid A", "album", "list", True), ("Tago Mago", "album", "list", True)], j)
check("  and Atlas looks for each on MusicBrainz", all(atlas.want_typed(w) for w in new) and atlas.TYPED_KICK.is_set())
code, j2, _ = call("POST", "/api/wants", {"action": "read", "text": "Can - Tago Mago"})
check("  the next list says that it is on the wishlist", bool(j2["rows"][0]["wanted"]) and not j2["rows"][0]["owned"])
code, j2, _ = call("POST", "/api/wants", {"action": "list", "items": [{"artist": "Can", "title": "Tago Mago"}]})
check("  one that is there already is left as it is", j2["added"] == [] and j2["already"] == 1)
code, j2, _ = call("POST", "/api/wants", {"action": "remove", "ids": j["added"]})
check("  Undo takes them off again", j2.get("removed") == 2 and len(atlas.load_wants()) == len(before), j2)
code, j2, _ = call("POST", "/api/wants", {"action": "list", "items": []})
check("  an empty one is refused", code == 400)

print("The page")
open(os.path.join(HOME, "app6", "add.html"), "w").write("<!DOCTYPE html><title>Quick add</title>")
open(os.path.join(HOME, "app6", "index.html"), "w").write("<!DOCTYPE html><title>Atlas</title>")
code, body, h = call("GET", "/atlas/add?q=https%3A%2F%2Fwww.tiktok.com%2Ft%2FZT9abc%2F")
check("/atlas/add is the quick add page, with whatever ?q= it's given", code == 200 and "Quick add" in body and h.get("Cache-Control") == "no-cache", (code, body[:80]))
code, body, h = call("GET", "/atlas/add/?q=x")
check("  /atlas/add/ goes to /atlas/add, keeping ?q=", code == 301 and h.get("Location") == "/atlas/add?q=x", (code, h.get("Location")))
code, body, h = call("GET", "/atlas/")
check("  the home is still the home", code == 200 and "<title>Atlas</title>" in body)

print("The app")
read = lambda *p: open(os.path.join(ROOT, *p), encoding="utf-8").read()
page, add_js, build, core = read("app", "add.html"), read("app", "js", "add.js"), read("tools", "build.py"), read("app", "js", "core.js")
check("the page loads only its own script and Atlas's stylesheet", re.findall(r'<script src="([^"]+)"', page) == ["js/add.js"]
      and re.findall(r'<link rel="stylesheet" href="([^"]+)"', page) == ["css/atlas.css"])
check("  nothing from the internet", not re.search(r'(src|href)="https?://', page) and not re.search(r"fetch\(['`]https?:", add_js))
check("  and it talks only to Atlas's own API", sorted(set(re.findall(r"getJSON\(['`](api/[a-z/]+)", add_js))) == ["api/mb/search", "api/wants"],
      re.findall(r"getJSON\(['`](api/[a-z/]+)", add_js))
check("a busy MusicBrainz is asked again by the page itself, three times", "[429, 502, 503].includes(e.status) && again < 3" in add_js
      and "search(true, again + 1)" in add_js)
check("the build ships it with the NAS app, versioned", "'add.html'" in build and "add.js?v={VERSION}" in build)
menu = re.search(r"const PAGES = \[(.*?)\n  \];", core, re.S)
check("it isn't in the tile menu", menu and "['wishlist'" in menu.group(1) and "add" not in re.findall(r"\['(\w+)'", menu.group(1)),
      menu and re.findall(r"\['(\w+)'", menu.group(1)))
check("it shares the wishlist's 'added as typed' rule with the server", "w.typed || w.note === 'Added as typed'" in add_js
      and "w.typed || w.note === 'Added as typed'" in read("app", "js", "doctor.js"))
check("the main quick add marks what it adds as is", read("app", "js", "wish.js").count("typed: typed || ''") == 2)
check("the Wishlist page shows the matches with one press to use one", "data-w=\"match\"" in read("app", "js", "pages.js")
      and "A.want.match(id, b.dataset.mbid)" in read("app", "js", "pages.js"))
src = read("server", "atlas.py")
check("the matcher starts with the server", "threading.Thread(target=typed_loop, daemon=True).start()" in src)

shutil.rmtree(TMP, ignore_errors=True)
print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)

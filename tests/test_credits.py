"""Who made each song (credits1): what a build keeps of the credits for the desktop app (server/atlas.py: credits_rows,
credits_build, GET /api/credits), from a made-up library and a made-up MusicBrainz page. And the people Apple Music names
for the songs MusicBrainz doesn't (credits2): server/atlas_credits.py against a pretend Apple Music.

  python3 tests/test_credits.py

Standard library only.
"""
import base64
import gzip
import http.client
import importlib.util
import json
import os
import shutil
import sys
import tempfile
import threading
import urllib.error
from collections import Counter

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TMP = tempfile.mkdtemp(prefix="atlas-credits-test-")
HOME = os.path.join(TMP, "atlas")
os.makedirs(os.path.join(HOME, "app6"))
os.environ.update(ATLAS_HOME=HOME, ATLAS_DOCTOR_DIR=os.path.join(TMP, "doctor"), ATLAS_TMP=os.path.join(TMP, "tmp"),
                  ATLAS_ND_DB=os.path.join(TMP, "navidrome.db"), ATLAS_MUSIC_ROOT="/music/library")
spec = importlib.util.spec_from_file_location("atlas", os.path.join(ROOT, "server", "atlas.py"))
atlas = importlib.util.module_from_spec(spec)
try:
    spec.loader.exec_module(atlas)
except SyntaxError as e:
    print("  skipped: server/atlas.py needs a newer Python than %d.%d (%s)" % (sys.version_info[0], sys.version_info[1], e))
    sys.exit(0)
LOG = []
atlas.log = lambda *a: LOG.append(" ".join(str(x) for x in a))
PASSED, FAILED = [], []


def check(name, cond, detail=""):
    (PASSED if cond else FAILED).append(name)
    print("  %s %s%s" % ("ok  " if cond else "FAIL", name, "" if cond else "  " + str(detail)))


uid = lambda n: "%08d-0000-4000-8000-000000000000" % n
HOUSES, VALE, LIND, KIT, NOVA = uid(1), uid(2), uid(3), uid(4), "x0123456789"
rel = lambda kind, who, name, *attributes: {"target-type": "artist", "type": kind, "attributes": list(attributes), "artist": {"id": who, "name": name}}
PAGE = {"relations": [rel("mastering", KIT, "Kit Moran"), rel("photography", KIT, "Kit Moran")],
        "media": [{"tracks": [{"id": uid(91), "recording": {"id": uid(81), "relations": [
            rel("instrument", LIND, "Oskar Lind", "guitar"), rel("instrument", LIND, "Oskar Lind", "bass guitar"),
            {"target-type": "work", "work": {"relations": [rel("writer", LIND, "Oskar Lind")]}}]}}]}]}
whole, per = atlas.release_credits(PAGE)

print("What a build keeps")
album = lambda key, nd, own: {"key": key, "nd": nd, "artists": own}
track = lambda key, nd, alb, artists, credits: {"key": key, "nd": nd, "album": alb, "artists": artists, "credits": [list(c) for c in credits]}
albums = {"a1": album("a1", "al1", [(HOUSES, "Tall Houses")]), "a2": album("a2", "al2", [(LIND, "Oskar Lind")]),
          "a3": album("a3", "", [(VALE, "Mira Vale")]), "a4": album("a4", "al4", [])}
tracks = {t["key"]: t for t in (
    track("t1", "nd1", "a1", [(HOUSES, "Tall Houses"), (VALE, "Mira Vale")], whole + per[uid(81)] + per[uid(91)]),
    track("t2", "nd2", "a2", [(LIND, "Oskar Lind"), (HOUSES, "Tall Houses")], [(HOUSES, "Tall Houses", "Vocals", "background vocals"), (NOVA, "Nova", "Composer", "")]),
    track("t3", "nd3", "a1", [(HOUSES, "Tall Houses")], []),
    track("t4", "", "a1", [(HOUSES, "Tall Houses")], whole),
    track("t5", "nd5", "a3", [(VALE, "Mira Vale")], whole),
    track("t6", "nd6", "a4", [(VALE, "Mira Vale")], whole),
    track("t7", "nd7", None, [(VALE, "Mira Vale")], whole))}
artists = {i: {"id": i, "name": n, "albums": a, "photo": p} for i, n, a, p in (
    (HOUSES, "Tall Houses", ["a1"], "ph1.webp"), (LIND, "Oskar Lind", ["a2"], None), (VALE, "Mira Vale", ["a3"], None))}
people = {i: {"id": i, "name": n, "photo": p, "roles": Counter(), "tracks": set()} for i, n, p in (
    (KIT, "Kit Moran", "ph2.webp"), (LIND, "O. Lind", "ph3.webp"), (HOUSES, "Tall Houses", None), (NOVA, "Nova", None))}
rows = atlas.credits_rows(albums, tracks, artists, people)
told = lambda nd: (rows["albums"][rows["songs"][nd][0]][0], [(rows["people"][p][1], *rows["what"][w]) for p, w in rows["songs"][nd][1]])
check("each song has its album, who and what, each thing once, and the instrument", told("nd1") == ("al1", [
    ("Kit Moran", "Mastering", ""), ("Oskar Lind", "Performer", "guitar"), ("Oskar Lind", "Performer", "bass guitar"),
    ("Oskar Lind", "Writer", ""), ("Mira Vale", "Guest", "")]), told("nd1"))
check("a guest whose part is known is not named twice, nor is the album's own artist", told("nd2") == ("al2", [
    ("Tall Houses", "Vocals", "background vocals"), ("Nova", "Composer", "")]), told("nd2"))
check("a record of many artists has no guests", told("nd6") == ("al4", [("Kit Moran", "Mastering", "")]) and rows["albums"][rows["songs"]["nd6"][0]] == ["al4", []])
check("songs nobody is named for, or that Navidrome doesn't have, are left out", sorted(rows["songs"]) == ["nd1", "nd2", "nd6"])
check("a person's photo, or the artist's", {p[1]: p[2] for p in rows["people"]} == {"Kit Moran": "ph2.webp", "Oskar Lind": "ph3.webp", "Mira Vale": "", "Tall Houses": "ph1.webp", "Nova": ""})
check("the artists with albums Navidrome has, under the ids the people have", rows["artists"] == [
    {"id": HOUSES, "name": "Tall Houses", "albums": ["al1"]}, {"id": LIND, "name": "Oskar Lind", "albums": ["al2"]}])

print("GET /api/credits")
srv = atlas.ThreadingHTTPServer(("127.0.0.1", 0), atlas.Handler)
threading.Thread(target=srv.serve_forever, daemon=True).start()


def get(path, headers=None, method="GET"):
    c = http.client.HTTPConnection("127.0.0.1", srv.server_address[1], timeout=10)
    c.request(method, path, headers=headers or {})
    r = c.getresponse()
    return r.status, dict((k.lower(), v) for k, v in r.getheaders()), r.read()


code, h, body = get("/atlas/api/credits")
check("before the first build: nothing in it, and it says so", code == 200 and json.loads(body)["none"] is True and json.loads(body)["songs"] == {} and json.loads(body)["artists"] == [], body)
check("a build writes them", atlas.credits_build(albums, tracks, artists, people, now=1000) == rows and atlas.load_json(atlas.CREDITS_FILE, {})["at"] == 1000)
atlas.credits_build(albums, tracks, artists, people, now=2000)
check("the same again: the file stays as it is", atlas.load_json(atlas.CREDITS_FILE, {})["at"] == 1000)
code, h, body = get("/atlas/api/credits")
check("they are served", code == 200 and json.loads(body) == {"v": 1, "at": 1000, **rows})
code, h, body = get("/atlas/api/credits", {"Accept-Encoding": "gzip"})
check("gzipped when asked", code == 200 and h.get("content-encoding") == "gzip" and json.loads(gzip.decompress(body))["at"] == 1000)
code, _, body = get("/atlas/api/credits", {"Accept-Encoding": "gzip", "If-None-Match": h["etag"]})
check("the same ETag back: 304, nothing sent", code == 304 and body == b"")
check("only GET", all(get("/atlas/api/credits", {"Content-Length": "0"}, m)[0] >= 400 for m in ("POST", "PUT", "DELETE")))
check("a build that has no ids of Navidrome's keeps the last ones", atlas.credits_build(albums, {k: dict(t, nd="") for k, t in tracks.items()}, artists, people) is None
      and atlas.load_json(atlas.CREDITS_FILE, {})["at"] == 1000)
srv.shutdown()
src = open(os.path.join(ROOT, "server", "atlas.py"), encoding="utf-8").read()
b = src[src.index("def _build("):src.index("class Handler(")]
check("a build does it once the photos are known, and goes on without it", b.index("fetch_photos(people") < b.index("credits_build(albums, tracks, artists, people)") and "credits step failed" in b)

print("Apple Music's names, for the songs MusicBrainz names nobody for")
apple = atlas.atlas_credits
check("what Apple calls it, as Atlas does", [apple.role_of(*x) for x in (("performer", "Lead Vocals"), ("performer", "Bass Guitar"), ("performer", "Performer"),
      ("performer", "Choir"), ("performer", "Drum Programming"), ("performer", "Horn Conductor"), ("composer-and-lyrics", "Songwriter"), ("composer-and-lyrics", "Lyrics"),
      ("composer-and-lyrics", "String Arranger"), ("production-and-engineering", "Additional Producer"), ("production-and-engineering", "Executive Producer"),
      ("production-and-engineering", "Assistant Mixing Engineer"), ("production-and-engineering", "Immersive Mixing Engineer"), ("production-and-engineering", "Engineer"))] == [
      ("Vocals", "lead vocals"), ("Performer", "bass guitar"), ("Performer", ""), ("Vocals", "choir vocals"), ("Programming", "drums"), ("Conductor", ""),
      ("Writer", ""), ("Lyricist", ""), ("Arranger", "strings"), ("Producer", ""), ("Executive producer", ""), ("Mixer", "assistant"), ("Mixer", "immersive"), ("Engineer", "")])
check("what is none of these is left out", apple.role_of("production-and-engineering", "Art Director") is None and apple.role_of("performer", "\u96fb\u5409\u4ed6") is None and apple.role_of("performer", None) is None)
check("another number is another album, an edition is not", not apple.same_album("BEAT TAPE 40.", "BEAT TAPE 41") and apple.same_album("BEAT TAPE 40.", "BEAT TAPE 40")
      and apple.same_album("Night Bus", "Night Bus (Deluxe Edition)") and apple.same_album("(((FM)))+", "FM") and not apple.same_album("Night Bus", "Day Bus"))


def heard(one, name, seconds, place, *who):
    """A song as Apple lists it: who is (kind, name, what they did...)."""
    kinds = {}
    for kind, person, *said in who:
        kinds.setdefault(kind, []).append({"attributes": {"name": person, "roleNames": said}})
    return {"id": one, "attributes": {"name": name, "durationInMillis": seconds * 1000, "discNumber": 1, "trackNumber": place},
            "relationships": {"credits": {"data": [{"attributes": {"kind": k}, "relationships": {"credit-artists": {"data": v}}} for k, v in kinds.items()]}}}


PLAYS, WROTE, MADE = "performer", "composer-and-lyrics", "production-and-engineering"
SHOP = {"11": [heard("s1", "First Light", 200, 1, (PLAYS, "Tall Houses", "Lead Vocals", "Guitar"), (WROTE, "Nova", "Songwriter"), (MADE, "Kit Moran", "Mixing Engineer")),
               heard("s2", "Second Wind", 180, 2, (PLAYS, "Tall Houses", "Performer")), heard("s3", "Third Rail", 240, 3)],
        "12": [heard("s4", "First Light (Live)", 200.5, 1, (PLAYS, "Somebody Else", "Drums")), heard("s5", "Fourth Wall", 150, 4, (PLAYS, "Tall Houses", "Piano"))]}
rows_of = lambda title, seconds, place=9: apple.pick(["t", title, 1, place, seconds], "Dawn", SHOP["11"], "Dawn")
check("a song is known by its title and length", rows_of("First Light", 203)["id"] == "s1" and rows_of("First Light", 220) is None and rows_of("Fifth", 200) is None)
check("or by its place and length, when the title is in another script", rows_of("\u7b2c\u4e09", 240.4, 3)["id"] == "s3" and rows_of("\u7b2c\u4e09", 240.4, 2) is None and rows_of("Another", 240.4, 3) is None)
check("a live take is only the studio's when it is as long to the second", apple.pick(["t", "First Light", 1, 1, 203], "Dawn", SHOP["12"], "Dawn (Live)") is None
      and apple.pick(["t", "First Light", 1, 1, 200.5], "Dawn Unplugged", SHOP["12"][:1], "Dawn")["id"] == "s4")
asked, broken = [], []


def shop(url, headers=None, timeout=0, most=0):
    asked.append((url, dict(headers or {})))
    if url.startswith("https://music.apple.com"):
        part = lambda d: base64.urlsafe_b64encode(json.dumps(d).encode()).decode().rstrip("=")
        return ("%s.%s.%s" % (part({"alg": "ES256", "typ": "JWT"}), part({"iss": "pretend", "exp": 9999999999}), "s" * 40)).encode()
    if broken:
        raise urllib.error.HTTPError(url, 500, "pretend", {}, None)
    if "/artists/77/albums" in url:
        return json.dumps({"data": [{"id": i, "attributes": {"name": n, "trackCount": len(SHOP.get(i, []))}} for i, n in (("12", "Dawn (Live)"), ("11", "Dawn"), ("13", "Dusk"))]}).encode()
    return json.dumps({"data": [{"id": "x", "relationships": {"tracks": {"data": SHOP[url.split("/albums/")[1].split("?")[0]]}}}]}).encode()


LIST = [{"id": "a1", "title": "Dawn", "front": "us", "apple": "77", "count": 3, "songs": [["t1", "First Light", 1, 1, 200], ["t2", "Second Wind", 1, 2, 180], ["t3", "Third Rail", 1, 3, 240]]}]
HOUSE, day = os.path.join(TMP, "house"), 86400
os.makedirs(HOUSE)
go = lambda at, rows=LIST: apple.refresh(HOUSE, lambda: rows, log=lambda *a: LOG.append(" ".join(map(str, a))), get=shop, pause=0, now=lambda: at)
check("the first look says how many songs are new", go(1000) == 2)
named = apple.named(HOUSE)
check("who made each, by the title it was found by", named == {"t1": ("First Light", [["Tall Houses", "Vocals", "lead vocals"], ["Tall Houses", "Performer", "guitar"], ["Nova", "Writer", ""], ["Kit Moran", "Mixer", ""]]),
      "t2": ("Second Wind", [["Tall Houses", "Performer", ""]])}, named)
check("the album with as many songs is read first", "/albums/11?" in asked[2][0], [u for u, _ in asked])
check("Apple gets its own numbers and nothing else", all("Dawn" not in u and "First" not in u and "Houses" not in u for u, _ in asked) and not any("@" in str(h) for _, h in asked))
del asked[:]
check("nothing is asked twice", go(2000) == 0 and not asked)
check("songs still missing are asked about again after a month", go(1000 + 30 * day) == 0 and asked)
del asked[:]
more = [dict(LIST[0], songs=LIST[0]["songs"] + [["t4", "Fourth Wall", 1, 4, 150]])]
check("another song on the album: asked at once, and what was found stays", go(1100 + 30 * day, more) == 1 and set(apple.named(HOUSE)) == {"t1", "t2", "t4"})
broken.append(1)
check("Apple not answering loses nothing, and it is tried again the next day", go(1100 + 61 * day, more) == 0 and set(apple.named(HOUSE)) == {"t1", "t2", "t4"}
      and apple.load(HOUSE)["a1"]["next"] == 1100 + 62 * day)
broken.clear()
check("a list that came up empty forgets nobody", go(1200 + 61 * day, []) == 0 and apple.load(HOUSE))
check("an album that is no longer asked about goes", go(1200 + 61 * day, [dict(LIST[0], id="a2")]) == 2 and set(apple.load(HOUSE)) == {"a2"})

print("A build with them")
song = lambda key, title, artists, credits=(), **names: {"key": key, "title": title, "disc": 1, "no": int(key[1:]), "len": 200.04, "artists": artists, "credits": [list(c) for c in credits], "names": names}
tracks = {t["key"]: t for t in (song("t1", "First Light", [(HOUSES, "Tall Houses"), (NOVA, "Nova")]), song("t2", "Other Song", [(HOUSES, "Tall Houses")]), song("t3", "Known", [(HOUSES, "Tall Houses")], [(KIT, "Kit Moran", "Mastering", "")]))}
albums = {"a1": {"key": "a1", "artists": [(HOUSES, "Tall Houses")], "tracks": ["t1", "t2", "t3"]}, "a2": {"key": "a2", "artists": [], "tracks": []}}
gaps = atlas.credits_gaps(albums, tracks)
check("it lists the songs MusicBrainz names nobody for", gaps == {"a1": [["t1", "First Light", 1, 1, 200.0], ["t2", "Other Song", 1, 2, 200.0]]}, gaps)
kit = {atlas.fold("Kit Moran"): KIT}
done = atlas.credits_apple(gaps, tracks, albums, {**named, "t3": ("Known", [["Nova", "Writer", ""]])}, kit)
check("Apple's people go under them, known by the album's artist, by MusicBrainz's name, or by a name of their own", done == 1 and tracks["t1"]["credits"] == [
    [HOUSES, "Tall Houses", "Vocals", "lead vocals"], [HOUSES, "Tall Houses", "Performer", "guitar"], [NOVA, "Nova", "Writer", ""], [KIT, "Kit Moran", "Mixer", ""]], tracks["t1"]["credits"])
check("a number beets gave to another song brings nobody along", tracks["t2"]["credits"] == [])
check("what MusicBrainz knows is never added to", tracks["t3"]["credits"] == [[KIT, "Kit Moran", "Mastering", ""]])
check("a build puts them between MusicBrainz and the tags", b.index("release_credits(mb_release") < b.index("credits_apple(gaps") < b.index("# tag credits as a fallback"))
atlas.write_json_atomic(HOME, "lib.json", {"albums": [["a1", "Dawn", "Tall Houses", HOUSES], ["a2", "Dusk", "Nova", NOVA]], "tracks": [["t1", "", "a1"], ["t2", "", "a1"], ["t3", "", "a1"], ["t4", "", "a2"]]})
atlas.write_json_atomic(HOME, "credits-gaps.json", {**gaps, "a2": [["t4", "x", 1, 1, 1]]})
atlas.write_json_atomic(HOME, "looks.json", {"artists": {HOUSES: {"apple": "77", "front": "us"}, NOVA: {}}})
check("the next look asks about albums whose artist Apple has", atlas.credits_library() == [{"id": "a1", "title": "Dawn", "front": "us", "apple": "77", "count": 3, "songs": gaps["a1"]}], atlas.credits_library())
was, built = (atlas.atlas_looks.refresh, atlas.atlas_stories.refresh, apple.refresh, atlas.build), []
atlas.atlas_looks.refresh = atlas.atlas_stories.refresh = lambda *a, **k: None
atlas.build = lambda: built.append(1)
apple.refresh = lambda *a, **k: 0
atlas.looks_run()
quiet = list(built)
apple.refresh = lambda *a, **k: 3
atlas.looks_run()
check("a build follows only when somebody new was found", quiet == [] and built == [1])
atlas.atlas_looks.refresh, atlas.atlas_stories.refresh, apple.refresh, atlas.build = was

shutil.rmtree(TMP, ignore_errors=True)
print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)

"""Who made each song (credits1): what a build keeps of the credits for the desktop app (server/atlas.py: credits_rows,
credits_build, GET /api/credits), from a made-up library and a made-up MusicBrainz page.

  python3 tests/test_credits.py

Standard library only.
"""
import gzip
import http.client
import importlib.util
import json
import os
import shutil
import sys
import tempfile
import threading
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

shutil.rmtree(TMP, ignore_errors=True)
print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)

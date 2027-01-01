"""How Atlas serves the app (server/atlas.py: lib_rows, build_lib, api_lib, last_played, Handler.file,
Handler.missing).

  python3 tests/test_serve.py

0.6.12 made the first load on a phone lighter: the library (GET /api/lib) no longer carries the listening history,
which is most of its weight; that comes from GET /api/listens with the timestamps as gaps. Both answer If-None-Match
with a 304, the app's scripts and styles go out gzipped, and an address with no page behind it gets Atlas's own
404 page instead of a line of JSON. The library here is made up. Standard library only.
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
TMP = tempfile.mkdtemp(prefix="atlas-serve-test-")
HOME = os.path.join(TMP, "atlas")
os.makedirs(os.path.join(HOME, "app6", "js"))
os.environ.update(ATLAS_HOME=HOME, ATLAS_DOCTOR_DIR=os.path.join(TMP, "doctor"))
spec = importlib.util.spec_from_file_location("atlas", os.path.join(ROOT, "server", "atlas.py"))
atlas = importlib.util.module_from_spec(spec)
try:
    spec.loader.exec_module(atlas)
except SyntaxError as e:
    print("  skipped: server/atlas.py needs a newer Python than %d.%d (%s)" % (sys.version_info[0], sys.version_info[1], e))
    sys.exit(0)
atlas.log = lambda *a: None
atlas.APP6_DIR = os.path.join(HOME, "app6")

PASSED, FAILED = [], []


def check(name, cond, detail=""):
    (PASSED if cond else FAILED).append(name)
    print("  %s %s%s" % ("ok  " if cond else "FAIL", name, "" if cond else "  " + str(detail)))


print("Last played, per album")
albums = [["a1", "GNX"], ["a2", "Currents"], ["a3", "Never played"]]
tracks = [["t1", "", "a1"], ["t2", "", "a2"], ["t3", "", "a1"]]
lis = {"ts": [100, 200, 300, 400], "ti": [0, 1, -1, 2], "to": [-1, -1, 0, -1], "outside": [["x", "y", ""]]}
atlas.last_played(albums, tracks, lis)
check("each album gets its latest listen", [r[-1] for r in albums] == [400, 200, 0], albums)

print("One build, one file (0.6.24)")


def album(key, title, added, tracks=(), **more):
    return dict({"key": key, "title": title, "artist": "Weezer", "artists": [("ar1", "Weezer")], "year": 1994, "fam": 0,
                 "added": "2026-01-%02d" % added, "addedTs": 86400.0 * added, "tracks": list(tracks), "cover": key + ".webp",
                 "mb": "", "accent": "#123456", "type": "album", "nd": "", "dis": "", "en": "", "live": ""}, **more)


def song(key, title, no, **more):
    return dict({"key": key, "title": title, "artist": "Weezer", "artists": [("ar1", "Weezer")], "disc": 1, "no": no,
                 "len": 200.4, "plays": 0, "bpm": 0, "fmt": "FLAC 16/44.1", "credits": [], "en": ""}, **more)


def snapshot(albums, tracks, artists, people=(), wish=(), points=None):
    """Write lib.json as a build would, from made-up build tables, and return what GET /api/lib is made from."""
    rows = atlas.lib_rows({a["key"]: a for a in albums}, {t["key"]: t for t in tracks}, {a["id"]: a for a in artists},
                          {p["id"]: p for p in people}, list(wish), points or {})
    json.dump(rows, open(atlas.LIB_FILE, "w"))
    return atlas.build_lib()


check("no build yet: no library", atlas.build_lib() is None)
RIC = "22222222-2222-4222-8222-222222222222"
WEEZER = {"id": "ar1", "name": "Weezer", "fam": 0, "tracks": {"t1", "t2", "t3"}, "albums": ["a1", "a2"], "plays": 7}
GUEST = {"id": "ar2", "name": "Guest", "fam": 3, "tracks": {"t3"}, "albums": [], "plays": 0, "photo": "guest.webp"}
NOBODY = {"id": "ar3", "name": "Nobody", "fam": 0, "tracks": set(), "albums": [], "plays": 0}
ALBUMS = [album("a1", "Weezer", 1, ["t3"], dis="blue album"),
          album("a2", "Pinkerton", 2, ["t2", "t1"], year=1996, en="The Servile")]
SONGS = [song("t1", "醜", 1, en="Grisly Me", plays=5, credits=[[RIC, "Ric Ocasek", "Producer", ""], ["p2", "Bob", "Engineer", ""]]),
         song("t2", "Intro", 2, plays=2, credits=[[RIC, "Ric Ocasek", "Producer", ""], [RIC, "Ric Ocasek", "Mixer", ""]]),
         song("t3", "Guest Spot", 1, artist="Weezer feat. Guest", artists=[("ar2", "Guest")], fmt="MP3")]
PEOPLE = [{"id": RIC, "name": "Ric Ocasek", "roles": Counter({"Producer": 2, "Mixer": 1}), "tracks": {"t1", "t2"}, "photo": "ric.webp"},
          {"id": "p2", "name": "Bob", "roles": Counter({"Engineer": 1}), "tracks": {"t1"}}]
WISH = [{"name": "Weezer", "artistId": "ar1", "songs": [{"rank": 2, "title": "Buddy Holly", "album": "Weezer", "owned": True},
                                                        {"rank": 3, "title": "Island in the Sun", "album": "", "owned": False}]},
        {"name": "Ozma", "artistId": None, "songs": [{"rank": 1, "title": "Domino Effect", "album": "Rock and Roll Part Three", "owned": False}]}]
built = snapshot(ALBUMS, SONGS, [NOBODY, GUEST, WEEZER], PEOPLE, WISH, {"t1": [0.85, 0.0, 0.0], "t2": [-0.85, 0.0, 0.0]})
check("albums newest first, their songs in track order", [r[0] for r in built["albums"]] == ["a2", "a1"]
      and [r[0] for r in built["tracks"]] == ["t1", "t2", "t3"], (built["albums"], built["tracks"]))
check("an album row: title, artist, year, family, the day it was added, format, cover, credits, accent",
      built["albums"][0][:14] == ["a2", "Pinkerton", "Weezer", "ar1", 1996, 0, 1767312000, "FLAC 16/44.1", "a2.webp", "",
                                  [["Ric Ocasek", "Producer", RIC], ["Bob", "Engineer", "p2"]], "#123456", "album", ""], built["albums"][0])
check("a song row: its own artist only when it isn't the album's, seconds rounded, plays, where it sits on the sound map",
      built["tracks"][0] == ["t1", "醜", "a2", None, None, 1, 200, 5, 0, 1, [0.85, 0.0, 0.0], "Grisly Me"]
      and built["tracks"][2][2:5] == ["a1", "ar2", "Weezer feat. Guest"] and built["tracks"][2][10] is None, built["tracks"])
check("artists by how many songs, with their albums; one with no songs is left out; a photo beats a cover",
      built["artists"] == [["ar1", "Weezer", 0, 3, 7, "a1.webp", ["a2", "a1"], ""], ["ar2", "Guest", 3, 1, 0, "guest.webp", [], ""]],
      built["artists"])
check("people by how many songs: roles and songs per album, the artists they worked with, their main role",
      built["people"] == [[RIC, "Ric Ocasek", {"Producer": 2, "Mixer": 2}, ["a2"], 2, {"ar1": 2}, None, "Producer",
                           atlas.ROLE_FAMILY.get("Producer", "production"), "ric.webp"],
                          ["p2", "Bob", {"Engineer": 1}, ["a2"], 1, {"ar1": 1}, None, "Engineer",
                           atlas.ROLE_FAMILY.get("Engineer", "production"), None]], built["people"])
check("the songs you're missing, best ranked first", built["topMissing"] == [[1, "Ozma", "Domino Effect", "Rock and Roll Part Three", None],
                                                                            [3, "Weezer", "Island in the Sun", "", "ar1"]], built["topMissing"])
check("the counts and the sound map's flag", built["counts"] == {"albums": 2, "tracks": 3, "hours": 0.2, "artists": 2, "people": 2,
                                                                  "missing": 2, "analyzed": 0, "plays": 7}
      and built["map"] is True and built["v"] == atlas.LIB_V and len(built["families"]) == len(atlas.FAMILIES), built["counts"])
check("the build leaves one file and no data folder", sorted(os.listdir(HOME)) == ["app6", "lib.json"], os.listdir(HOME))
check("an artist's family is the one most of their songs are in", atlas.top_family(Counter([6, 2, 6, 0])) == 6
      and atlas.top_family(Counter()) == atlas.OTHER)
check("a tie goes to the lower family, whatever order the songs come in",
      atlas.top_family(Counter([6, 5, 6, 5])) == 5 and atlas.top_family(Counter([5, 6, 5, 6])) == 5)

print("The sound map holds still (0.6.25)")
SPOTS = {"t%d" % i: [round(0.1 * i, 4), 0.0, -0.5] for i in range(1, 7)}
check("no new songs: every song keeps its place, and nothing is worked out",
      atlas.sound_layout(list(SPOTS), [None] * 6, SPOTS) == SPOTS and atlas.sound_layout([], [], SPOTS) == SPOTS)
LAST = {"tracks": [[k, "", "a1", None, None, 1, 200, 0, 0, 1, p, ""] for k, p in SPOTS.items()] + [["t9", "", "a1", None, None, 9, 200, 0, 0, 1, None, ""]],
        "prints": {"t1": 111, "t2": 222}}
check("AudioMuse can't be reached: the songs still in the library keep their places and their fingerprints",
      atlas.sound_map(LAST, {"t1", "t2", "t3", "t9"}, [], []) == ({k: SPOTS[k] for k in ("t1", "t2", "t3")}, {"t1": 111, "t2": 222}))
try:
    import numpy as np
    VEC = {"t%d" % i: np.array([1.0, 0.02 * i, 0.0, 0.0], dtype="<f4") for i in range(1, 7)}
    VEC["t7"], VEC["t8"] = np.array([1.0, 0.01, 0.0, 0.0], dtype="<f4"), np.array([0.0, 0.0, 1.0, 0.3], dtype="<f4")
    ids = ["t7"] + list(SPOTS)
    put = atlas.sound_layout(ids, [VEC[k] for k in ids], SPOTS)
    mid = [sum(SPOTS["t%d" % i][d] for i in range(1, 6)) / 5 for d in range(3)]
    check("a new song goes among the five that sound most like it, and nothing else moves",
          {k: put[k] for k in SPOTS} == SPOTS and sorted(put) == sorted(ids)
          and max(abs(put["t7"][d] - mid[d]) for d in range(3)) < 0.1, (put.get("t7"), mid))
    check("the same build twice puts it in the same place", atlas.sound_layout(ids, [VEC[k] for k in ids], SPOTS) == put)
    few = {k: SPOTS[k] for k in ("t1", "t2", "t3", "t4")}
    check("too few placed songs with a fingerprint to compare with: the new song waits",
          atlas.sound_layout(["t7", "t1", "t2", "t3", "t4"], [VEC[k] for k in ("t7", "t1", "t2", "t3", "t4")], few) == few)
    crc = {k: atlas.zlib.crc32(v.tobytes()) for k, v in VEC.items()}
    kept, prints = atlas.sound_map(dict(LAST, prints={"t1": crc["t1"], "t2": 222}), set(SPOTS), list(SPOTS), [VEC[k] for k in SPOTS])
    check("a key that is another song now (its fingerprint changed) is placed again, the rest stay",
          {k: kept[k] for k in SPOTS if k != "t2"} == {k: SPOTS[k] for k in SPOTS if k != "t2"} and kept["t2"] != SPOTS["t2"]
          and prints == {k: crc[k] for k in SPOTS}, (kept, prints))
    sys.modules["umap"] = None      # the plain layout stands in: the real one takes a while to start
    rng = np.random.default_rng(1)
    many = {"n%d" % i: rng.normal(size=8).astype("<f4") for i in range(40)}
    fresh = atlas.sound_layout(list(many), list(many.values()), {"t1": SPOTS["t1"], "gone": [9.0, 9.0, 9.0]})
    far = sorted(sum(c * c for c in p) ** 0.5 for p in fresh.values())
    check("more new songs than placed ones: the map is laid out again, 95 in 100 within 0.85 of the middle",
          sorted(fresh) == sorted(many) and abs(far[37] - 0.85) < 0.1 and far[-1] < 2.5, far[-5:])
    check("fewer than ten songs make no map", atlas.sound_layout(["n1", "n2"], [many["n1"], many["n2"]], {}) == {})
    del sys.modules["umap"]
except ImportError:
    print("  skipped: placing a new song needs numpy")

print("The disambiguation, per album (0.6.13)")
built = atlas.build_lib()
rows = {r[0]: r for r in built["albums"]}
check("GET /api/lib: column 15 is the disambiguation, after last played",
      [len(r) for r in built["albums"]] == [18, 18] and rows["a1"][14] == 0 and rows["a1"][15] == "blue album" and rows["a2"][15] == "",
      built["albums"])
check("asking twice doesn't grow the rows", [len(r) for r in atlas.build_lib()["albums"]] == [18, 18])
print("English names (0.6.15)")
trows = {r[0]: r for r in built["tracks"]}
check("GET /api/lib: column 16 is the album's English name", rows["a2"][16] == "The Servile" and rows["a1"][16] == "", built["albums"])
check("GET /api/lib: a song's English name is its column 11", [len(r) for r in built["tracks"]] == [12, 12, 12]
      and trows["t1"][11] == "Grisly Me" and trows["t2"][11] == "", built["tracks"])

print("The listens for the desktop app (listens1, 0.6.53)")
heard = dict(built, listens={"ts": [1700000000, 1700000300, 1700000300, 1700009000, 1700009300], "ti": [1, -1, 2, 1, 0], "to": [-1, 0, -1, -1, -1],
                             "outside": [["Peach Scone", "Hobo Johnson", "Peach Scone"]]})
past = atlas.listens_by_nd(heard, {"t1": "nd-1", "t2": "nd-2"})
check("each listen names a song of the library or one outside it", past["s"] == [0, -1, 1, 0, 2] and past["outside"] == [["Peach Scone", "Hobo Johnson", "Peach Scone"]], past)
check("  the gaps are those of GET /api/listens", past["dt"] == [1700000000, 300, 0, 8700, 300], past["dt"])
check("  a song by Navidrome's id, with its album, its artist, its length and its English title", past["songs"][0] == ["nd-2", "Intro", "", 0, 0, 200, ""]
      and past["songs"][2] == ["nd-1", "醜", "", 0, 0, 200, "Grisly Me"], past["songs"])
check("  its own credit only when it isn't the album's, and no id when Navidrome's isn't known", past["songs"][1] == ["", "Guest Spot", "Weezer feat. Guest", 1, 1, 200, ""], past["songs"])
check("  albums and artists once each", past["albums"] == [["", "Pinkerton", "Weezer", 1996, 0, "The Servile"], ["", "Weezer", "Weezer", 1994, 0, ""]]
      and past["artists"] == [["ar1", "Weezer", ""], ["ar2", "Guest", ""]], (past["albums"], past["artists"]))
check("  how many songs of the library are in each family", sum(past["own"]) == 3 and past["own"][0] == 3 and len(past["own"]) == len(past["families"]), past["own"])

NEW = [[1700000300, "Weezer", "Intro", "Pinkerton", ""], [1700000000, "Weezer", "Intro", "Pinkerton", ""]]
asked, there = [], list(NEW)


def fake_lb(path, params=None):
    asked.append(path)
    if path.endswith("listen-count"):
        return {"payload": {"count": len(there)}}
    top = (params or {}).get("max_ts") or 9e9
    return {"payload": {"listens": [{"listened_at": r[0], "track_metadata": {"artist_name": r[1], "track_name": r[2], "release_name": r[3]}} for r in there if r[0] < top][:1000]}}


real_lb, atlas.lb_get, atlas.time.sleep = atlas.lb_get, fake_lb, (lambda s, _real=atlas.time.sleep: _real(min(s, 0.01)))
check("no ListenBrainz username: that is said", atlas.listens_check()[0] == 409)
real_settings, atlas.settings = atlas.settings, lambda: {"listenbrainz": "somebody"}
json.dump({"user": "somebody", "rows": NEW[1:], "full": 9e9, "count": 1}, open(atlas.LISTENS_FILE, "w"))
os.utime(atlas.LISTENS_FILE, (1700000000, 1700000000))
code, res = atlas.listens_check()
check("looking now brings what is new", code == 200 and not res["running"] and res["synced"] > 1700000000 and [r[0] for r in json.load(open(atlas.LISTENS_FILE))["rows"]] == [1700000300, 1700000000], (code, res))
check("  and the file is a new one", os.path.getmtime(atlas.LISTENS_FILE) > 1700000001)
n = len(asked)
check("asked again within a minute, ListenBrainz is left alone", atlas.listens_check()[0] == 200 and len(asked) == n)
os.utime(atlas.LISTENS_FILE, (1700000000, 1700000000))
atlas.STATUS["listens"]["synced"] -= 100
code, res = atlas.listens_check()
check("nothing new: the file keeps its time, so the library isn't put together again", code == 200 and len(asked) > n and os.path.getmtime(atlas.LISTENS_FILE) == 1700000000
      and json.load(open(atlas.LISTENS_FILE))["synced"] > 1700000000, (code, res))

# Listens that arrive late (0.6.83): the phone had no connection, and the PC played on meanwhile.
there[:] = [[1700000000 + n * 300, "Weezer", "Song %d" % n, "Pinkerton", ""] for n in reversed(range(4000))]
json.dump({"user": "somebody", "rows": there, "full": 9e9, "count": 4000}, open(atlas.LISTENS_FILE, "w"))


def look(*more):
    """(which ones came in, in order, how many pages were read) when these get to ListenBrainz and Atlas looks."""
    had = {tuple(r[:3]) for r in json.load(open(atlas.LISTENS_FILE))["rows"]}
    there.extend([at, who, title, "", ""] for at, who, title in more)
    there.sort(key=lambda r: -r[0])
    del asked[:]
    atlas.STATUS["listens"]["synced"] -= 100
    atlas.listens_check()
    rows = json.load(open(atlas.LISTENS_FILE))["rows"]
    come = [r[2] for r in rows if tuple(r[:3]) not in had]
    return come if [r[0] for r in rows] == sorted((r[0] for r in rows), reverse=True) else "out of order", len([p for p in asked if p.endswith("/listens")])


last = there[0][0]
late = [(last + 600 + n * 240, "On the phone", "Late %d" % n) for n in range(20)]
check("a listen that is newer comes in", look((last + 9000, "Weezer", "On the PC")) == (["On the PC"], 1))
got = look(*late)
check("the ones from before it that arrive later come in too, in their places, and for no more than one page", got == (["Late %d" % n for n in reversed(range(20))], 1), got)
got = look((last + 600, "Weezer", "The same second"))
check("  also one in the same second as another", got == (["The same second"], 1), got)
got = look((1700000000 + 1500 * 300 + 7, "On the phone", "Weeks ago"))
check("one that is further back is looked for when ListenBrainz has more than is here", got[0] == ["Weeks ago"] and 2 <= got[1] <= 1 + atlas.LATE_PAGES, got)
got = look((1700000000 + 1400 * 300 + 7, "On the phone", "Weeks ago too"))
check("  and the next one too", got[0] == ["Weeks ago too"], got)
got = look(*[(1699000000 - n, "Somebody", "Years ago %d" % n) for n in range(6000)])
check("the look back has an end", got[1] == 1 + atlas.LATE_PAGES and 0 < len(got[0]) < 6000, got[1])
got = look((1700000000 + 1300 * 300 + 7, "On the phone", "Weeks ago again"))
check("when they aren't to be found, it isn't tried again all the time", got == ([], 1), got)
st = json.load(open(atlas.LISTENS_FILE))
json.dump(dict(st, late=st["late"] - 86401), open(atlas.LISTENS_FILE, "w"))
got = look()
check("  but a day later it is", "Weeks ago again" in got[0], got)
there[:] = there[5:]
got, kept = look(), json.load(open(atlas.LISTENS_FILE))["rows"]
check("what is deleted there stays here, and nothing is here twice", got[0] == [] and len({tuple(r[:3]) for r in kept}) == len(kept), got)

atlas.STATUS["listens"]["synced"] -= 100
atlas.lb_get = lambda *a: (_ for _ in ()).throw(OSError("no answer"))
code, res = atlas.listens_check()
check("ListenBrainz doesn't answer: that is said, and the listens stay", code == 502 and "ListenBrainz" in res["error"] and len(json.load(open(atlas.LISTENS_FILE))["rows"]) > 4000, (code, res))
with atlas.LISTENS_LOCK:
    code, res = atlas.listens_check()
check("while it is reading already: 202", code == 202 and res["running"], (code, res))
atlas.lb_get, atlas.settings = real_lb, real_settings
os.remove(atlas.LISTENS_FILE)
atlas.STATUS.pop("listens", None)

print("Animated covers (0.6.21)")
check("GET /api/lib: column 17 is 0 for an album without an animated cover", rows["a1"][17] == 0 and rows["a2"][17] == 0, built["albums"])
MUSIC = os.path.join(TMP, "music")
atlas.MUSIC_ROOT = MUSIC
MOVING = b"RIFF" + (9000).to_bytes(4, "little") + b"WEBPVP8X" + (10).to_bytes(4, "little") + bytes([0x02]) + bytes(9) + b"frames " * 9000
STILL = b"RIFF" + (60).to_bytes(4, "little") + b"WEBPVP8X" + (10).to_bytes(4, "little") + bytes([0x00]) + bytes(9) + b"one frame"
for folder, body in (("Weezer/Weezer", MOVING), ("Weezer/Pinkerton", STILL), ("Weezer/Maladroit", b"RIFF")):
    os.makedirs(os.path.join(MUSIC, folder))
    open(os.path.join(MUSIC, folder, "cover.webp"), "wb").write(body)
os.makedirs(os.path.join(MUSIC, "Weezer/Make Believe"))
blue = os.path.join(MUSIC, "Weezer/Weezer/cover.webp")
check("an animated cover.webp in the album's folder is its animated cover", atlas.live_cover("Weezer/Weezer/01 My Name Is Jonas.flac") == blue
      and atlas.live_cover(os.path.join(MUSIC, "Weezer/Weezer/02 No One Else.flac")) == blue)
check("a still cover.webp, a broken one, no cover and no songs are not",
      [atlas.live_cover(p) for p in ("Weezer/Pinkerton/01.flac", "Weezer/Maladroit/01.flac", "Weezer/Make Believe/01.flac", "")] == [""] * 4)
lit = snapshot([album("a1", "Weezer", 1, ["t3"], live=blue), ALBUMS[1]], SONGS, [WEEZER, GUEST])
check("GET /api/lib: and 1 for an album that has one", {r[0]: r[17] for r in lit["albums"]} == {"a1": 1, "a2": 0}, lit["albums"])
outside = os.path.join(TMP, "elsewhere")
os.makedirs(outside)
open(os.path.join(outside, "cover.webp"), "wb").write(MOVING)
open(os.path.join(MUSIC, "Weezer/Weezer/notes.webp"), "wb").write(MOVING)
json.dump({"a1": blue, "out": os.path.join(outside, "cover.webp"), "other": os.path.join(MUSIC, "Weezer/Weezer/notes.webp"),
           "gone": os.path.join(MUSIC, "Weezer/Make Believe/cover.webp")}, open(atlas.LIVE_FILE, "w"))

print("Small copies of the animated covers (0.6.22)")
real_small, made = atlas.live_small, []


def fake_small(src, dst, *names):
    made.append(os.path.basename(dst))
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    open(dst, "wb").write(b"small copy of " + src.encode())
    os.utime(dst, (os.path.getmtime(src),) * 2)


atlas.live_small = fake_small
small, name = atlas.live_small_path("a1"), os.path.basename(atlas.live_small_path("a1"))
os.utime(blue, (1700000000, 1700000000))
atlas.make_live_small()
check("each album's animated cover gets a small copy, dated as the cover is", name in made and os.path.getmtime(small) == 1700000000, made)
check("a cover that has gone gets none, and the rest still get theirs", not [f for f in made if f.startswith("gone.")] and len(made) == 3, made)
del made[:]
atlas.make_live_small()
check("a second pass makes nothing again", made == [], made)
os.utime(blue, (1700000500, 1700000500))
for stray in (os.path.basename(atlas.live_small_path("zz")), "a1.webp", name + ".tmp"):   # no album; an older recipe's copy; half written
    open(os.path.join(atlas.LIVE_DIR, stray), "wb").write(b"not wanted")
atlas.make_live_small()
check("a cover that changed gets a new small copy", made == [name] and os.path.getmtime(small) == 1700000500, made)
check("small copies nobody needs, an older recipe's and half-written ones are removed",
      sorted(os.listdir(atlas.LIVE_DIR)) == sorted(os.path.basename(atlas.live_small_path(k)) for k in ("a1", "other", "out")), os.listdir(atlas.LIVE_DIR))
print("Sharp videos of the animated covers, for the player app (0.6.43)")
check("without ffmpeg there are no videos, and the small copies are made all the same", not [f for f in made if f.endswith(".mp4")])
real_video, real_ffmpeg = atlas.live_video, atlas.FFMPEG
real_clip, atlas.live_clip = atlas.live_clip, lambda *names: None
atlas.live_video, atlas.FFMPEG = fake_small, sys.executable
video, clip = atlas.live_video_path("a1"), os.path.basename(atlas.live_video_path("a1"))
del made[:]
atlas.make_live_small()
check("with it each cover gets a video too, dated as the cover is", sorted(made) == sorted(os.path.basename(atlas.live_video_path(k)) for k in ("a1", "other", "out"))
      and os.path.getmtime(video) == os.path.getmtime(blue), made)
del made[:]
os.utime(blue, (1700000700, 1700000700))
atlas.make_live_small()
check("a cover that changed gets its small copy first, then its video, and the others keep theirs", made == [name, clip], made)


def broken_video(src, dst, *names):
    made.append(os.path.basename(dst))
    raise RuntimeError("ffmpeg: no")


def no_apple(src, dst, *names):
    made.append(os.path.basename(dst))
    raise atlas.atlas_looks.Gone("Apple Music answered HTTP 500")


atlas.live_video = broken_video
os.utime(blue, (1700000800, 1700000800))
del made[:]
atlas.make_live_small()
atlas.make_live_small()
check("one that can't be made is tried once, and says so once", made == [name, clip], made)
atlas._small["bad"].clear()
atlas.live_video = no_apple
del made[:]
atlas.make_live_small()
atlas.make_live_small()
check("one Apple can't be asked about now is tried again after the next build", made == [clip, clip], made)
atlas.live_video = fake_small
atlas.make_live_small()
print("Those videos small, for covers drawn small (0.6.53)")
atlas.live_clip = fake_small
little = os.path.basename(atlas.live_clip_path("a1"))
os.remove(atlas.live_video_path("other"))
atlas.live_video = lambda src, dst, *names: made.append(os.path.basename(dst))    # "other" gets no video this time
del made[:]
atlas.make_live_small()
check("an album with a video gets it small as well, one without waits", sorted(f for f in made if ".s" in f) == sorted(os.path.basename(atlas.live_clip_path(k)) for k in ("a1", "out")), made)
atlas.live_video = fake_small
atlas.make_live_small()
del made[:]
atlas.make_live_small()
check("a second pass makes nothing again and keeps them", made == [] and little in os.listdir(atlas.LIVE_DIR) and len(os.listdir(atlas.LIVE_DIR)) == 9, (made, os.listdir(atlas.LIVE_DIR)))
os.utime(blue, (1700000900, 1700000900))
atlas.make_live_small()
check("a cover that changed: the copy, the video, then the video small", made == [name, clip, little], made)


def fake_run(cmd, **more):
    ran.append(cmd)
    open(cmd[-1], "wb").write(b"v" * (5000 if cmd[cmd.index("-crf") + 1] == "21" else 50))
    return atlas.subprocess.CompletedProcess(cmd, 0, stderr=b"")


ran, real_run, atlas.subprocess.run = [], atlas.subprocess.run, fake_run
real_clip(blue, atlas.live_clip_path("a1"), ladder=[(600, 21), (600, 25)], most=1000)
atlas.subprocess.run = real_run
check("it is made of the video, never larger than that is, again when it is too big, and dated as the cover", len(ran) == 2 and all(video in c and "min(600,iw)" in " ".join(c) for c in ran)
      and os.path.getmtime(atlas.live_clip_path("a1")) == 1700000900 and os.path.getsize(atlas.live_clip_path("a1")) == 50, ran)
fake_small(blue, atlas.live_clip_path("a1"))


class FakeFfmpeg:
    """Takes the pictures as ffmpeg would, and writes a file that is large while its quality is high."""
    ran = []

    def __init__(self, cmd, **more):
        self.cmd, self.stdin, self.returncode = cmd, self, 0
        self.got = 0
        FakeFfmpeg.ran.append(self)

    def write(self, held):
        self.got += len(held)

    def communicate(self):
        open(self.cmd[-1], "wb").write(b"v" * (5000 if self.cmd[self.cmd.index("-crf") + 1] == "21" else 50))
        return b"", b""


atlas.live_small, atlas.live_video, atlas.live_clip, atlas.FFMPEG = real_small, real_video, real_clip, real_ffmpeg
try:
    from PIL import Image
    src, out = os.path.join(TMP, "for-video.webp"), os.path.join(TMP, "video", "a.mp4")
    frames = [Image.new("RGB", (96, 96), (30 * i, 255 - 30 * i, 128)) for i in range(8)]
    frames[0].save(src, "WEBP", save_all=True, append_images=frames[1:], duration=40, loop=0, lossless=True)
    os.utime(src, (1700000900, 1700000900))
    popen, atlas.subprocess.Popen = atlas.subprocess.Popen, FakeFfmpeg
    os.makedirs(os.path.dirname(out))
    atlas.video_of(src, out, ladder=[(1080, 21), (1080, 24)], most=1000)
    atlas.subprocess.Popen = popen
    args = [" ".join(r.cmd) for r in FakeFfmpeg.ran]
    check("a video gets every picture at the cover's own speed and size, and one too big is made again", len(args) == 2
          and all(r.got == 8 * 96 * 96 * 3 for r in FakeFfmpeg.ran) and all("-s 96x96 -r 25.00000 " in a and "scale=96:-2" in a for a in args)
          and "-crf 21" in args[0] and "-crf 24" in args[1], args)
    asked, real_of, real_cover = [], atlas.video_of, atlas.atlas_looks.cover_video
    atlas.video_of = lambda src, to: open(to, "wb").write(b"made here")
    atlas.atlas_looks.cover_video = lambda apple, artist, title, mine: asked.append((artist, title, len(mine))) or (b"Apple's own" if title == "First" else None)
    atlas.live_video(src, out, "Tall Houses", "First")
    held = open(out, "rb").read()
    check("Apple's own video of the cover is taken when it has one, by the cover's own pictures", held == b"Apple's own" and asked == [("Tall Houses", "First", 8)], (held, asked))
    check("it is dated as the cover is, and nothing half made is left", os.path.getmtime(out) == 1700000900 and os.listdir(os.path.dirname(out)) == ["a.mp4"])
    atlas.live_video(src, out, "Tall Houses", "Second")
    check("else one is made of the cover here", open(out, "rb").read() == b"made here")
    del asked[:]
    atlas.live_video(src, out)
    check("and Apple isn't asked about an album whose name isn't known", not asked and open(out, "rb").read() == b"made here", asked)
    atlas.video_of, atlas.atlas_looks.cover_video = real_of, real_cover
except ImportError:
    print("  skipped: handing pictures to ffmpeg needs Pillow")

try:
    from PIL import Image
    src, out = os.path.join(TMP, "moving.webp"), os.path.join(TMP, "small", "moving.webp")
    frames = [Image.new("RGB", (96, 96), (30 * i, 255 - 30 * i, 128)) for i in range(8)]
    frames[0].save(src, "WEBP", save_all=True, append_images=frames[1:], duration=40, loop=0, lossless=True)
    os.utime(src, (1700000900, 1700000900))
    def shape(path):
        with Image.open(path) as im:
            ms = 0
            for i in range(im.n_frames):
                im.seek(i)
                im.load()
                ms += im.info.get("duration") or 0
            return im.size, im.n_frames, ms

    atlas.live_small(src, out, ladder=[(48, 60, 1), (24, 30, 2)])
    check("the small copy is smaller, keeps every other frame, runs as long and still loops",
          shape(out) == ((48, 48), 4, 320) and os.path.getmtime(out) == 1700000900
          and open(out, "rb").read(21)[20] & 0x02 == 2 and not os.path.exists(out + ".tmp"), shape(out))
    atlas.live_small(src, out, ladder=[(48, 60, 1), (24, 30, 2)], most=1)
    check("one that comes out too big is made again smaller, with fewer frames, and runs as long", shape(out) == ((24, 24), 2, 320), shape(out))
    check("the recipe ends small and its name carries a version", atlas.LIVE_SMALL[0][0] == 400 and atlas.LIVE_SMALL[-1][0] <= 256
          and atlas.LIVE_SMALL_MAX == 2 * 1024 * 1024 and (".v%d.webp" % atlas.LIVE_SMALL_V) in name)
except ImportError:
    print("  skipped: making a real small copy needs Pillow")

print("Artists' English names (0.6.16)")
check("GET /api/lib: an artist with no English name gets an empty one", built["artists"][0][7:] == [""], built["artists"])
named = snapshot(ALBUMS, SONGS, [dict(WEEZER, name="草東沒有派對", en="No Party For Cao Dong")])
check("GET /api/lib: column 7 is the artist's English name", named["artists"][0][7] == "No Party For Cao Dong", named["artists"])
en = atlas.english_name
check("a sort name is the English name of a foreign name", en("草東沒有派對", "No Party For Cao Dong") == "No Party For Cao Dong"
      and en("ミフメイ", "mifumei") == "mifumei")
check("MusicBrainz's 'Last, First' reads the right way round", en("北谷光浩", "Kitadani, Mitsuhiro") == "Mitsuhiro Kitadani"
      and en("عمر سليمان", "Souleyman, Omar") == "Omar Souleyman")
check("a Latin name has none, whatever its sort name", en("Weezer", "Weezer, The") == "" and en("Kendrick Lamar", "Lamar, Kendrick") == "")
check("a sort name in the same script, or the name itself, isn't one", en("Молчат Дома", "Молчат Дома") == ""
      and en("宇多田ヒカル", "うただひかる") == "" and en("上山", "") == "")
SEP = "\\␀"
X = "11111111-1111-4111-8111-111111111111"
arts = {X: {"name": "草東沒有派對"}, atlas.hid("x", atlas.fold("上山")): {"name": "上山"},
        atlas.hid("x", atlas.fold("досвидошь")): {"name": "досвидошь"}, atlas.hid("x", atlas.fold("某人")): {"name": "某人"}}
rows = [
    {"artist": "草東沒有派對", "artist_sort": "No Party For Cao Dong", "mb_artistid": X},
    {"artist": "草東", "artists": "草東", "artists_sort": "NPFCD", "mb_artistids": X},
] + [{"artist": "草東沒有派對 feat. 某人", "artist_sort": "Joined, Credit", "mb_artistid": X}] * 3 + [
    {"artist": "草東沒有派對", "artist_sort": "No Party For Cao Dong", "mb_artistid": X},
    {"albumartist": "上山", "albumartist_sort": "", "albumartists": "上山", "albumartists_sort": ""},
    {"artist": "досвидошь, 某人", "artists": "досвидошь" + SEP + "某人", "artists_sort": "dosvidosh" + SEP},
    {"artist": "досвидошь", "artist_sort": ""},
]
names = atlas.artist_english_names(rows, arts, {})
check("names per artist: the most used sort name, a joined credit's left out", names[X] == "No Party For Cao Dong", names)
check("names per artist: an empty entry in a list keeps the list lined up", names[atlas.hid("x", atlas.fold("досвидошь"))] == "dosvidosh"
      and names[atlas.hid("x", atlas.fold("某人"))] == "", names)
check("names per artist: none set, none shown", names[atlas.hid("x", atlas.fold("上山"))] == "", names)
check("multi_raw keeps empty entries", atlas.multi_raw("a" + SEP + SEP + "b") == ["a", "", "b"] and atlas.multi_raw("") == [])

print("The library and the listens, apart")
LIS = {"ts": [1700000000, 1700000060, 1700000060, 1700009000], "ti": [0, -1, 1, 0], "to": [-1, 0, -1, -1],
       "outside": [["Peach Scone", "Hobo Johnson", "Peach Scone"]]}
calls = []
atlas.build_lib = lambda: calls.append(1) or {"v": atlas.LIB_V, "albums": [["a1"]], "tracks": [], "listens": json.loads(json.dumps(LIS))}
key = [(1.0, 2.0, 3.0)]
atlas.lib_key = lambda: key[0]
code, body, extra = atlas.api_lib(False)
lib = json.loads(body)
check("GET /api/lib has no listens, only how many", code == 200 and "listens" not in lib and lib["listensN"] == 4, lib)
code, body, lextra = atlas.api_lib(False, "listens")
packed = json.loads(body)
ts, t = [], 0
for d in packed["dt"]:
    t += d
    ts.append(t)
check("GET /api/listens: the gaps add back up to the timestamps", ts == LIS["ts"], packed["dt"])
check("and the rest is as it was", packed["ti"] == LIS["ti"] and packed["to"] == LIS["to"] and packed["outside"] == LIS["outside"])
check("built once for both", len(calls) == 1, calls)
code, body, gextra = atlas.api_lib(True)
check("gzipped when asked", gextra.get("Content-Encoding") == "gzip" and json.loads(gzip.decompress(body)) == lib)
check("each answer has its own ETag", len({extra["ETag"], lextra["ETag"], gextra["ETag"]}) == 3, (extra, lextra, gextra))
code, body, _ = atlas.api_lib(True, "lib", gextra["ETag"])
check("the same ETag back: 304, nothing sent", code == 304 and body == b"")
key[0] = (1.0, 2.0, 4.0)
code, body, extra2 = atlas.api_lib(True, "lib", gextra["ETag"])
check("after new listens: a new ETag and the whole thing", code == 200 and extra2["ETag"] != gextra["ETag"] and len(calls) == 2)

key[0] = (2.0, 2.0, 4.0)
atlas.build_lib = lambda: calls.append(1) or dict(built, listens=json.loads(json.dumps(LIS)))
code, body, pextra = atlas.api_past(True)
check("GET /api/listens?by=nd: gzipped, with an ETag of its own", code == 200 and pextra["Content-Encoding"] == "gzip" and json.loads(gzip.decompress(body))["s"] == [0, -1, 1, 0]
      and "past-" in pextra["ETag"], (code, pextra))
key[0] = (2.0, 2.0, 5.0)
check("  the library was put together again and nothing in it changed: still the same", atlas.api_past(True, pextra["ETag"])[0] == 304)
LIS["ts"].append(1700009300), LIS["ti"].append(0), LIS["to"].append(-1)
key[0] = (2.0, 2.0, 6.0)
code, body, _ = atlas.api_past(True, pextra["ETag"])
check("  a new listen: the whole of it", code == 200 and len(json.loads(gzip.decompress(body))["s"]) == 5, code)
key[0] = (1.0, 2.0, 5.0)

print("Through the server")
app = atlas.APP6_DIR
open(os.path.join(app, "index.html"), "w").write("<!DOCTYPE html><title>Atlas</title>")
open(os.path.join(app, "404.html"), "w").write('<!DOCTYPE html><html lang="en"><title>Nothing here · Atlas</title><h1>No song at this spot</h1>')
JS = ("console.log('Atlas');\n" * 400).encode()
open(os.path.join(app, "js", "core.js"), "wb").write(JS)
srv = atlas.ThreadingHTTPServer(("127.0.0.1", 0), atlas.Handler) if hasattr(atlas, "ThreadingHTTPServer") else None
if srv is None:
    import http.server
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), atlas.Handler)
threading.Thread(target=srv.serve_forever, daemon=True).start()
port = srv.server_address[1]


def get(path, headers=None):
    c = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
    c.request("GET", path, headers=headers or {})
    r = c.getresponse()
    return r.status, dict((k.lower(), v) for k, v in r.getheaders()), r.read()


code, h, body = get("/atlas/js/core.js", {"Accept-Encoding": "gzip, br"})
check("a script goes out gzipped", code == 200 and h.get("content-encoding") == "gzip" and gzip.decompress(body) == JS, (code, h))
check("and says it varies by encoding", h.get("vary") == "Accept-Encoding")
code2, h2, body2 = get("/atlas/js/core.js", {"Accept-Encoding": "gzip", "If-None-Match": h["etag"]})
check("asked again with its ETag: 304", code2 == 304 and body2 == b"", code2)
code, h, body = get("/atlas/js/core.js")
check("plain when gzip isn't asked for", code == 200 and "content-encoding" not in h and body == JS)
code, h, body = get("/atlas/somewhere-else")
check("a page that isn't there: Atlas's 404 page, status 404", code == 404 and h["content-type"].startswith("text/html") and b"No song at this spot" in body, (code, h))
code, h, body = get("/atlas/api/nothing")
check("an API address that isn't there: JSON 404", code == 404 and h["content-type"].startswith("application/json"), (code, h))
code, h, body = get("/atlas/js/missing.js")
check("a missing file: JSON 404, not the page", code == 404 and h["content-type"].startswith("application/json"), (code, h))
code, h, body = get("/atlas/api/lib", {"Accept-Encoding": "gzip"})
code2, h2, _ = get("/atlas/api/lib", {"Accept-Encoding": "gzip", "If-None-Match": h["etag"]})
check("GET /api/lib through the server: 200, then 304 with its ETag", code == 200 and code2 == 304 and h2.get("etag") == h["etag"], (code, code2))
gone = [get(u)[0] for u in ("/atlas/v5/", "/atlas/v5/index.html", "/atlas/api/ego?id=x", "/atlas/api/path?a=x&b=y", "/atlas/api/preview?id=1")]
check("the 0.5 app is gone: its page, its connections and its previews all answer 404", gone == [404] * 5, gone)
check("and nothing may play from outside any more", "dzcdn" not in atlas.CSP and "media-src 'self';" in atlas.CSP)
code, h, body = get("/atlas/live/a1.webp")
check("GET live/<album>.webp: the album's animated cover, whole", code == 200 and body == MOVING and h["content-type"] == "image/webp"
      and h["content-length"] == str(len(MOVING)) and h["cache-control"] == "no-cache", (code, h, len(body)))
code2, h2, body2 = get("/atlas/live/a1.webp", {"If-None-Match": h["etag"]})
check("asked again with its ETag: 304, nothing sent", code2 == 304 and body2 == b"", code2)
c = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
c.request("HEAD", "/atlas/live/a1.webp")
r = c.getresponse()
check("HEAD says how big it is and sends nothing", r.status == 200 and r.getheader("Content-Length") == str(len(MOVING)) and r.read() == b"")
codes = [get(u)[0] for u in ("/atlas/live/a2.webp", "/atlas/live/out.webp", "/atlas/live/other.webp", "/atlas/live/gone.webp",
                             "/atlas/live/a1", "/atlas/live/..%2Fa1.webp", "/atlas/live/")]
check("an album without one, a file outside the music folder, a file that isn't cover.webp, one that has gone: all 404", codes == [404] * 7, codes)
code, hs, body = get("/atlas/live/a1.webp?s=1")
check("GET live/<album>.webp?s=1: the small copy, with its own ETag", code == 200 and body == b"small copy of " + blue.encode()
      and hs["content-type"] == "image/webp" and hs["etag"] != h["etag"], (code, hs, body[:40]))
codes = [get(u)[0] for u in ("/atlas/live/a2.webp?s=1", "/atlas/live/out.webp?s=1", "/atlas/live/zz.webp?s=1", "/atlas/live/..%2Fa1.webp?s=1",
                             "/atlas/live/a1.v%d.webp?s=1" % atlas.LIVE_SMALL_V)]
check("no small copy for an album without an animated cover, or one whose cover is outside the music folder", codes == [404] * 5, codes)
code, hv, body = get("/atlas/live/a1.mp4")
check("GET live/<album>.mp4: the video, with an ETag of its own", code == 200 and body == b"small copy of " + blue.encode()
      and hv["content-type"] == "video/mp4" and get("/atlas/live/a1.mp4", {"If-None-Match": hv["etag"]})[0] == 304, (code, hv))
code, hv, part = get("/atlas/live/a1.mp4", {"Range": "bytes=6-9"})
check("and the part of it a player asks for", code == 206 and part == body[6:10] and hv["content-range"] == "bytes 6-9/%d" % len(body), (code, hv, part))
os.remove(video)
code, hs, _ = get("/atlas/live/a1.mp4?s=1")
check("GET live/<album>.mp4?s=1: the video small, which is another file", code == 200 and hs["content-type"] == "video/mp4", (code, hs))
os.remove(atlas.live_clip_path("a1"))
check("  not made yet: 404", get("/atlas/live/a1.mp4?s=1")[0] == 404)
codes = [get(u)[0] for u in ("/atlas/live/a1.mp4", "/atlas/live/a2.mp4", "/atlas/live/out.mp4", "/atlas/live/..%2Fa1.mp4", "/atlas/live/" + clip)]
check("no video yet, an album without one, one outside the music folder: all 404", codes == [404] * 5, codes)
os.remove(small)
code, hs, body = get("/atlas/live/a1.webp?s=1")
check("a small copy that isn't made yet: 404, and the big cover is not sent in its place", code == 404 and b"no small copy yet" in body, (code, body))
check("Atlas's own files are not served: the old data folder's address, the library file, the list of animated covers",
      [get(u)[0] for u in ("/atlas/data/index.json", "/atlas/data/live.json", "/atlas/lib.json", "/atlas/live.json")] == [404] * 4)
code, h, body = get("/atlas/api/listens", {"Accept-Encoding": "gzip"})
check("GET /api/listens through the server", code == 200 and "dt" in json.loads(gzip.decompress(body)))
code, h, body = get("/atlas/api/listens?by=nd")
check("  and with Navidrome's ids", code == 200 and {"dt", "s", "songs", "albums", "artists", "outside", "own", "families"} <= set(json.loads(body)), body[:200])
code, h, body = get("/atlas/api/audiomuse/clustering")
am = json.loads(body)
check("GET /api/audiomuse/clustering without AudioMuse: 200, running null and why", code == 200 and am.get("running") is None and am.get("why"), am)
atlas._amc.update(t=__import__("time").time(), v={"running": True, "since": 1, "finished": 0})
code, h, body = get("/atlas/api/audiomuse/clustering")
check("and what Atlas read, for 5 seconds", json.loads(body) == {"running": True, "since": 1, "finished": 0}, body)
print("The switch for old plays (ndhistory1)")
def plays(body=None):
    c = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
    c.request("POST" if body is not None else "GET", "/atlas/api/plays", body, {"Content-Type": "application/json"} if body is not None else {})
    r = c.getresponse()
    return r.status, json.loads(r.read())
atlas.change_settings(lambda s: s.update(listenbrainz="somebody"))
check("on unless Joey says otherwise", plays()[1]["on"] is True, plays())
code, v = plays('{"on": false}')
check("off is kept, and nothing else in the settings changes", code == 200 and v["on"] is False and atlas.settings() == {"listenbrainz": "somebody", "plays_off": True}, (v, atlas.settings()))
check("and what Doctor hadn't sent is taken back", json.load(open(os.path.join(HOME, "nd-plays", "now.json")))["plays"] == [])
check("anything but true or false is refused", [plays(b)[0] for b in ('{}', '{"on": 1}', '[]', 'x')] == [400] * 4)
check("on again", plays('{"on": true}')[1]["on"] is True and atlas.settings() == {"listenbrainz": "somebody"})
check("the batches and the copies of Navidrome's database are not served", [get("/atlas/nd-plays/" + f)[0] for f in ("now.json", "state.json")] == [404] * 2)
srv.shutdown()

shutil.rmtree(TMP, ignore_errors=True)
print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)

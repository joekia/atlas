"""How Atlas serves the app (server/atlas.py: build_lib, api_lib, last_played, Handler.file,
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

print("The disambiguation, per album (0.6.13)")
os.makedirs(os.path.join(atlas.DATA_DIR, "album"), exist_ok=True)
json.dump({"albums": [["a1", "Weezer", "Weezer", "ar1"], ["a2", "Pinkerton", "Weezer", "ar1"]],
           "artists": [["ar1", "Weezer", 0, 0, 1, None, 0]], "people": [], "families": []},
          open(os.path.join(atlas.DATA_DIR, "index.json"), "w"))
json.dump({}, open(os.path.join(atlas.DATA_DIR, "home.json"), "w"))
json.dump({"key": "a1", "year": 1994, "dis": "blue album", "tracks": []}, open(os.path.join(atlas.DATA_DIR, "album", "a1.json"), "w"))
json.dump({"key": "a2", "year": 1996, "en": "The Servile", "tracks": [
    {"k": "t1", "t": "醜", "n": 1, "en": "Grisly Me"}, {"k": "t2", "t": "Intro", "n": 2}]},
    open(os.path.join(atlas.DATA_DIR, "album", "a2.json"), "w"))
built = atlas.build_lib()
rows = {r[0]: r for r in built["albums"]}
check("GET /api/lib: column 15 is the disambiguation, after last played",
      [len(r) for r in built["albums"]] == [18, 18] and rows["a1"][14] == 0 and rows["a1"][15] == "blue album" and rows["a2"][15] == "",
      built["albums"])
print("English names (0.6.15)")
trows = {r[0]: r for r in built["tracks"]}
check("GET /api/lib: column 16 is the album's English name", rows["a2"][16] == "The Servile" and rows["a1"][16] == "", built["albums"])
check("GET /api/lib: a song's English name is its column 11", [len(r) for r in built["tracks"]] == [12, 12]
      and trows["t1"][11] == "Grisly Me" and trows["t2"][11] == "", built["tracks"])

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
json.dump({"key": "a1", "year": 1994, "dis": "blue album", "live": 1, "tracks": []}, open(os.path.join(atlas.DATA_DIR, "album", "a1.json"), "w"))
check("GET /api/lib: and 1 for an album that has one", {r[0]: r[17] for r in atlas.build_lib()["albums"]} == {"a1": 1, "a2": 0})
json.dump({"key": "a1", "year": 1994, "dis": "blue album", "tracks": []}, open(os.path.join(atlas.DATA_DIR, "album", "a1.json"), "w"))
outside = os.path.join(TMP, "elsewhere")
os.makedirs(outside)
open(os.path.join(outside, "cover.webp"), "wb").write(MOVING)
open(os.path.join(MUSIC, "Weezer/Weezer/notes.webp"), "wb").write(MOVING)
json.dump({"a1": blue, "out": os.path.join(outside, "cover.webp"), "other": os.path.join(MUSIC, "Weezer/Weezer/notes.webp"),
           "gone": os.path.join(MUSIC, "Weezer/Make Believe/cover.webp")}, open(atlas.LIVE_FILE, "w"))

print("Small copies of the animated covers (0.6.22)")
real_small, made = atlas.live_small, []


def fake_small(src, dst):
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
atlas.live_small = real_small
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
check("GET /api/lib: an artist row from before 0.6.16 gets an empty English name", built["artists"][0][7:] == [""], built["artists"])
json.dump({"albums": [["a1", "醜奴兒", "草東沒有派對", "ar1"]], "artists": [["ar1", "草東沒有派對", 0, 0, 1, None, 0, "No Party For Cao Dong"]],
           "people": [], "families": []}, open(os.path.join(atlas.DATA_DIR, "index.json"), "w"))
check("GET /api/lib: column 7 is the artist's English name", atlas.build_lib()["artists"][0][7] == "No Party For Cao Dong")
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
os.remove(small)
code, hs, body = get("/atlas/live/a1.webp?s=1")
check("a small copy that isn't made yet: 404, and the big cover is not sent in its place", code == 404 and b"no small copy yet" in body, (code, body))
check("the list of animated covers is not in the folder Atlas serves", not atlas.LIVE_FILE.startswith(atlas.DATA_DIR + os.sep)
      and get("/atlas/data/live.json")[0] == 404)
code, h, body = get("/atlas/api/listens", {"Accept-Encoding": "gzip"})
check("GET /api/listens through the server", code == 200 and "dt" in json.loads(gzip.decompress(body)))
code, h, body = get("/atlas/api/audiomuse/clustering")
am = json.loads(body)
check("GET /api/audiomuse/clustering without AudioMuse: 200, running null and why", code == 200 and am.get("running") is None and am.get("why"), am)
atlas._amc.update(t=__import__("time").time(), v={"running": True, "since": 1, "finished": 0})
code, h, body = get("/atlas/api/audiomuse/clustering")
check("and what Atlas read, for 5 seconds", json.loads(body) == {"running": True, "since": 1, "finished": 0}, body)
srv.shutdown()

shutil.rmtree(TMP, ignore_errors=True)
print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)

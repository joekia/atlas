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
      [len(r) for r in built["albums"]] == [17, 17] and rows["a1"][14] == 0 and rows["a1"][15] == "blue album" and rows["a2"][15] == "",
      built["albums"])
print("English names (0.6.15)")
trows = {r[0]: r for r in built["tracks"]}
check("GET /api/lib: column 16 is the album's English name", rows["a2"][16] == "The Servile" and rows["a1"][16] == "", built["albums"])
check("GET /api/lib: a song's English name is its column 11", [len(r) for r in built["tracks"]] == [12, 12]
      and trows["t1"][11] == "Grisly Me" and trows["t2"][11] == "", built["tracks"])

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

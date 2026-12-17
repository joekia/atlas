"""Folders of playlists (folders1): GET and POST /api/playlist-folders in server/atlas.py, asked over HTTP.

  python3 tests/test_folders.py

Standard library only.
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
TMP = tempfile.mkdtemp(prefix="atlas-folders-test-")
HOME = os.path.join(TMP, "atlas")
os.makedirs(os.path.join(HOME, "app6"))
os.environ.update(ATLAS_HOME=HOME, ATLAS_DOCTOR_DIR=os.path.join(TMP, "doctor"), ATLAS_TMP=os.path.join(TMP, "tmp"))
spec = importlib.util.spec_from_file_location("atlas", os.path.join(ROOT, "server", "atlas.py"))
atlas = importlib.util.module_from_spec(spec)
try:
    spec.loader.exec_module(atlas)
except SyntaxError as e:
    print("  skipped: server/atlas.py needs a newer Python than %d.%d (%s)" % (sys.version_info[0], sys.version_info[1], e))
    sys.exit(0)

bad = []


def check(what, ok):
    print("  %s %s" % ("ok  " if ok else "BAD ", what))
    if not ok:
        bad.append(what)


handler = next(v for v in vars(atlas).values() if isinstance(v, type) and issubclass(v, atlas.BaseHTTPRequestHandler) and v is not atlas.BaseHTTPRequestHandler)
srv = atlas.ThreadingHTTPServer(("127.0.0.1", 0), handler)
threading.Thread(target=srv.serve_forever, daemon=True).start()


def ask(method, body=None, headers=None):
    c = http.client.HTTPConnection("127.0.0.1", srv.server_address[1], timeout=10)
    c.request(method, "/atlas/api/playlist-folders", body if body is None or isinstance(body, bytes) else json.dumps(body), headers or {})
    r = c.getresponse()
    raw = r.read()
    c.close()
    try:
        return r.status, json.loads(raw)
    except ValueError:
        return r.status, raw


F = os.path.join(HOME, "playlist-folders.json")
one = {"id": "a", "name": "Moods", "parent": None}
two = {"id": "b", "name": "Night", "parent": "a"}

check("before any folder: an empty set, version 0", ask("GET") == (200, {"v": 0, "folders": [], "in": {}}))
check("a first save is kept as version 1", ask("POST", {"v": 0, "folders": [one, two], "in": {"pl1": "b"}}) == (200, {"v": 1, "folders": [one, two], "in": {"pl1": "b"}}))
check("and handed out again", ask("GET")[1]["in"] == {"pl1": "b"})
code, got = ask("POST", {"v": 0, "folders": [], "in": {}})
check("a save that started from an older version changes nothing and gets the newer one", code == 409 and got["v"] == 1 and len(got["folders"]) == 2 and ask("GET")[1] == got)
check("true is not version 1", ask("POST", {"v": True, "folders": [], "in": {}})[0] == 409)
code, got = ask("POST", {"v": 1, "folders": [dict(two, parent=None, name="  Late \n night ", extra=1), one], "in": {}, "more": 1})
check("order is kept, names are tidied, what doesn't belong is left out", (code, got) == (200, {"v": 2, "folders": [{"id": "b", "name": "Late night", "parent": None}, one], "in": {}}))
with open(os.path.join(HOME, "playlist-folders.prev.json"), encoding="utf-8") as f:
    check("the one before stays beside it", json.load(f)["v"] == 1)

now = ask("GET")
deep = [{"id": "d%d" % i, "name": "x", "parent": "d%d" % (i - 1) if i else None} for i in range(9)]
for what, body in [
    ("a folder inside itself", {"folders": [dict(one, parent="a")], "in": {}}),
    ("two inside each other", {"folders": [dict(one, parent="b"), two], "in": {}}),
    ("a parent that isn't there", {"folders": [two], "in": {}}),
    ("a parent that isn't a name", {"folders": [dict(one, parent=["a"])], "in": {}}),
    ("two with one id", {"folders": [one, one], "in": {}}),
    ("an id with a slash", {"folders": [dict(one, id="../a")], "in": {}}),
    ("no name", {"folders": [dict(one, name="  ")], "in": {}}),
    ("a name that is too long", {"folders": [dict(one, name="x" * 201)], "in": {}}),
    ("nine deep", {"folders": deep, "in": {}}),
    ("too many", {"folders": [dict(one, id="f%d" % i) for i in range(501)], "in": {}}),
    ("a playlist in a folder that isn't there", {"folders": [one], "in": {"pl1": "z"}}),
    ("a playlist in a list", {"folders": [one], "in": {"pl1": ["a"]}}),
    ("no folders at all", {"in": {}}),
]:
    code, got = ask("POST", dict(body, v=2))
    check("refused: " + what, code == 400 and bool(got.get("error")))
check("eight deep is fine", atlas.folders_clean({"folders": deep[:8], "in": {}})[0] == deep[:8])
check("not JSON, a list, or nothing: refused", [ask("POST", b)[0] for b in (b"{", b"[]", b"")] == [400, 400, 400])
check("from a page on another site: refused", ask("POST", {"v": 2, "folders": [], "in": {}}, {"Sec-Fetch-Site": "cross-site"})[0] == 403)
check("none of those changed anything", ask("GET") == now)

codes = []
threads = [threading.Thread(target=lambda: codes.append(ask("POST", {"v": 2, "folders": [one], "in": {}})[0])) for _ in range(8)]
[t.start() for t in threads]
[t.join() for t in threads]
check("of eight saves at once from one version, one is kept", sorted(codes) == [200] + [409] * 7)

with open(F, "w", encoding="utf-8") as f:
    f.write('{"v": 3, "fold')
check("a file that can't be read is said, never shown as no folders", ask("GET")[0] == 500)
check("and is not written over", ask("POST", {"v": 0, "folders": [], "in": {}})[0] == 500 and open(F, encoding="utf-8").read() == '{"v": 3, "fold')

srv.shutdown()
shutil.rmtree(TMP, ignore_errors=True)
if bad:
    print("FAILED: %d" % len(bad))
    sys.exit(1)
print("  folders of playlists: all fine")

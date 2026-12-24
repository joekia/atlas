"""From here to there (way1): what may be asked for, and what Atlas answers before there is anything to go by.

  python3 tests/test_way.py

Standard library only: the numbers (which songs lie between two others) are in tests/way_sound.py, which
tools/nas-check.sh runs in Atlas's image.
"""
import http.client
import importlib.util
import json
import os
import shutil
import sys
import tempfile
import threading
from http.server import ThreadingHTTPServer

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "server"))
import atlas_way as W  # noqa: E402

bad = []


def check(what, ok, more=""):
    print("  %s %s%s" % ("ok  " if ok else "BAD ", what, "" if ok or more == "" else "  %s" % (more,)))
    if not ok:
        bad.append(what)


# ---- the question
two = {"from": "a", "to": "b"}
check("two songs are enough", W.question(two) == ("a", "b", W.COUNT, None, [], None), W.question(two))
check("the ends may be left out of what is kept", W.question(dict(two, keep=[None, "x", None, None]))[5] == ["a", "x", None, "b"])
check("two kept songs are a question too: how large is the step", W.question(dict(two, keep=["a", "b"]))[5] == ["a", "b"])
check("3 to 60 songs", [W.question(dict(two, count=n))[2] for n in (-1, 2, 3, 60, 61)] == [3, 3, 3, 60, 60])

# ---- asked over HTTP before there are songs
TMP = tempfile.mkdtemp(prefix="atlas-way-test-")
os.makedirs(os.path.join(TMP, "atlas", "app6"))
os.environ.update(ATLAS_HOME=os.path.join(TMP, "atlas"), ATLAS_DOCTOR_DIR=os.path.join(TMP, "doctor"), ATLAS_TMP=os.path.join(TMP, "tmp"),
                  ATLAS_ND_DB=os.path.join(TMP, "navidrome.db"))
spec = importlib.util.spec_from_file_location("atlas", os.path.join(ROOT, "server", "atlas.py"))
atlas = importlib.util.module_from_spec(spec)
try:
    spec.loader.exec_module(atlas)
except SyntaxError as e:
    print("  skipped the server: server/atlas.py needs a newer Python than %d.%d (%s)" % (sys.version_info[0], sys.version_info[1], e))
    atlas = None
if atlas:
    check("the way has the songs of Talk a vibe, not its own", atlas.WAY.vibe is atlas.VIBE and "numpy" not in sys.modules)
    lines = []
    atlas.WAY.log = atlas.VIBE.log = lambda *a: lines.append(" ".join(map(str, a)))
    httpd = ThreadingHTTPServer(("127.0.0.1", 0), atlas.Handler)
    threading.Thread(target=httpd.serve_forever, daemon=True).start()

    def ask(method, body=None, **headers):
        con = http.client.HTTPConnection("127.0.0.1", httpd.server_port, timeout=20)
        con.request(method, "/atlas/api/way", body if body is None or isinstance(body, str) else json.dumps(body), headers)
        r = con.getresponse()
        return r.status, json.loads(r.read())
    code, d = ask("GET")
    check("before the first build it says so", code == 200 and d["ready"] is False and "next builds" in d["why"], d)
    code, d = ask("POST", two)
    check("and answers a question with that", code == 503 and "next builds" in d["error"], (code, d))
    for body in ("{", [], {}, "null", {"from": "a"}, {"from": 1, "to": "b"}, {"from": "a", "to": None}, {"from": "a", "to": "\ud800"}, dict(two, count="5"), dict(two, count=True),
                 dict(two, count=2.5), dict(two, minutes=0), dict(two, minutes=True), dict(two, minutes=-3), dict(two, minutes=5000), '{"from": "a", "to": "b", "minutes": NaN}',
                 {**two, "not": "x"}, {**two, "not": [1]}, {**two, "not": ["x"] * 5001}, dict(two, keep=[]), dict(two, keep=["a"]), dict(two, keep=["b", None, "a"]),
                 dict(two, keep=["a", 5, "b"]), dict(two, keep=[None] * 61), dict(two, keep="abc")):
        check("%s is refused" % (json.dumps(body)[:60] if not isinstance(body, str) else body), ask("POST", body)[0] == 400, ask("POST", body))
    check("another site can't ask", ask("POST", two, Origin="https://example.org")[0] == 403)
    os.makedirs(os.path.join(TMP, "atlas", "vibe"))
    open(os.path.join(TMP, "atlas", "vibe", "songs.npz"), "w").close()
    code, d = ask("POST", two)
    check("a file that can't be read is an error with words, not a crash", code == 503 and d["error"].endswith((".", "why.")) and lines, (code, d))
    httpd.shutdown()
shutil.rmtree(TMP, ignore_errors=True)
print("%d wrong" % len(bad) if bad else "The way is asked for as it should be.")
sys.exit(1 if bad else 0)

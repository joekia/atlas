"""The whole album (wholealbum1): which songs of a release are missing, and how they stand on the wishlist.

  python3 tests/test_whole_album.py

Doctor lines a release's songs up with the files (lined_up in doctor/library_doctor.py), asks MusicBrainz in the background for a release
nobody looked up yet, and hands an album's songs to Atlas (whole in doctor/doctor_album.py). Atlas adds the wishlist (album_behind in
server/atlas.py). beets, Navidrome, MusicBrainz and Doctor are made up. Standard library only.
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
import time
import types
import unicodedata
from collections import defaultdict

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "tests"))
from pyextract import lift  # noqa: E402

TMP = tempfile.mkdtemp(prefix="whole-album-test-")
bad = []


def check(what, ok, got=""):
    print("  %s %s%s" % ("ok  " if ok else "BAD ", what, "" if ok else "  %s" % (got,)))
    if not ok:
        bad.append(what)


DOCTOR = os.path.join(ROOT, "doctor", "library_doctor.py")
source = open(DOCTOR, encoding="utf-8").read()
asked, saved, ANSWERS = [], [], {}


def fetch(mbid):
    asked.append(mbid)
    got = ANSWERS[mbid]
    if isinstance(got, Exception):
        raise got
    return got


ns = {"re": re, "unicodedata": unicodedata, "defaultdict": defaultdict, "threading": threading, "time": time, "mb_cache": lambda: CACHE,
      "mb_save": lambda: saved.append(1), "_mb_lock": threading.Lock(), "MB_AGAIN": 600,
      "_mb": {"cache": None, "queue": [], "busy": False, "last": 0.0, "errors": {}, "failed": {}}}
CACHE = {}
for name in ("TAKE", "UNHEARD"):
    exec(re.search(r"^%s = .*$" % name, source, re.M).group(0), ns)
lift(DOCTOR, ["norm", "song_title", "tracklist", "lined_up", "completeness", "mb_old", "mb_release", "mb_prefetch", "api_missing_titles"], ns)
ns["mb_fetch"] = fetch
mb = ns["_mb"]


def track(pos, title, ms=200000, **more):
    return dict({"id": "t-%s" % title, "pos": pos, "number": str(pos), "title": title, "length": ms, "artist": "Kites", "rec": "r-%s" % title, "video": False}, **more)


def release(*media, **more):
    return dict({"title": "Low Tide", "artist": "Kites", "v": 2, "media": [
        {"position": n + 1, "format": kind, "title": "", "tracks": tracks} for n, (kind, tracks) in enumerate(media)]}, **more)


def song(sid, title, disc=1, at=1, of=3, discs=1, **more):
    return dict({"id": sid, "title": title, "disc": disc, "track": at, "tracktotal": of, "disctotal": discs, "length": 200.0, "exists": True,
                 "mb_trackid": "r-" + title, "mb_releasetrackid": "t-" + title}, **more)


def lined(its, rel):
    rows, extras = ns["lined_up"](its, rel)
    return [(r["title"], r["item"] and r["item"]["id"]) for r in rows], [i["id"] for i in extras]


print("Which file is which song")
three = release(("CD", [track(1, "Alpha"), track(2, "Beta"), track(3, "Gamma")]))
check("by MusicBrainz's number of the track", lined([song(1, "Beta", at=2)], three) == ([("Alpha", None), ("Beta", 1), ("Gamma", None)], []))
bought = [song(1, "Alpha", mb_releasetrackid="4aawyAB9vmqN3uQ7FjRGTy", mb_trackid=""), song(2, "Beta (2011 Remaster)", at=7, mb_releasetrackid="x", mb_trackid="")]
check("a file that was matched elsewhere, by its title", lined(bought, three) == ([("Alpha", 1), ("Beta", 2), ("Gamma", None)], []), lined(bought, three))
check("  tracklist alone would call both missing", [r["item"] for r in ns["tracklist"](bought, three)[0]] == [None] * 3)
check("the same recording under another name", lined([song(1, "Other", at=9, mb_releasetrackid="x", mb_trackid="r-Gamma")], three)[0][2] == ("Gamma", 1))
other = [song(1, "\u963f\u5c14\u6cd5", at=1, length=201.5, mb_releasetrackid="x", mb_trackid="y")]
check("the same place and as long, in another script", lined(other, three)[0][0] == ("Alpha", 1))
check("  the same place and not as long is another song", lined([dict(other[0], length=260.0)], three) == ([("Alpha", None), ("Beta", None), ("Gamma", None)], [1]))
twice = release(("CD", [track(1, "Alpha"), track(2, "Alpha (live)"), track(3, "Skit"), track(4, "Skit", id="t-2")]))
got = lined([song(1, "Alpha (Live)", at=1, mb_releasetrackid="x", mb_trackid=""), song(2, "Skit", at=4, mb_releasetrackid="y", mb_trackid="")], twice)
check("a live take isn't the song, and of two with one name the one at its place", got == ([("Alpha", None), ("Alpha (live)", 1), ("Skit", None), ("Skit", 2)], []), got)
check("a file goes on one row only", [x for x in lined([song(1, "Skit", at=9, mb_releasetrackid="y", mb_trackid="")], twice)[0] if x[1]] == [("Skit", 1)])
check("a song that is on no row stays over", lined([song(1, "Omega", at=9)], three)[1] == [1])
film = release(("CD", [track(1, "Alpha")]), ("DVD-Video", [track(1, "Alpha on film")]), ("Digital Media", [track(1, "Beta", video=True), track(2, "[data track]"), track(3, "Gamma", id="g")]))
check("no videos, nothing of a DVD and no data track", [x[0] for x in lined([song(1, "Alpha")], film)[0]] == ["Alpha", "Gamma"], lined([song(1, "Alpha")], film))
check("  but one that is there", ("Beta", 2) in lined([song(2, "Beta", disc=3)], film)[0])
check("Fixes names the same ones", ns["api_missing_titles"](three, bought) == (["Gamma"], 3))
check("what was kept before has no recordings, and lines up all the same", lined([song(1, "Beta", at=2)], json.loads(json.dumps(three).replace('"rec"', '"x"').replace('"video"', '"y"')))[0][1] == ("Beta", 1))

print("Asking MusicBrainz, in the background")


def quiet():
    until = time.time() + 5
    while mb["busy"] and time.time() < until:
        time.sleep(0.005)


ANSWERS.update(a=three, b=three, c=OSError("HTTP Error 404: Not Found"), old=dict(three, v=2))
ns["mb_prefetch"](["a", "b", "a"])
quiet()
check("each once, and kept", asked == ["a", "b"] and set(CACHE) == {"a", "b"} and not mb["busy"], asked)
ns["mb_prefetch"](["a", "b"])
quiet()
check("one that is known isn't asked again", asked == ["a", "b"])
CACHE["old"] = {k: v for k, v in three.items() if k != "v"}
check("what was kept before counts until it is asked once more", ns["mb_release"]("old", fetch=False) is CACHE["old"] and ns["mb_old"](CACHE["old"]))
ns["mb_prefetch"](["old"])
quiet()
check("  and then no more", asked[2:] == ["old"] and not ns["mb_old"](CACHE["old"]))
CACHE["gone"], ANSWERS["gone"] = {"media": [], "title": "x"}, OSError("timed out")
ns["mb_prefetch"](["gone", "c"])
quiet()
check("one it doesn't give stays as it was", CACHE["gone"]["title"] == "x" and "c" not in CACHE and set(mb["errors"]) == {"gone", "c"}, mb["errors"])
del asked[:]
ns["mb_prefetch"](["c"])
ns["mb_prefetch"](["c"], first=True)
quiet()
check("  and isn't asked again at once, not even for somebody who looks", asked == [], asked)
mb["failed"]["c"] -= 601
ns["mb_prefetch"](["c"])
check("  nor later by itself", asked == [] and not mb["busy"], asked)
ns["mb_prefetch"](["c"], first=True)
quiet()
check("  after ten minutes it is, for somebody who looks", asked == ["c"], asked)
mb["busy"] = True                       # somebody else's turn
mb["queue"] = ["p", "q"]
ns["mb_prefetch"](["q", "r"])
check("what comes later waits behind, and nothing is dropped", mb["queue"] == ["p", "q", "r"], mb["queue"])
ns["mb_prefetch"](["r"], first=True)
check("the album somebody has open goes first", mb["queue"] == ["r", "p", "q"], mb["queue"])
mb.update(busy=False, queue=[], errors={}, failed={})

print("What Doctor says of an album")
spec = importlib.util.spec_from_file_location("doctor_album", os.path.join(ROOT, "doctor", "doctor_album.py"))
al = importlib.util.module_from_spec(spec)
spec.loader.exec_module(al)
MBID = "11111111-2222-3333-4444-555555555555"


def album(mbid, *songs, elsewhere=None):
    """What whole() answers for an album of these songs. elsewhere: {song: Navidrome's number} of those it shows on another album."""
    elsewhere = elsewhere or {}
    a = types.SimpleNamespace(id=548, album="Low Tide", albumartist="Kites", year=1999, mb_albumid=mbid, mb_releasegroupid="rg-1", items=lambda: list(songs))
    al.on_page = lambda nd: (a, {str(i["id"]): "nd%d" % i["id"] for i in songs if i["id"] not in elsewhere}, [i for i in songs if i["id"] in elsewhere])
    al.in_navidrome = lambda rest: {str(i["id"]): elsewhere[i["id"]] for i in rest if elsewhere[i["id"]]}
    code, got = al.get("abc/songs", "")
    return got if code == 200 else (code, got)


al.D = lambda: types.SimpleNamespace(song_facts=lambda i: i, **{k: ns[k] for k in ("mb_release", "mb_old", "mb_prefetch", "completeness", "lined_up", "_mb")})
CACHE.clear()
del asked[:]
CACHE[MBID] = three
got = album(MBID, song(2, "Beta", at=2), song(9, "Omega", at=4))
check("the release's songs, and which are here", got["state"] == "known" and [(r["no"], r["title"], r["here"], r["song"]) for r in got["rows"]]
      == [(1, "Alpha", False, None), (2, "Beta", True, "nd2"), (3, "Gamma", False, None)], got)
check("  what the wishlist wants to know of them", got["rows"][0] == {"disc": 1, "no": 1, "title": "Alpha", "artist": "Kites", "ms": 200000, "recording": "r-Alpha",
                                                                    "here": False, "song": None, "apart": False} and (got["aid"], got["release"]) == (548, {"id": MBID, "group": "rg-1"}), got)
check("  a song that is on no track of it", got["others"] == ["nd9"], got)
got = album(MBID, song(1, "Alpha"), song(2, "Beta", at=2), song(3, "Gamma", at=3), elsewhere={2: "nd77", 3: None})
check("one that Navidrome has on another album, and one it hasn't read yet, aren't missing",
      [(r["here"], r["song"], r["apart"]) for r in got["rows"]] == [(True, "nd1", False), (True, "nd77", True), (True, None, False)], got)
got = album(MBID, song(1, "Alpha", exists=False), song(2, "Beta", at=2))
check("a file that is gone from the disk is missing", [r["here"] for r in got["rows"]] == [False, True, False], got)
two = release(("CD", [track(1, "Alpha"), track(2, "Beta")]), ("CD", [track(1, "Gamma"), track(2, "Delta")]))
CACHE[MBID] = two
check("the numbers start again on a disc", [r["no"] for r in album(MBID, song(1, "Alpha"), song(3, "Gamma", disc=2, at=1))["rows"]] == [1, 2, 1, 2])
check("  unless the files count through", [r["no"] for r in album(MBID, song(1, "Alpha"), song(3, "Gamma", disc=2, at=3))["rows"]] == [1, 2, 3, 4])
check("nothing was asked for what is known", asked == [] and mb["queue"] == [])
CACHE.clear()
got = album(MBID, *(song(n, t, at=n) for n, t in ((1, "Alpha"), (2, "Beta"), (3, "Gamma"))))
check("an album that is whole by its own numbers isn't looked up", (got["state"], got["rows"]) == ("whole", []) and asked == [], got)
ANSWERS[MBID] = three
got = album(MBID, song(1, "Alpha"))
check("one that isn't is, and the page doesn't wait for it", (got["state"], got["rows"]) == ("looking", []), got)
quiet()
check("  the next time it is there", album(MBID, song(1, "Alpha"))["state"] == "known" and asked == [MBID], asked)
CACHE.clear()
ANSWERS[MBID] = OSError("HTTP Error 404: Not Found")
album(MBID, song(1, "Alpha"))
quiet()
got = album(MBID, song(1, "Alpha"))
check("one that MusicBrainz doesn't have any more", (got["state"], got["why"]) == ("failed", "MusicBrainz doesn't have this release any more."), got)
mb["errors"][MBID] = "timed out"
check("  or that it didn't give", album(MBID, song(1, "Alpha"))["why"] == "MusicBrainz doesn't answer right now.")
for what, mbid in (("no release", ""), ("Spotify's", "4aawyAB9vmqN3uQ7FjRGTy")):
    got = album(mbid, song(1, "Alpha"))
    check("%s: it says so" % what, (got["state"], got["release"], got["rows"]) == ("none", None, []), got)


def nobody(nd):
    raise al.No("Navidrome doesn't have this album any more.", "gone", 404)


al.on_page = nobody
check("an album that is gone", al.get("abc/songs", "") == (404, {"ok": False, "why": "gone", "msg": "Navidrome doesn't have this album any more."}), al.get("abc/songs", ""))

print("With the wishlist, in Atlas")
HOME = os.path.join(TMP, "atlas")
os.makedirs(HOME)
WANTED, CALLS = {}, []


class Doctor(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        CALLS.append(self.path)
        code, body = WANTED.get(self.path, (404, b'{"ok": false, "why": "unknown", "msg": "Doctor doesn\'t know that."}'))
        self.send_response(code)
        self.end_headers()
        self.wfile.write(body if isinstance(body, bytes) else json.dumps(body).encode())

    def log_message(self, *a):
        pass


fake = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Doctor)
threading.Thread(target=fake.serve_forever, daemon=True).start()
os.environ.update(ATLAS_HOME=HOME, ATLAS_DOCTOR_DIR=os.path.join(TMP, "doctor"), ATLAS_DOCTOR_URL="http://127.0.0.1:%d/doctor" % fake.server_address[1])
spec = importlib.util.spec_from_file_location("atlas", os.path.join(ROOT, "server", "atlas.py"))
atlas = importlib.util.module_from_spec(spec)
try:
    spec.loader.exec_module(atlas)
except SyntaxError as e:
    print("  skipped: server/atlas.py needs a newer Python than %d.%d (%s)" % (sys.version_info[0], sys.version_info[1], e))
    sys.exit(bool(bad))
atlas.log = lambda *a: None
REC = ["aaaaaaaa-0000-0000-0000-00000000000%d" % n for n in range(6)]
GROUP = "bbbbbbbb-0000-0000-0000-000000000001"
f, n = atlas.fold, atlas.norm_title
LIB = {"t1": ["Beta", "Kites", "ar1", "rock", "a548", None], "t2": ["Delta", "Kites", "ar1", "rock", "a9", None], "t3": ["Gamma", "Kites", "ar1", "rock", "a9", None]}
json.dump({"t": LIB, "rec": {REC[1]: "t1", REC[3]: "t2"}, "rg": {GROUP: "a548"}, "albums": {"a548": ["Low Tide", "Kites"], "a9": ["The Best of Kites", "Kites"]},
           "nd": {"t1": "nd1", "t2": "nd2", "t3": "nd3"}, "at": {f(v[1]) + "|" + n(v[0]): k for k, v in LIB.items()}}, open(os.path.join(HOME, "match.json"), "w"))
json.dump({"albums": [["a548"] + [None] * 12 + ["alb-1"], ["a9"] + [None] * 12 + ["alb-9"]]}, open(atlas.LIB_FILE, "w"))


def row(no, title, here=None, artist="Kites", **more):
    return dict({"disc": 1, "no": no, "title": title, "artist": artist, "ms": 129500, "recording": REC[no], "here": bool(here), "song": here, "apart": False}, **more)


TOLD = {"ok": True, "id": "alb-1", "aid": 548, "title": "Low Tide", "artist": "Kites", "year": 1999, "state": "known", "why": None, "release": {"id": MBID, "group": GROUP},
        "rows": [row(1, "Beta", "nd1"), row(2, "Gamma"), row(3, "Delta"), row(4, "Sigma", artist="Kites feat. Gull"), row(5, "Tau")], "others": ["nd8"]}
WANTED["/doctor/api/album/alb-1/songs"] = (200, TOLD)
code, got = atlas.album_behind("alb-1")
a = got["album"]
check("its songs in order, and those on no track of it", code == 200 and [(r["no"], r["title"], r["song"], r["length"]) for r in a["rows"]][:2] == [(1, "Beta", "nd1", 129.5), (2, "Gamma", None, 129.5)]
      and a["others"] == ["nd8"] and a["state"] == "known", got)
check("one that is here has nothing to wish", a["rows"][0]["wish"] is None and a["rows"][0]["want"] is None)
check("a wish for a song", a["rows"][4]["wish"] == {"kind": "song", "title": "Tau", "artist": "Kites", "album": "Low Tide", "year": "1999", "mbid": REC[5], "source": "musicbrainz",
                                                   "note": "From the album \u201cLow Tide\u201d"}, a["rows"][4]["wish"])
check("  whose name is in the library on another album: a copy of its own", a["rows"][1]["wish"]["why"] == "replace" and a["rows"][1]["wish"]["note"] == "Clean copy: For the album \u201cLow Tide\u201d", a["rows"][1]["wish"])
check("the very same recording on another album", a["rows"][2]["elsewhere"] == {"song": "nd2", "album": "The Best of Kites", "album_id": "alb-9"} and a["rows"][1]["elsewhere"] is None, a["rows"][2])
check("the album as one is a clean copy", a["wish"] == {"kind": "album", "title": "Low Tide", "artist": "Kites", "year": "1999", "mbid": GROUP, "why": "replace", "ref": "a548", "source": "doctor",
                                                       "note": "Clean copy: Missing 4 of 5 songs"} and a["want"] is None, a["wish"])
for r in a["rows"][1:]:
    atlas.wants_add(r["wish"])
got = atlas.album_behind("alb-1")[1]["album"]
check("each of them stays on the wishlist once it is there", all(r["want"] and r["want"]["title"] == r["title"] for r in got["rows"][1:]) and got["want"] is None, got["rows"])
atlas.save_wants([])
w, _ = atlas.wants_add(a["wish"])
atlas.DC["on"], atlas.DC["states"] = True, {w["id"]: {"state": "downloading", "label": "Downloading 40%", "pct": 40, "folders": ["x"]}}
got = atlas.album_behind("alb-1")[1]["album"]
check("  and so does the album, which then stands for each", got["want"] == {"id": w["id"], "kind": "album", "title": "Low Tide", "hold": None, "dl": {"state": "downloading", "label": "Downloading 40%", "pct": 40}}
      and all(r["want"] == got["want"] for r in got["rows"][1:]) and got["hunting"] is True, got)
atlas.DC["on"], atlas.DC["states"] = False, {}
atlas.save_wants([{"id": "w1", "kind": "song", "artist": "Kites", "title": "Sigma", "status": "wanted"}, {"id": "w2", "kind": "song", "artist": "kites", "title": "TAU!", "mbid": "x", "status": "wanted"},
                  {"id": "w3", "kind": "album", "artist": "Kites", "title": "Low Tide", "status": "wanted"}, {"id": "w4", "kind": "album", "artist": "The Kites", "title": "Low Tide", "why": "replace", "ref": "a548", "status": "wanted"}])
got = atlas.album_behind("alb-1")[1]["album"]
check("a wish of a playlist, which names the first artist only", got["rows"][3]["want"]["id"] == "w1" and got["rows"][4]["want"]["id"] == "w2", got["rows"])
check("a plain wish for the album came in with its first song, and doesn't count; a clean copy does", got["want"]["id"] == "w4" and got["rows"][1]["want"]["id"] == "w4", got["want"])
atlas.save_wants([{"id": "w5", "kind": "album", "artist": "Gull", "title": "Another", "why": "replace", "ref": "a548", "status": "wanted"}])
check("beets gives a number out again: another title isn't this album", atlas.album_behind("alb-1")[1]["album"]["want"] is None)
atlas.save_wants([])
WANTED["/doctor/api/album/alb-2/songs"] = (200, dict(TOLD, id="alb-2", state="none", release=None, rows=[], others=[], year=None))
got = atlas.album_behind("alb-2")[1]["album"]
check("no release: it says so, and there is nothing to wish", (got["state"], got["rows"], got["wish"], got["want"]) == ("none", [], None, None), got)
check("an older Doctor, or an album it can't tell", atlas.album_behind("alb-3") == (404, {"error": "Doctor doesn't know that.", "why": "unknown"}), atlas.album_behind("alb-3"))
WANTED["/doctor/api/album/alb-4/songs"] = (500, b"<pre>broken</pre>")
check("one that broke", atlas.album_behind("alb-4") == (503, {"error": "Doctor couldn't tell.", "why": "doctor"}))
n_ = len(CALLS)
check("a number that can't be one isn't asked about", atlas.album_behind("../x")[0] == 404 and len(CALLS) == n_)
atlas.DOCTOR_URL = "http://127.0.0.1:1/doctor"
check("no Doctor", atlas.album_behind("alb-1") == (503, {"error": "Doctor doesn't answer right now.", "why": "doctor"}))
atlas.DOCTOR_URL = os.environ["ATLAS_DOCTOR_URL"]
srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), atlas.Handler)
threading.Thread(target=srv.serve_forever, daemon=True).start()
c = http.client.HTTPConnection("127.0.0.1", srv.server_address[1], timeout=10)
c.request("GET", "/atlas/api/album/alb-1/songs")
r = c.getresponse()
body = json.loads(r.read())
check("through the API", r.status == 200 and body["album"]["title"] == "Low Tide" and r.getheader("Cache-Control") == "no-cache", (r.status, body))
check("nothing of it is a secret or an address", not re.search(r"@|password|token|apikey", json.dumps(body), re.I))
srv.shutdown()
fake.shutdown()

shutil.rmtree(TMP, ignore_errors=True)
if bad:
    print("%d wrong" % len(bad))
    sys.exit(1)
print("All good")

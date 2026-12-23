"""New releases on Atlas's server (releases1): the daily MusicBrainz pass over the library's artists, what it keeps,
and GET / POST /api/releases.

  python3 tests/test_releases.py

A fake MusicBrainz on 127.0.0.1 answers release-group searches the way musicbrainz.org/ws/2 did in December 2026
(`arid:(… OR …) AND firstreleasedate:[from TO to]`, 100 to a page). Nothing here reaches the internet. Standard
library only.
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
import urllib.parse
from datetime import datetime, timezone

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TMP = tempfile.mkdtemp(prefix="atlas-releases-test-")
HOME = os.path.join(TMP, "atlas")
os.makedirs(HOME)

DAY = 86400
NOW = time.time()
day = lambda off: datetime.fromtimestamp(NOW + off * DAY, timezone.utc).strftime("%Y-%m-%d")
A = ["%08x-0000-4000-8000-%012x" % (i, i) for i in range(30)]       # the library's artists: 25 in one search, 5 in the next
VA = "89ad4ac3-39f7-470e-963a-56509c546377"
G = lambda i: "%08x-1111-4111-8111-%012x" % (i, i)


def credit(*ids, names=None):
    out = []
    for n, i in enumerate(ids):
        out.append({"name": (names or {}).get(i, "Artist %s" % i[:8]), "joinphrase": " & " if n < len(ids) - 1 else "",
                    "artist": {"id": i, "name": "Artist %s" % i[:8]}})
    return out


def rg(i, title, kind, date, *ids, sec=None):
    g = {"id": G(i), "title": title, "primary-type": kind, "first-release-date": date, "artist-credit": credit(*ids)}
    if sec:
        g["secondary-types"] = sec
    return g


GROUPS = [
    rg(1, "Fresh Album", "Album", day(-10), A[0]),
    rg(2, "Fresh Single", "Single", day(-5), A[1]),
    rg(3, "Greatest Hits", "Album", day(-20), A[2], sec=["Compilation"]),
    rg(4, "Radio Session", "Broadcast", day(-12), A[3]),
    rg(5, "Undated", "Album", "", A[4]),
    rg(6, "Together", "Album", day(-30), A[0], A[27]),          # two library artists, asked about in different searches
    rg(7, "Next Year's", "Album", day(40), A[5]),
    rg(8, "Already Here", "Album", day(-60), A[6]),
    rg(9, "On the List", "EP", day(-15), A[7]),
    rg(10, "Live at Home", "Album", day(-3), A[8], sec=["Live"]),
    rg(11, "Last Autumn", "Album", day(-150), A[9]),
    rg(12, "Long Ago", "Album", day(-400), A[10]),             # older than the window: the search leaves it out
    rg(13, "Month Only", "Album", day(-40)[:7], A[11]),
    rg(14, "Not Yours", "Album", day(-2), "99999999-0000-4000-8000-000000000000"),
] + [rg(100 + i, "Weekly %d" % i, "Single", day(-1 - i % 170), A[29]) for i in range(150)]   # one artist, two pages
SEEN, FAIL = [], {"once": 0, "hard": False, "slow": 0.0}


class FakeMB(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        u = urllib.parse.urlsplit(self.path)
        q = urllib.parse.parse_qs(u.query)
        SEEN.append((u.path, q, self.headers.get("User-Agent", "")))
        front = re.fullmatch(r"/release-group/([0-9a-f-]{36})/front-(\d+)", u.path)
        if front:                       # the Cover Art Archive: a picture for one album, none for the others
            raw = b"\xff\xd8\xff " + front.group(2).encode() if front.group(1) == G(8) else b""
            self.send_response(200 if raw else 404)
            self.send_header("Content-Length", str(len(raw)))
            self.end_headers()
            return self.wfile.write(raw)
        if FAIL["slow"]:
            time.sleep(FAIL["slow"])
        if FAIL["hard"]:
            return self.answer(400, {"error": "bad query"})
        if FAIL["once"]:
            FAIL["once"] -= 1
            return self.answer(503, {"error": "busy"})
        query = q["query"][0]
        m = re.fullmatch(r"arid:\(([0-9a-f\- OR]+)\) AND firstreleasedate:\[(\d{4}-\d\d-\d\d) TO (\d{4}-\d\d-\d\d)\]", query)
        if u.path != "/ws/2/release-group" or not m or q.get("fmt") != ["json"]:
            return self.answer(400, {"error": "unexpected"})
        ids, frm, to = set(m.group(1).split(" OR ")), m.group(2), m.group(3)
        hits = [g for g in GROUPS if any(c["artist"]["id"] in ids for c in g["artist-credit"])
                and (not g["first-release-date"] or frm[:len(g["first-release-date"])] <= g["first-release-date"] <= to)]
        off, lim = int(q.get("offset", ["0"])[0]), int(q["limit"][0])
        self.answer(200, {"created": "x", "count": len(hits), "offset": off, "release-groups": hits[off:off + lim]})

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

os.environ.update(ATLAS_HOME=HOME, ATLAS_MB_URL="http://127.0.0.1:%d/ws/2" % mb.server_address[1], ATLAS_CAA_URL="http://127.0.0.1:%d" % mb.server_address[1])
spec = importlib.util.spec_from_file_location("atlas", os.path.join(ROOT, "server", "atlas.py"))
atlas = importlib.util.module_from_spec(spec)
try:
    spec.loader.exec_module(atlas)
except SyntaxError as e:
    print("  skipped: server/atlas.py needs a newer Python than %d.%d (%s)" % (sys.version_info[0], sys.version_info[1], e))
    sys.exit(0)
atlas.log = lambda *a: None
atlas.mb_gate = lambda: None      # the one-a-second gap is for musicbrainz.org, not the fake

PASSED, FAILED = [], []


def check(name, cond, detail=""):
    (PASSED if cond else FAILED).append(name)
    print("  %s %s%s" % ("ok  " if cond else "FAIL", name, "" if cond else "  " + str(detail)))


# ---- the library: 30 artists with an ID, Various Artists, two without an ID; one album owned, one EP wanted
artists = [[i, "Artist %s" % i[:8], 0, 10, 0, None, [], ""] for i in A]
artists += [[VA, "Various Artists", 0, 5, 0, None, [], ""], ["x123abc", "Frank Ocean", 0, 3, 0, None, [], ""],
            ["x456def", "上山", 0, 2, 0, None, [], ""]]
here = ["a5", "Already Here", "Artist 00000006", A[5], 2020, 0, 0, "", None, "", [], "", "", "nd5"]
json.dump({"albums": [here], "tracks": [], "artists": artists}, open(os.path.join(HOME, "lib.json"), "w"))
json.dump({"t": {"s1": ["Weekly 3", "Artist 0000001d", "", 0, "a5"]}, "rec": {}, "at": {atlas.fold("Artist 0000001d") + "|" + atlas.norm_title("Weekly 3"): "s1"}, "albums": {"a5": ["Already Here", "Artist 00000006", None, 9, 1700000000.5]}, "rg": {G(8): "a5"}, "nd": {}},
          open(os.path.join(HOME, "match.json"), "w"))
json.dump({"items": [{"id": "w1", "kind": "album", "artist": "Artist 00000007", "title": "On the List", "mbid": G(9),
                      "source": "releases", "added": "2026-12-01T00:00:00Z"}]}, open(os.path.join(HOME, "wants.json"), "w"))

print("Which artists are asked about")
ids, noid = atlas.rel_artists()
check("every artist with a MusicBrainz ID, not Various Artists", sorted(ids) == sorted(A), len(ids))
check("  the ones without an ID are named instead", noid == ["Frank Ocean", "上山"], noid)

print("A pass")
FAIL["once"] = 1
rec = atlas.releases_pass(NOW)
searches = [s for s in SEEN if s[0] == "/ws/2/release-group"]
first = [s for s in searches if s[1].get("offset") == ["0"]]
check("25 artists to a search: 2 searches for 30, plus a second page and one retry after a 503", len(first) == 3 and len(searches) == 4,
      [(s[1].get("offset"), len(s[1]["query"][0])) for s in searches])
q = first[-1][1]["query"][0]
check("  each search is only artist IDs and a date range: six months back, two years ahead",
      ("firstreleasedate:[%s TO %s]" % (day(-180), day(730))) in q and q.count(" OR ") in (4, 24), q[:120])
check("  nothing but the query, the page and the format goes out", all(set(s[1]) <= {"query", "limit", "offset", "fmt"} for s in searches))
check("  the User-Agent is Atlas's own", all(s[2].startswith("AtlasMusicCompanion/") for s in searches), searches[0][2])
by = {g["title"]: g for g in rec["groups"]}
check("albums, EPs and singles are kept", {"Fresh Album", "Fresh Single", "On the List"} <= set(by), sorted(by)[:8])
check("  a compilation, a broadcast, an undated one and an older one are not",
      not {"Greatest Hits", "Radio Session", "Undated", "Long Ago"} & set(by))
check("  a live album is kept, labelled", by.get("Live at Home", {}).get("secondary") == ["live"], by.get("Live at Home"))
check("  an announced album is kept, with its date", by.get("Next Year's", {}).get("date") == day(40))
check("  a date with only the month is kept as it is", by.get("Month Only", {}).get("date") == day(-40)[:7])
check("  a release by none of your artists is not", "Not Yours" not in by)
check("a release by two of your artists appears once, crediting both", by["Together"]["arids"] == [A[0], A[27]]
      and sum(1 for g in rec["groups"] if g["title"] == "Together") == 1, by["Together"])
check("  with the names as MusicBrainz credits them", by["Together"]["artist"] == "Artist 00000000 & Artist 0000001b", by["Together"]["artist"])
check("all 150 singles of a busy artist, over two pages", sum(1 for g in rec["groups"] if g["title"].startswith("Weekly ")) == 150)
dates = [g["date"] for g in rec["groups"]]
check("newest first", dates == sorted(dates, reverse=True), dates[:5])
saved = json.load(open(os.path.join(HOME, "releases.json")))
check("written to releases.json with when, how many artists and who has no ID", saved["checked"] == 30 and saved["noid"] == ["Frank Ocean", "上山"]
      and saved["ts"] == int(NOW) and saved["from"] == day(-180) and not saved["cut"] and len(saved["groups"]) == len(rec["groups"]))

print("Too many to read")
pages = atlas.REL_PAGES
atlas.REL_PAGES = 1
rec1 = atlas.releases_pass(NOW)
atlas.REL_PAGES = pages
check("a search with more pages than Atlas reads says it was cut short", rec1["cut"] and len(rec1["groups"]) < len(rec["groups"]))
atlas.releases_pass(NOW)

print("When it fails")
before = open(os.path.join(HOME, "releases.json")).read()
FAIL["hard"] = True
check("a pass that fails is still a pass run", atlas.releases_run("test") is True)
FAIL["hard"] = False
check("  the last releases.json stays as it was", open(os.path.join(HOME, "releases.json")).read() == before)
check("  it says MusicBrainz didn't answer, and when", atlas._rel["error"] == "MusicBrainz didn't answer" and atlas._rel["failed"] > 0, atlas._rel)
check("  and isn't running any more", atlas._rel["running"] is False)

print("When a pass is due")
due = atlas.releases_due
check("a day after the last one", due(NOW, NOW - 86400, 0, False) and not due(NOW, NOW - 86000, 0, False))
check("  never during a build", not due(NOW, 0, 0, True))
check("  an hour after a failed one, not sooner", not due(NOW, 0, NOW - 600, False) and due(NOW, 0, NOW - 3700, False))
check("  the first time straight away", due(NOW, 0, 0, False))

print("Through the API")
srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), atlas.Handler)
threading.Thread(target=srv.serve_forever, daemon=True).start()
port = srv.server_address[1]


def call(method, path, body=None):
    c = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
    c.request(method, path, body=json.dumps(body) if body is not None else None,
              headers={"Content-Type": "application/json", "Origin": "http://127.0.0.1:%d" % port, "Host": "127.0.0.1:%d" % port})
    r = c.getresponse()
    return r.status, json.loads(r.read() or b"{}")


atlas._rel["error"] = ""
code, j = call("GET", "/api/releases")
gs = {g["title"]: g for g in j.get("groups", [])}
check("GET /api/releases: the pass, newest first", code == 200 and j["checked"] == 30 and j["noid"] == ["Frank Ocean", "上山"]
      and len(j["groups"]) == len(rec["groups"]) and not j["running"], (code, {k: j.get(k) for k in ("checked", "noid", "running")}))
check("  one you have points to its album", gs["Already Here"]["owned"] == "a5" and not gs["Fresh Album"]["owned"], gs["Already Here"])
check("a single whose song is on an album you have says so, and the others don't", gs["Weekly 3"].get("song") is True and "song" not in gs["Weekly 5"] and "song" not in gs["Already Here"], gs["Weekly 3"])
check("  with its id at Navidrome and when it came in, for the desktop app", (gs["Already Here"]["nd"], gs["Already Here"]["came"]) == ("nd5", 1700000000) and "nd" not in gs["Fresh Album"], gs["Already Here"])
check("  one on the wishlist says so", gs["On the List"]["wanted"] == "w1" and not gs["Fresh Album"]["wanted"], gs["On the List"])
code, j = call("POST", "/api/wants", {"action": "add", "kind": "album", "artist": "Artist 00000000", "title": "Fresh Album", "mbid": G(1), "type": "album",
                                      "source": "releases", "note": "New release"})
w = next((x for x in atlas.load_wants() if x["title"] == "Fresh Album"), {})
check("Want it puts it on the wishlist, from New releases", code == 200 and w.get("source") == "releases" and w.get("mbid") == G(1), (code, w))
check("  and the list says it's wanted now", next(g for g in call("GET", "/api/releases")[1]["groups"] if g["title"] == "Fresh Album")["wanted"])
print("Ignore (slskmerge1)")
fresh = next(g for g in call("GET", "/api/releases")[1]["groups"] if g["title"] == "Fresh Album")
check("nothing is ignored at first", not any(g["ignored"] for g in call("GET", "/api/releases")[1]["groups"]))
code, j = call("POST", "/api/releases", {"action": "ignore", "mbid": fresh["mbid"], "artist": fresh["artist"], "title": fresh["title"]})
gs2 = {g["title"]: g for g in call("GET", "/api/releases")[1]["groups"]}
check("Ignore marks that one, and only that one", code == 200 and gs2["Fresh Album"]["ignored"] and sum(g["ignored"] for g in gs2.values()) == 1, (code, j))
check("  kept in atlas/releases-ignored.json", json.load(open(os.path.join(HOME, "releases-ignored.json")))["ignored"][0]["key"] == fresh["mbid"].lower())
call("POST", "/api/releases", {"action": "ignore", "mbid": fresh["mbid"], "artist": fresh["artist"], "title": fresh["title"]})
check("  ignoring it twice keeps one", len(json.load(open(os.path.join(HOME, "releases-ignored.json")))["ignored"]) == 1)
code, j = call("POST", "/api/releases", {"action": "ignore", "artist": "Somebody", "title": "No ID (Deluxe)"})
check("one without a MusicBrainz ID goes by artist and title", code == 200 and j["ignored"] == 2, (code, j))
code, j = call("POST", "/api/releases", {"action": "ignore"})
check("  saying nothing about which: 400", code == 400, (code, j))
code, j = call("POST", "/api/releases", {"action": "unignore", "mbid": fresh["mbid"], "artist": fresh["artist"], "title": fresh["title"]})
check("Show again (the Undo) brings it back", code == 200 and not next(g for g in call("GET", "/api/releases")[1]["groups"] if g["title"] == "Fresh Album")["ignored"])
check("  and an ignore doesn't start a pass", not atlas._rel["running"])
FAIL["slow"] = 0.3
code, j = call("POST", "/api/releases", {"action": "check"})
code2, j2 = call("POST", "/api/releases", {"action": "check"})
check("Look again now starts a pass: 202", code == 202 and j.get("ok"), (code, j))
check("  asked again while it runs: 409", code2 == 409 and "already" in j2.get("error", ""), (code2, j2))
running = call("GET", "/api/releases")[1]
check("  meanwhile the page sees it running, and how far it is", running["running"] and running["progress"] and running["progress"][1] == 2, running.get("progress"))
for _ in range(100):
    if not atlas._rel["running"]:
        break
    time.sleep(0.1)
FAIL["slow"] = 0
check("  then it's done, with no error", not call("GET", "/api/releases")[1]["running"] and not atlas._rel["error"], atlas._rel)
c = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
c.request("POST", "/api/releases", body="{}", headers={"Content-Type": "application/json", "Origin": "http://evil.example", "Host": "127.0.0.1:%d" % port})
check("a POST from another site is refused", c.getresponse().status == 403)

print("What the desktop app asks for (wishapp1)")
json.dump({"items": [{"id": "w1", "kind": "album", "artist": "Artist 00000006", "title": "Already Here", "mbid": G(8), "source": "releases", "added": "2026-12-01T00:00:00Z"},
                     {"id": "w2", "kind": "album", "artist": "Artist 00000007", "title": "On the List", "mbid": G(9), "source": "releases", "added": "2026-12-01T00:00:00Z"},
                     {"id": "w3", "kind": "album", "artist": "Artist 00000006", "title": "Already Here", "why": "replace", "ref": "a5", "added": "2026-12-01T00:00:00Z"},
                     {"id": "w4", "kind": "album", "artist": "Artist 00000006", "title": "Gone Since", "why": "replace", "ref": "a5", "added": "2026-12-01T00:00:00Z"},
                     {"id": "w5", "kind": "album", "artist": "Artist 00000006", "title": "Already Here", "why": "replace", "ref": "a2", "got": {"album": "a5", "at": 1700000500}, "added": "2026-12-01T00:00:00Z"},
                     {"id": "w6", "kind": "album", "artist": "Artist 00000006", "title": "Already Here", "why": "replace", "ref": "a5", "got": {"album": "a2", "at": 1700000500}, "added": "2026-12-01T00:00:00Z"},
                     {"id": "w7", "kind": "album", "artist": "Artist 00000006", "title": "Gone Since", "why": "replace", "ref": "a9999", "got": {"album": "a5", "at": 1700000500}, "added": "2026-12-01T00:00:00Z"}]}, open(os.path.join(HOME, "wants.json"), "w"))
ws = {w["id"]: w for w in call("GET", "/api/wants")[1]["items"]}
check("something you wanted that came in says where it is, and since when", (ws["w1"]["have"], ws["w1"]["nd"], ws["w1"]["came"]) == ("a5", "nd5", 1700000000), ws["w1"])
check("  what is still missing doesn't", not ws["w2"]["have"] and "nd" not in ws["w2"], ws["w2"])
check("a clean copy says which album it is wanted of", ws["w3"].get("was") == "nd5" and "nd" not in ws["w3"], ws["w3"])
check("  not when that number is another album's by now", "was" not in ws["w4"], ws["w4"])
check("a clean copy that came in says where it is, and when it came", (ws["w5"]["nd"], ws["w5"]["came"]) == ("nd5", 1700000500), ws["w5"])
check("  when its number is another album's by now, the album it was wanted of", ws["w6"]["have"] == "a2" and (ws["w6"]["nd"], ws["w6"]["came"]) == ("nd5", 1700000500), ws["w6"])
check("  and when that one is gone too, nothing", ws["w7"]["have"] == "a5" and "nd" not in ws["w7"], ws["w7"])


def picture(path):
    c = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
    c.request("GET", path)
    r = c.getresponse()
    return r.status, r.read()


check("covers come in the size that is asked for, 250 when none is", [picture("/api/caa/" + G(8) + s) for s in ("", "?s=500", "?s=1200")] == [(200, b"\xff\xd8\xff " + n) for n in (b"250", b"500", b"1200")])
asked = len(SEEN)
check("  each is kept", picture("/api/caa/%s?s=500" % G(8))[0] == 200 and len(SEEN) == asked)
check("  no other size is asked for", picture("/api/caa/%s?s=99999" % G(8))[0] == 404 and picture("/api/caa/%s?s=-1" % G(8))[0] == 404 and len(SEEN) == asked)
check("  an album without a cover says so, whatever the size, and is asked about once", picture("/api/caa/%s?s=500" % G(9))[0] == 404 and picture("/api/caa/%s?s=1200" % G(9))[0] == 404 and len(SEEN) == asked + 1)

print("Started with Atlas")
src = open(os.path.join(ROOT, "server", "atlas.py"), encoding="utf-8").read()
check("the daily loop starts with the server", "threading.Thread(target=releases_loop, daemon=True).start()" in src)
check("  and waits a while after a start before it looks", "time.sleep(REL_WAIT)" in src and 'os.environ.get("ATLAS_RELEASES_WAIT", "120")' in src)

shutil.rmtree(TMP, ignore_errors=True)
print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)

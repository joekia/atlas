"""An artist's best known songs (topsongs1): GET /api/topsongs/<artist>, what is kept of ListenBrainz's list, and
scripts/lb_token.py, which puts Joey's token there without showing it.

  python3 tests/test_topsongs.py

Nothing here reaches the internet: ListenBrainz is pretended. Standard library only.
"""
import contextlib
import importlib.util
import io
import json
import os
import shutil
import sys
import tempfile
import urllib.error
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TMP = tempfile.mkdtemp(prefix="atlas-topsongs-test-")
HOME = os.path.join(TMP, "atlas")
os.makedirs(HOME)
os.environ.update(ATLAS_HOME=HOME, ATLAS_DOCTOR_DIR=os.path.join(TMP, "doctor"), ATLAS_TMP=os.path.join(TMP, "tmp"))
sys.dont_write_bytecode = True
TOKEN = "0a1b2c3d-1111-2222-3333-444455556666"
WHO, OTHER = "a74b1b7f-71a5-4011-9441-d0b5e4122711", "8bfac288-ccc5-448d-9573-c33ea2aa5c30"
bad = []


def check(what, ok, got=""):
    print("  %s %s%s" % ("ok  " if ok else "BAD ", what, "" if ok else "  %s" % (got,)))
    if not ok:
        bad.append(what)


def load(name, *where):
    spec = importlib.util.spec_from_file_location(name, os.path.join(ROOT, *where))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


rec = lambda n: "00000000-0000-0000-0000-%012d" % n
song = lambda n, title, plays, artist="Tall Houses", **more: dict({
    "recording_mbid": rec(n), "recording_name": title, "artist_name": artist, "release_name": "Paper Lanterns", "length": 215000,
    "total_listen_count": plays, "artists": [{"artist_credit_name": "Tall Houses", "artist_mbid": WHO}]}, **more)
LIST = [song(1, "Undertow", 900), song(2, "Half Light", 700), song(3, "Undertow (Live)", 650), song(4, "Carousel", 990, "Tall Houses feat. Mira Vale"),
        song(5, "", 5000), song(6, "Opening", 600, recording_mbid="none"), song(7, "Not here", 500), "what", song(8, "On the list", 400)]
asked, says, logged = [], {"code": 200, "body": LIST}, []


def pretend(req, timeout=None):
    asked.append(req)
    if says["code"] != 200:
        raise urllib.error.HTTPError(req.full_url, says["code"], "pretend", {}, None)
    if says["body"] is None:
        raise urllib.error.URLError("no answer")
    return io.BytesIO(json.dumps(says["body"]).encode())


real, urllib.request.urlopen = urllib.request.urlopen, pretend
try:
    atlas = load("atlas", "server", "atlas.py")
except SyntaxError as e:
    print("  skipped: server/atlas.py needs a newer Python than %d.%d (%s)" % (sys.version_info[0], sys.version_info[1], e))
    sys.exit(0)
atlas.log = lambda *a: logged.append(" ".join(map(str, a)))
json.dump({"rec": {rec(1): "t1"}, "at": {atlas.fold("Tall Houses") + "|" + atlas.norm_title("Carousel"): "t4"}, "nd": {"t1": "nd-1", "t4": "nd-4"},
           "t": {"t1": ["Undertow", "Tall Houses", "x", 1, "a1", None], "t4": ["Carousel", "Tall Houses", "x", 1, "a2", None]}}, open(atlas.MATCH_FILE, "w"))
atlas.load_wants = lambda: [{"id": "w1", "kind": "song", "artist": "Tall Houses", "title": "On the list", "mbid": ""}]

print("Atlas")
check("something that is no artist's id: 404, and nobody is asked", atlas.api_top_songs("../settings")[0] == 404 and not asked)
code, res = atlas.api_top_songs(WHO)
check("no token yet: that is said, and nobody is asked", code == 409 and res["why"] == "token" and not asked, (code, res))
tool = load("lb_token", "scripts", "lb_token.py")


def typed(what, *more):
    out, sys.argv = io.StringIO(), ["lb_token.py", *more]
    with contextlib.redirect_stdout(out):
        end = tool.main(lambda words: what)
    return end, out.getvalue() + (end if isinstance(end, str) else "")


print("Putting the token in")
end, said = typed("hello")
check("something that is no token is refused, and nobody is asked", end and "Nothing changed" in said and not asked and not os.path.exists(tool.FILE))
says["code"] = 401
end, said = typed(TOKEN)
check("one that ListenBrainz doesn't know isn't kept", end and "doesn't know" in said and not os.path.exists(tool.FILE), said)
says.update(code=200, body=None)
check("nor when ListenBrainz doesn't answer", "didn't answer" in typed(TOKEN)[1] and not os.path.exists(tool.FILE))
says["body"] = {"valid": True, "user_name": "somebody"}
end, said = typed(" %s\n" % TOKEN)
check("a good one is kept, for Atlas alone", end == 0 and open(tool.FILE).read().strip() == TOKEN and os.stat(tool.FILE).st_mode & 0o77 == 0, said)
check("  and is never shown, nor whose it is", TOKEN not in said and "somebody" not in said, said)
check("  it goes in the header, and not on to another address", asked[-1].unredirected_hdrs.get("Authorization") == "Token " + TOKEN and "Authorization" not in asked[-1].headers
      and TOKEN not in asked[-1].full_url)

print("With it")
del asked[:]
says["body"] = LIST
code, res = atlas.api_top_songs(WHO)
got = [s["title"] for s in res["songs"]]
check("the songs come, the best known first, each once", code == 200 and got == ["Carousel", "Undertow", "Half Light", "Not here", "On the list"], got)
by = {s["title"]: s for s in res["songs"]}
check("one that is in the library says which, by its recording", by["Undertow"]["owned"] == "t1" and by["Undertow"]["nd"] == "nd-1" and by["Undertow"]["ownedAlbum"] == "a1")
check("  or by one of the names it is by", by["Carousel"]["nd"] == "nd-4", by["Carousel"])
check("one that isn't has none", by["Not here"]["nd"] is None and by["Not here"]["owned"] is None and by["Not here"]["wanted"] is None)
check("one on the wishlist says so", by["On the list"]["wanted"] == "w1")
check("what a song brings", sorted(by["Undertow"]) == sorted(["mbid", "title", "artist", "album", "ms", "plays", "owned", "ownedAlbum", "wanted", "nd"]), sorted(by["Undertow"]))
check("ListenBrainz is asked with the token, in the header", len(asked) == 1 and asked[0].unredirected_hdrs.get("Authorization") == "Token " + TOKEN and asked[0].full_url.startswith(atlas.LB_API))
atlas.api_top_songs(WHO)
check("asked again within the week, ListenBrainz is left alone", len(asked) == 1)
path = os.path.join(atlas.MBS_DIR, "top-%s.json" % WHO)
json.dump(dict(json.load(open(path)), at=1), open(path, "w"))
says["code"] = 500
code, res = atlas.api_top_songs(WHO)
check("when it can't say, what it said before stays", code == 200 and len(res["songs"]) == 5 and len(asked) == 2)
check("another artist: busy is said", atlas.api_top_songs(OTHER) == (503, {"error": "ListenBrainz is busy right now. Try again in a minute.", "why": "later"}))
says["code"] = 401
code, res = atlas.api_top_songs(OTHER)
check("a token that isn't good any more: that is said", code == 502 and res["why"] == "token")
says.update(code=200, body=None)
check("no answer: that is said", atlas.api_top_songs(OTHER)[0] == 502)
says["body"] = []
check("an artist nobody plays there has no songs", atlas.api_top_songs(OTHER)[1]["songs"] == [])
check("the token is in no answer, no log and no other file", TOKEN not in json.dumps(res) + " ".join(logged) and not [
    f for d, _, fs in os.walk(HOME) for f in fs if f != "listenbrainz-token.txt" and TOKEN in open(os.path.join(d, f), encoding="utf-8", errors="replace").read()], logged)
end, said = typed("", "--clear")
check("--clear takes it out", end == 0 and not os.path.exists(tool.FILE) and atlas.lb_token() is None)

urllib.request.urlopen = real
shutil.rmtree(TMP, ignore_errors=True)
if bad:
    print("%d wrong" % len(bad))
    sys.exit(1)
print("All good")

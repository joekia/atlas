"""Doctor keeps the Navidrome playlists Atlas asks for (doctor/doctor_playlists.py, spotplay1).

  python3 tests/test_doctor_playlists.py

A fake Navidrome in memory answers the Subsonic calls Doctor makes (getPlaylists, getPlaylist, createPlaylist,
updatePlaylist) the way Navidrome 0.65 does: createPlaylist with a playlistId replaces the songs, a missing playlist is
error 70. tests/navidrome/playlists.sh runs the same passes against a real Navidrome. Standard library only.
"""
import importlib.util
import json
import os
import shutil
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
spec = importlib.util.spec_from_file_location("doctor_playlists", os.path.join(ROOT, "doctor", "doctor_playlists.py"))
dp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(dp)

PASSED, FAILED = [], []


def check(name, cond, detail=""):
    (PASSED if cond else FAILED).append(name)
    print("  %s %s%s" % ("ok  " if cond else "FAIL", name, "" if cond else "  " + str(detail)))


class FakeNavidrome:
    def __init__(self):
        self.lists, self.calls, self.n, self.down = {}, [], 0, False

    def __call__(self, method, params):
        self.calls.append((method, dict(params)))
        if self.down:
            raise OSError("connection refused")
        fail = lambda code, msg: {"status": "failed", "error": {"code": code, "message": msg}}
        if method == "getPlaylists":
            return {"status": "ok", "playlists": {"playlist": [{"id": k, "name": v["name"]} for k, v in self.lists.items()]}}
        if method == "getPlaylist":
            p = self.lists.get(params["id"])
            if not p:
                return fail(70, "playlist not found")
            return {"status": "ok", "playlist": {"id": params["id"], "name": p["name"], "entry": [{"id": s} for s in p["songs"]]}}
        if method == "createPlaylist":
            if params.get("playlistId"):
                p = self.lists.get(params["playlistId"])
                if not p:
                    return fail(70, "playlist not found")
                p["songs"] = list(params.get("songId") or [])
                pid = params["playlistId"]
            else:
                self.n += 1
                pid = "pl%d" % self.n
                self.lists[pid] = {"name": params["name"], "songs": list(params.get("songId") or []), "comment": ""}
            return {"status": "ok", "playlist": {"id": pid, "name": self.lists[pid]["name"]}}
        if method == "updatePlaylist":
            p = self.lists.get(params["playlistId"])
            if not p:
                return fail(70, "playlist not found")
            if "comment" in params:
                p["comment"] = params["comment"]
            p["songs"] += list(params.get("songIdToAdd") or [])
            return {"status": "ok"}
        return fail(0, "unknown method " + method)

    def writes(self):
        return [c for c in self.calls if c[0] in ("createPlaylist", "updatePlaylist")]


def want(*lists):
    return {"v": 1, "playlists": [dict({"source": "Spotify", "comment": "From the Spotify playlist."}, **p) for p in lists]}


nd = FakeNavidrome()
nd.lists["mine"] = {"name": "Night Drive", "songs": ["x"], "comment": ""}
nd.lists["mine2"] = {"name": "Night Drive (Spotify)", "songs": [], "comment": ""}
nd.n = 0

print("Making it")
done = dp.sync(nd, {}, None, now=1000)
check("nothing asked for: nothing asked of Navidrome", nd.calls == [] and done["playlists"] == {}, nd.calls)
W1 = want({"key": "spotify-A", "name": "Night Drive", "since": "s1", "songs": ["s1", "s2"]})
done = dp.sync(nd, W1, done, now=1000)
st = done["playlists"]["spotify-A"]
made = nd.lists.get(st.get("id"), {})
check("made with Atlas's songs, in order", made.get("songs") == ["s1", "s2"], made)
check("  the name taken twice already: a number added", made.get("name") == "Night Drive (Spotify) 2" and st["name"] == made["name"], made)
check("  with Atlas's note as its comment", made.get("comment") == "From the Spotify playlist.", made)
check("  and the record says so", st["count"] == 2 and st["since"] == "s1" and not st.get("error") and st["made"], st)
check("the playlists that were there are untouched", nd.lists["mine"]["songs"] == ["x"] and nd.lists["mine2"]["songs"] == [])
check("free_name: the name, then (source), then a number", dp.free_name("A", "Spotify", set()) == "A"
      and dp.free_name("A", "Spotify", {"A"}) == "A (Spotify)" and dp.free_name("A", "", {"A"}) == "A (imported)")

print("Keeping it filled")
nd.calls.clear()
done = dp.sync(nd, W1, done, now=1100)
check("nothing new: only a look, no writes", nd.writes() == [], nd.calls)
W2 = want({"key": "spotify-A", "name": "Night Drive", "since": "s1", "songs": ["s0", "s1", "s2"]})
done = dp.sync(nd, W2, done, now=1200)
pid = done["playlists"]["spotify-A"]["id"]
check("a song arrives: rewritten in the playlist's order", nd.lists[pid]["songs"] == ["s0", "s1", "s2"], nd.lists[pid])
nd.lists[pid]["songs"] = ["s0", "s2"]          # Joey takes s1 out in Navidrome
W3 = want({"key": "spotify-A", "name": "Night Drive", "since": "s1", "songs": ["s0", "s1", "s2", "s3"]})
done = dp.sync(nd, W3, done, now=1300)
check("changed in Navidrome: the new song goes at the end, the one taken out stays out", nd.lists[pid]["songs"] == ["s0", "s2", "s3"], nd.lists[pid])
check("  and the record says it was changed", done["playlists"]["spotify-A"].get("edited") and done["playlists"]["spotify-A"]["count"] == 3)
W4 = want({"key": "spotify-A", "name": "Night Drive", "since": "s1", "songs": ["s4", "s0", "s1", "s2", "s3"]})
done = dp.sync(nd, W4, done, now=1400)
check("  from then on only added to, never reordered", nd.lists[pid]["songs"] == ["s0", "s2", "s3", "s4"], nd.lists[pid])
nd.calls.clear()
done = dp.sync(nd, W4, done, now=1500)
check("  and nothing written when nothing is new", nd.writes() == [], nd.writes())
W5 = want({"key": "spotify-A", "name": "Night Drive", "since": "s1", "songs": ["s0", "s2"]})
done = dp.sync(nd, W5, done, now=1550)
check("a song gone from Atlas's list isn't taken out of a changed playlist", nd.lists[pid]["songs"] == ["s0", "s2", "s3", "s4"], nd.lists[pid])

print("A new song goes where it belongs (plgap1)")
rows = lambda *ids: list(enumerate(ids, 1))
check("behind the song before it, with one that was taken out between", dp.spot(["a", "b", "c", "d"], "c", rows("a", "d")) == 2)
check("  behind that song wherever it was moved to", dp.spot(["a", "b", "c", "d"], "b", rows("d", "c", "a")) is None
      and dp.spot(["a", "b", "c"], "b", rows("a", "c")) == 2)
check("  the first of all: in front of the next that is there", dp.spot(["a", "b", "c"], "a", rows("x", "c")) == 2)
check("  none of the others there: the end", dp.spot(["a", "b"], "a", rows("x", "y")) is None)
moved = []


def tracks(p):
    return list(enumerate(nd.lists[p]["songs"], 1))


def move(p, place, before):
    moved.append((place, before))
    nd.lists[p]["songs"].insert(before - 1, nd.lists[p]["songs"].pop(place - 1))


nd.lists[pid]["songs"] = ["s2", "x", "s0"]
W6 = want({"key": "spotify-A", "name": "Night Drive", "since": "s1", "songs": ["s5", "s0", "s1", "s2", "s6", "s7"]})
nd.calls.clear()
done = dp.sync(nd, W6, done, now=1560, tracks=tracks, move=move)
check("in a changed playlist, each new song behind the one it follows", nd.lists[pid]["songs"] == ["s2", "s6", "s7", "x", "s5", "s0"], nd.lists[pid])
check("  added in one call, then moved", len(nd.writes()) == 1 and len(moved) == 3, (nd.writes(), moved))
nd.lists[pid]["songs"] = ["s2", "s0"]
W7 = want({"key": "spotify-A", "name": "Night Drive", "since": "s1", "songs": ["s0", "s8", "s2"]})


def broken(p, place, before):
    raise OSError("no")


done = dp.sync(nd, W7, done, now=1570, tracks=tracks, move=broken)
check("a move that fails: the song is in, at the end, and Doctor doesn't add it again", nd.lists[pid]["songs"] == ["s2", "s0", "s8"]
      and not done["playlists"]["spotify-A"].get("error") and "s8" in done["playlists"]["spotify-A"]["sent"], done["playlists"]["spotify-A"])

print("Deleted in Navidrome")
del nd.lists[pid]
done = dp.sync(nd, W4, done, now=1600)
check("noticed, and left deleted", done["playlists"]["spotify-A"].get("gone") and len(nd.lists) == 2, done["playlists"]["spotify-A"])
nd.calls.clear()
done = dp.sync(nd, W4, done, now=1700)
check("  later passes don't make it again", nd.calls == [] and len(nd.lists) == 2, nd.calls)
W6 = want({"key": "spotify-A", "name": "Night Drive", "since": "s2", "songs": ["s0"]})
done = dp.sync(nd, W6, done, now=1800)
st = done["playlists"]["spotify-A"]
check("imported again (a new start time): made afresh", st.get("id") and st["id"] != pid and not st.get("gone")
      and nd.lists[st["id"]]["songs"] == ["s0"] and not st.get("edited"), st)

print("Stopped, and started again")
pid = st["id"]
done = dp.sync(nd, {"v": 1, "playlists": []}, done, now=1900)
check("Atlas stops: Doctor remembers it as stopped and leaves the playlist", done["playlists"]["spotify-A"].get("stopped")
      and pid in nd.lists, done["playlists"]["spotify-A"])
W7 = want({"key": "spotify-A", "name": "Night Drive", "since": "s3", "songs": ["s0", "s1"]})
done = dp.sync(nd, W7, done, now=2000)
st = done["playlists"]["spotify-A"]
check("imported again: the same playlist carries on", st["id"] == pid and nd.lists[pid]["songs"] == ["s0", "s1"]
      and not st.get("stopped"), (st, nd.lists[pid]))

print("When Navidrome fails")
nd.down = True
done = dp.sync(nd, W7, done, now=2100)
st = done["playlists"]["spotify-A"]
check("can't reach it: an error on the record, the playlist kept", st.get("error", "").startswith("Couldn't talk to Navidrome") and st["id"] == pid, st)
nd.down = False
done = dp.sync(nd, W7, done, now=2200)
check("  the next pass clears it", not done["playlists"]["spotify-A"].get("error"))
real = nd.__call__
W8 = want({"key": "spotify-B", "name": "Other", "since": "b1", "songs": ["z1"]})
nd2 = FakeNavidrome()
nd2.lists = nd.lists
nd2.n = nd.n
orig = FakeNavidrome.__call__


def refusing(self, method, params):
    if method == "createPlaylist":
        self.calls.append((method, params))
        return {"status": "failed", "error": {"code": 50, "message": "not allowed"}}
    return orig(self, method, params)


FakeNavidrome.__call__ = refusing
done2 = dp.sync(nd2, W8, {}, now=2300)
FakeNavidrome.__call__ = orig
check("Navidrome says no: its message on the record", done2["playlists"]["spotify-B"].get("error") == "Navidrome: not allowed", done2)

print("The worker")
TMP = tempfile.mkdtemp(prefix="doctor-playlists-test-")
wp, dpth = os.path.join(TMP, "atlas", "nd-playlists.json"), os.path.join(TMP, "doctor", "nd-playlists.json")
os.makedirs(os.path.dirname(wp))


class Stop(Exception):
    pass


def run_once(call, logged_in):
    def sleep(_):
        raise Stop
    try:
        dp.worker(call, logged_in, wp, dpth, sleep=sleep)
    except Stop:
        pass


nd3 = FakeNavidrome()
run_once(nd3, lambda: True)
check("no list from Atlas yet: nothing asked, nothing written", nd3.calls == [] and not os.path.exists(dpth))
json.dump(W1, open(wp, "w"))
run_once(nd3, lambda: False)
check("no Navidrome login: says so, asks nothing", dp.load(dpth).get("off") is True and nd3.calls == [], dp.load(dpth))
run_once(nd3, lambda: True)
d = dp.load(dpth)
check("with a login: makes it and writes the record", not d.get("off") and d["playlists"]["spotify-A"]["count"] == 2
      and len(nd3.lists) == 1, d)
shutil.rmtree(TMP, ignore_errors=True)

print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)

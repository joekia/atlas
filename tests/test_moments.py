"""Moments (moments1): server/atlas_moments.py on a made-up Navidrome database, asked over HTTP.

  python3 tests/test_moments.py

The table has the shape of Navidrome 0.65's (the end of tests/navidrome/memory.sh does it with a real one). Standard
library only.
"""
import hashlib
import http.client
import importlib.util
import json
import os
import shutil
import sqlite3
import sys
import tempfile
import threading
import urllib.parse

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TMP = tempfile.mkdtemp(prefix="atlas-moments-test-")
HOME, ND = os.path.join(TMP, "atlas"), os.path.join(TMP, "navidrome.db")
os.makedirs(os.path.join(HOME, "app6"))
os.environ.update(ATLAS_HOME=HOME, ATLAS_DOCTOR_DIR=os.path.join(TMP, "doctor"), ATLAS_TMP=os.path.join(TMP, "tmp"), ATLAS_ND_DB=ND)
spec = importlib.util.spec_from_file_location("atlas", os.path.join(ROOT, "server", "atlas.py"))
atlas = importlib.util.module_from_spec(spec)
try:
    spec.loader.exec_module(atlas)
except SyntaxError as e:
    print("  skipped: server/atlas.py needs a newer Python than %d.%d (%s)" % (sys.version_info[0], sys.version_info[1], e))
    sys.exit(0)
M, MOM = atlas.atlas_moments, atlas.MOMENTS
FILE, T0 = MOM.file, 20000 * 86400
bad, said, now = [], [], [T0]
MOM.clock, MOM.log = lambda: now[0], lambda *a: said.append(" ".join(map(str, a)))


def check(what, ok, more=""):
    print("  %s %s%s" % ("ok  " if ok else "BAD ", what, "" if ok or more == "" else "  %s" % (more,)))
    if not ok:
        bad.append(what)


# ---- the made-up Navidrome: song n is n minutes long

nd = sqlite3.connect(ND, isolation_level=None)
nd.execute("pragma journal_mode = wal")
nd.execute("""create table media_file (id varchar(255) not null primary key, path varchar(255) default '' not null, title varchar(255) default '' not null,
  album varchar(255) default '' not null, artist varchar(255) default '' not null, duration real default 0 not null,
  mbz_recording_id varchar default '' not null, missing boolean default false not null)""")


def put(sid, n, path=None, title=None, album="Album", rec=None, away=0):
    nd.execute("insert or replace into media_file values (?, ?, ?, ?, 'Artist', ?, ?, ?)",
               (sid, path or "Artist/Album/%02d.flac" % n, title or "Song %d" % n, album, n * 60 + 0.4, "REC-%d" % n if rec is None else rec, away))


def drop(sid):
    nd.execute("delete from media_file where id = ?", (sid,))


for i in range(1, 21):
    put("s%d" % i, i)

# ---- asking

handler = next(v for v in vars(atlas).values() if isinstance(v, type) and issubclass(v, atlas.BaseHTTPRequestHandler) and v is not atlas.BaseHTTPRequestHandler)
srv = atlas.ThreadingHTTPServer(("127.0.0.1", 0), handler)
threading.Thread(target=srv.serve_forever, daemon=True).start()


def ask(body=None, headers=None, who="joey"):
    c = http.client.HTTPConnection("127.0.0.1", srv.server_address[1], timeout=60)
    if isinstance(body, dict):
        body = {"who": who, **body}
    c.request("GET" if body is None else "POST", "/atlas/api/moments" + ("?" + urllib.parse.urlencode({"who": who}) if body is None else ""), body if body is None or isinstance(body, bytes) else json.dumps(body), headers or {})
    r = c.getresponse()
    raw = r.read()
    c.close()
    return r.status, json.loads(raw)


def one(mid, song="s1", at=30, kept=T0 - 100, **more):
    return dict({"id": mid, "song": song, "at": at, "kept": kept}, **more)


def add(*moments, who="joey"):
    return ask({"add": list(moments)}, who=who)


def moments(who="joey"):
    return {m["id"]: m for m in ask(who=who)[1]["moments"]}


def raw():
    with open(FILE, "rb") as f:
        return f.read()


check("before the first one: none, and asking made no file", ask() == (200, {"moments": []}) and not os.path.exists(FILE))
check("one is kept", add(one("a", at=42.26)) == (200, {"ok": True, "gone": []}))
check("and handed out with its song, to a tenth of a second", ask() == (200, {"moments": [
    {"id": "a", "song": "s1", "missing": False, "seconds": 60.4, "at": 42.3, "kept": T0 - 100, "title": "Song 1", "artist": "Artist", "album": "Album"}]}), ask())
was = raw()
check("sent twice, it is one moment", add(one("a", at=42.26))[0] == 200 and raw() == was)
check("sent again with other numbers, it stays what it was", add(one("a", "s2", 1))[0] == 200 and raw() == was)
check("several at once, the last one kept comes first", add(one("b", "s2", 0, T0 - 50), one("c", "s2", 120.4, T0 - 70))[0] == 200 and list(moments()) == ["b", "c", "a"], list(moments()))
check("one that says how a song is called has no need to: Navidrome knows", add(one("d", "s3", 5, title="Wrong"))[0] == 200 and moments()["d"]["title"] == "Song 3")

print("\n  -- taken away")
check("two are taken away", ask({"away": ["a", "d"]}) == (200, {"ok": True, "gone": []}) and set(moments()) == {"b", "c"})
check("  and nothing of their songs is left", set(json.loads(raw())["songs"]) == {"s2"})
check("a computer that was offline sends its old list: they stay away, and it hears so", add(one("a"), one("b", "s2"), one("e", "s4", 7)) == (200, {"ok": True, "gone": ["a"]}) and set(moments()) == {"b", "c", "e"})
was = raw()
check("taken away twice: nothing changes", ask({"away": ["a"]})[0] == 200 and raw() == was)
check("taken away before Atlas had it: it stays away when it comes", ask({"away": ["f"]})[0] == 200 and add(one("f"))[1]["gone"] == ["f"] and "f" not in moments())
check("one kept and one taken away in one request", ask({"add": [one("g", "s5")], "away": ["e"]})[0] == 200 and set(moments()) == {"b", "c", "g"})
check("the same one in both: away", ask({"add": [one("h")], "away": ["h"]}) == (200, {"ok": True, "gone": ["h"]}) and "h" not in moments())

print("\n  -- refused, in words, and nothing of the request is kept")
was = raw()
for what, m in [
    ("a second below 0", one("x", at=-0.1)),
    ("past the end of the song", one("x", at=62)),
    ("no second", one("x", at=None)),
    ("a second in quotes", one("x", at="30")),
    ("a second that is no number", one("x", at=float("nan"))),
    ("a second without end, in a song nobody knows", one("x", "nobody", at=float("inf"))),
    ("true for a second", one("x", at=True)),
    ("no time", one("x", kept=0)),
    ("a time that is no number", one("x", kept=float("nan"))),
    ("an id with a slash", one("../x")),
    ("an id with a line's end", one("x\n")),
    ("an id with another alphabet's digits", one("x\u0661")),
    ("no id", one("")),
    ("an id that is too long", one("x" * 65)),
    ("a song with odd marks", one("x", "s1'--")),
    ("a song that is a list", one("x", ["s1"])),
    ("not a moment", "x"),
]:
    code, got = add(one("fine"), m)
    check("refused: " + what, code == 400 and got["error"].endswith(".") and raw() == was and (got.get("id") == "x") == (isinstance(m, dict) and m["id"] == "x"), (code, got))
for what, body in [("nothing in it", {}), ("nobody's name", {"who": "", "away": ["b"]}), ("a name that is no text", {"who": 7, "away": ["b"]}), ("a list", []), ("not JSON", b"{"), ("nothing at all", b""), ("brackets without end", b"[" * 200000), ("not text", b"\xff\xfe"),
                   ("a name for a list", {"add": "a"}), ("an odd id to take away", {"away": ["a/b"]}), ("a number to take away", {"away": [1]}),
                   ("501 at once", {"away": ["n%d" % i for i in range(501)]})]:
    code, got = ask(body)
    check("refused: " + what, code == 400 and got["error"] and raw() == was, (code, got))
code, got = ask(b'{"add": "' + b"x" * M.LONGEST + b'"}')
check("refused: too long, and its sender hears why", code == 413 and got["error"] == "That is too much at once." and raw() == was, (code, got))
check("from a page on another site: refused", ask({"away": ["b"]}, {"Sec-Fetch-Site": "cross-site"})[0] == 403 and raw() == was)
check("the very end of a song is in it, a player's clock may be a little ahead", add(one("end", at=61))[0] == 200)
for ahead in (36000, 3 * 86400, 10 * 365 * 86400, float("inf")):
    check("a clock that is %s seconds ahead: kept, as of now" % ahead, add(one("ahead", kept=T0 + ahead))[0] == 200 and moments()["ahead"]["kept"] == T0)
    ask({"away": ["ahead"]})
    put_back = json.loads(raw())
    put_back["people"]["joey"]["gone"].remove("ahead")
    with open(FILE, "w") as f:
        json.dump(put_back, f, separators=(",", ":"))
check("half a letter in a name breaks nothing", add(one("half", "unknown", title="Ha\ud800lf  one"))[0] == 200 and moments()["half"]["title"] == "Half one")
check("  and a song nobody knows is said not to be in the library", moments()["half"]["song"] is None and not moments()["half"]["missing"])
ask({"away": ["end", "half"]})
most, M.MOST = M.MOST, sum(M.count(json.loads(raw())))
code, got = add(one("over"))
check("no room: said, and nothing is lost", code == 409 and "room" in got["error"] and set(moments()) == {"b", "c", "g"}, got)
check("  taking one away still works", ask({"away": ["g"]})[0] == 200 and "g" not in moments())
M.MOST = most

print("\n  -- each person has their own")
was = moments()
check("somebody else sees none of them", ask(who="guest") == (200, {"moments": []}))
check("  and takes none of them away", ask({"away": ["b", "c"]}, who="guest")[0] == 200 and moments() == was)
check("what they keep is theirs, also in a song that has one already", add(one("guest", "s2", 9), who="guest")[0] == 200 and set(moments("guest")) == {"guest"} and moments() == was)
check("a name in capitals is the same person, as in Navidrome", moments("JOEY") == was and moments("Guest") == moments("guest"))
check("a name with odd marks is one too", add(one("odd", "s2", 9), who="J\u00f6rg & S\u00f6hne?")[0] == 200 and set(moments("j\u00f6rg & s\u00f6hne?")) == {"odd"})
ask({"away": ["odd"]}, who="J\u00f6rg & S\u00f6hne?")
check("nobody's name: said", ask(who="")[0] == 400 and ask(who=" ")[1]["error"].endswith("."))
ask({"away": ["guest"]}, who="guest")
check("what one took away still finds the other's song", moments() == was and set(json.loads(raw())["songs"]) == {"s2"})

print("\n  -- the song is found again")
song_of = lambda mid: (moments()[mid]["song"], moments()[mid]["missing"])
drop("s2")
put("t2", 2)
check("replaced by another file at its place: the new id", song_of("b") == ("t2", False), song_of("b"))
MOM.look()
drop("t2")
put("u2", 2, "Moved/02.flac", rec="")
drop("s1")
check("then moved: by its names", song_of("b") == ("u2", False), song_of("b"))
MOM.look()
put("u2", 2, "Moved/02.flac", "Another name", rec="")
MOM.look()
drop("u2")
put("v2", 2, "Moved/02.flac", "Another name", rec="")
check("and again, by what it was called in between, which no request asked about", song_of("b") == ("v2", False) and moments()["b"]["title"] == "Another name", song_of("b"))
MOM.look()
put("v2", 2, "Moved/02.flac", "Another name", rec="", away=1)
check("its file is away: still its song, and said", song_of("b") == ("v2", True))
drop("v2")
check("taken out for good: kept, not in the library, and its name is known", song_of("b") == (None, False) and moments()["b"]["title"] == "Another name" and moments()["b"]["at"] == 0)
MOM.look()
put("s2", 2)
check("back as it was at first: it has its song again", song_of("b") == ("s2", False) and song_of("c") == ("s2", False), song_of("b"))
put("s2", 1, "Artist/Album/02.flac", "Song 2")
check("its file is a shorter one now: the second stays, and how long the song is, is said", (moments()["c"]["at"], moments()["c"]["seconds"]) == (120.4, 60.4), moments()["c"])
put("s2", 2)
put("s6", 6, "Best/6.flac", album="Best Of", rec="REC-7")
add(one("best", "s7", 8))
drop("s7")
check("another copy of the recording stands in for a song that is gone", song_of("best") == ("s6", False))
MOM.look()
put("t7", 7)
check("  until it is back itself, also with a new id", song_of("best") == ("t7", False), song_of("best"))
put("s8b", 8, "Twin/8.flac")
add(one("twin", "s8", 8))
drop("s8")
put("s8c", 8, "Twin/8c.flac")
check("two that would fit: none is guessed", song_of("twin") == (None, False), song_of("twin"))
check("kept with no connection, and the song had another id before it was sent: found by its names",
      add(one("late", "old-id", 9, title="song 10", artist="ARTIST", album="Album"))[0] == 200 and song_of("late") == ("s10", False), song_of("late"))

print("\n  -- Navidrome can't be read")
good = raw()
os.rename(ND, ND + ".x")
check("asked for them: said, never that the songs are gone", ask()[0] == 503 and "can't read Navidrome" in ask()[1]["error"], ask())
check("one to keep: said, to be sent again", add(one("z"))[0] == 503 and raw() == good)
check("one to take away needs no Navidrome", ask({"away": ["twin"]})[0] == 200)
check("the log says it once", sum("Navidrome" in s for s in said) == 1, said)
os.rename(ND + ".x", ND)
rows = nd.execute("select * from media_file").fetchall()
nd.execute("delete from media_file")
good = raw()
check("no songs at all of a sudden: not believed", ask()[0] == 503 and add(one("z"))[0] == 503 and raw() == good)
try:
    MOM.look()
except M.Unsure:
    pass
check("  also not by the hourly look", raw() == good)
nd.executemany("insert into media_file values (?, ?, ?, ?, ?, ?, ?, ?)", rows)
check("right again", ask()[0] == 200 and add(one("z", "s9"))[0] == 200)
before = hashlib.sha256(open(ND, "rb").read()).hexdigest()
add(one("y", "s9"))
MOM.look()
check("Navidrome's file is the same after all that as before it", hashlib.sha256(open(ND, "rb").read()).hexdigest() == before)

print("\n  -- the kept file")
good = raw()
real = {"replace": os.replace, "fsync": os.fsync}


def full(*a):
    raise OSError(28, "No space left on device")


for name in real:
    setattr(os, name, full)
    code, got = ask({"add": [one("lost")], "away": ["b"]})
    setattr(os, name, real[name])
    check("the disk is full at %s: said, and all as it was" % name, code == 503 and "couldn't keep" in got["error"] and raw() == good and "b" in moments(), (code, got))
with open(FILE + ".tmp", "wb") as f:
    f.write(good[:50])              # a stop in the middle of writing
check("a stop in the middle leaves the last whole one, and it goes on", "b" in moments() and add(one("after"))[0] == 200 and "after" in moments() and not os.path.exists(FILE + ".tmp"))
good = raw()
for what, broken in (("cut off", good[:len(good) // 2]), ("empty", b""), ("nonsense", b"nonsense"), ("a list", b"[]"), ("brackets without end", b"[" * 200000), ("a later Atlas's", good.replace(b'"v":1', b'"v":2')),
                     ("one with a moment of no song", good.replace(b'"song":"s2"', b'"song":"s99"'))):
    with open(FILE, "wb") as f:
        f.write(broken)
    codes = [ask()[0], add(one("q"))[0], ask({"away": ["b"]})[0]]
    try:
        MOM.look()
    except M.Unsure:
        codes.append(503)
    check("a kept file that is %s: said, and never written over" % what, codes == [503] * 4 and "can't read the moments" in ask()[1]["error"] and raw() == broken, codes)
with open(FILE, "wb") as f:
    f.write(good)
check("the right one back: fine again", "b" in moments())
check("the kept file isn't served", all(atlas.APP6_DIR in (atlas.safe_join(atlas.APP6_DIR, x) or atlas.APP6_DIR) for x in ("moments.json", "../moments.json")))

print("\n  -- many at once")
codes, was = [], set(moments())


def computer(n):
    for i in range(10):
        codes.append(ask({"add": [one("pc%d-%d" % (n, i), "s9", i), one("both-%d" % i, "s9", i)], "away": ["pc%d-%d" % (n, i - 1)] if i % 2 else []})[0])


threads = [threading.Thread(target=computer, args=(n,)) for n in range(8)]
[t.start() for t in threads]
[t.join() for t in threads]
want = {"both-%d" % i for i in range(10)} | {"pc%d-%d" % (n, i) for n in range(8) for i in range(1, 10, 2)}
check("eight computers keep and take away at once: nothing is lost, nothing is there twice", codes == [200] * 80 and set(moments()) - was == want, len(set(moments()) - was))

srv.shutdown()
shutil.rmtree(TMP, ignore_errors=True)
if bad:
    print("FAILED: %d" % len(bad))
    sys.exit(1)
print("  moments: all fine")

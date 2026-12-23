"""Playlists with a memory (plmemory1): server/atlas_memory.py on a made-up Navidrome database, asked over HTTP.

  python3 tests/test_playlist_memory.py

The tables have the shapes of Navidrome 0.65's (tests/navidrome/memory.sh does it with a real one). Standard library only.
"""
import hashlib
import http.client
import importlib.util
import json
import os
import random
import shutil
import sqlite3
import sys
import tempfile
import threading
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TMP = tempfile.mkdtemp(prefix="atlas-memory-test-")
HOME, DOCTOR, ND = os.path.join(TMP, "atlas"), os.path.join(TMP, "doctor"), os.path.join(TMP, "navidrome.db")
os.makedirs(os.path.join(HOME, "app6"))
os.makedirs(DOCTOR)
os.environ.update(ATLAS_HOME=HOME, ATLAS_DOCTOR_DIR=DOCTOR, ATLAS_TMP=os.path.join(TMP, "tmp"), ATLAS_ND_DB=ND)
spec = importlib.util.spec_from_file_location("atlas", os.path.join(ROOT, "server", "atlas.py"))
atlas = importlib.util.module_from_spec(spec)
try:
    spec.loader.exec_module(atlas)
except SyntaxError as e:
    print("  skipped: server/atlas.py needs a newer Python than %d.%d (%s)" % (sys.version_info[0], sys.version_info[1], e))
    sys.exit(0)
M, MEM = atlas.atlas_memory, atlas.MEMORY
FILE, DAY, T0 = MEM.file, 86400, 20000 * 86400
bad, said, now = [], [], [T0]
MEM.clock, MEM.log, M.EVERY = lambda: now[0], lambda *a: said.append(" ".join(map(str, a))), 0


def check(what, ok, more=""):
    print("  %s %s%s" % ("ok  " if ok else "BAD ", what, "" if ok or more == "" else "  %s" % (more,)))
    if not ok:
        bad.append(what)


# ---- the made-up Navidrome

def make(path):
    con = sqlite3.connect(path, isolation_level=None)
    con.execute("pragma journal_mode = wal")
    con.executescript("""
      create table user (id varchar(255) primary key, user_name varchar(255));
      create table media_file (id varchar(255) not null primary key, path varchar(255) default '' not null, title varchar(255) default '' not null,
        album varchar(255) default '' not null, artist varchar(255) default '' not null, mbz_recording_id varchar default '' not null,
        missing boolean default false not null);
      create table playlist (id varchar(255) not null primary key, name varchar(255) collate nocase default '' not null,
        comment varchar(255) default '' not null, song_count integer default 0 not null, public bool default false not null,
        rules varchar, owner_id varchar(255) not null references user on update cascade on delete cascade, uploaded_image varchar default '' not null);
      create table playlist_tracks (id integer default 0 not null, playlist_id varchar(255) not null references playlist
        on update cascade on delete cascade, media_file_id varchar(255) not null);
      create unique index playlist_tracks_pos on playlist_tracks (playlist_id, id);
      insert into user values ('u1', 'joey');""")
    con.executemany("insert into media_file values (?, ?, ?, ?, ?, ?, 0)", [song(i) for i in range(1, 61)])
    return con


def song(i):
    return "s%d" % i, "Artist %d/Album/%02d.flac" % (i % 5, i), "Song %d" % i, "Album", "Artist %d" % (i % 5), "REC-%d" % i


def put(pid, name, songs, comment="", public=0, rules=None, con=None):
    con = con or nd
    con.execute("begin")
    con.execute("insert into playlist values (?, ?, ?, ?, ?, ?, 'u1', '') on conflict (id) do update set name = excluded.name, comment = excluded.comment, "
                "song_count = excluded.song_count, public = excluded.public, rules = excluded.rules", (pid, name, comment, len(songs), public, rules))
    con.execute("delete from playlist_tracks where playlist_id = ?", (pid,))
    con.executemany("insert into playlist_tracks values (?, ?, ?)", [(n + 1, pid, "s%s" % s) for n, s in enumerate(songs)])
    con.execute("commit")


def drop(pid):
    nd.execute("delete from playlist_tracks where playlist_id = ?", (pid,))
    nd.execute("delete from playlist where id = ?", (pid,))


nd = make(ND)

# ---- asking

handler = next(v for v in vars(atlas).values() if isinstance(v, type) and issubclass(v, atlas.BaseHTTPRequestHandler) and v is not atlas.BaseHTTPRequestHandler)
srv = atlas.ThreadingHTTPServer(("127.0.0.1", 0), handler)
threading.Thread(target=srv.serve_forever, daemon=True).start()


def ask(q="", body=None, headers=None):
    c = http.client.HTTPConnection("127.0.0.1", srv.server_address[1], timeout=60)
    c.request("GET" if body is None else "POST", "/atlas/api/playlist-memory" + q, None if body is None else json.dumps(body), headers or {})
    r = c.getresponse()
    raw = r.read()
    c.close()
    return r.status, json.loads(raw)


def look(after=0):
    now[0] += after
    return ask(body={"action": "look"})


def versions(pid):
    return ask("?id=" + pid)[1]["versions"]


def songs(pid, at):
    return ask("?id=%s&at=%s" % (pid, at))[1]["songs"]


def all_kept():
    """Every row in the kept file, to see that nothing happened to it."""
    with sqlite3.connect(FILE) as con:
        return [con.execute("select * from %s order by 1" % t).fetchall() for t in ("song", "playlist", "version", "fact")]


code, got = ask()
check("before the first look: nothing kept, said in words", code == 200 and got["playlists"] == [] and got["none"].startswith("Nothing is kept yet") and not got["looked"], got)
check("the same of one playlist", ask("?id=p1")[1]["versions"] == [] and ask("?id=p1")[1]["none"].startswith("Nothing is kept yet"))
check("and asking made no file", not os.path.exists(FILE))

put("p1", "Night", [1, 2, 3, 4, 5], "for the road")
put("p2", "Day", [1, 1, 2], public=1)
put("smart", "Newest", [7, 8], rules=b'{"all":[]}')
check("a look answers when it is done", look() == (200, {"ok": True, "looked": T0}), look())
got = ask()[1]
check("a playlist that hasn't changed isn't in the list, and that is said", got["playlists"] == [] and got["none"].startswith("No playlist has changed") and got["looked"] == T0, got)
got = ask("?id=p1")[1]
check("its one version is there to see", len(got["versions"]) == 1 and got["versions"][0] == {
    "at": got["versions"][0]["at"], "from": T0, "until": 0, "name": "Night", "comment": "for the road", "songs": 5, "next": None} and got["none"].startswith("This playlist hasn't changed") and got["owner"] == "joey", got)
was = all_kept()
look(3600)
check("nothing changed: a look keeps nothing new", all_kept()[:3] == was[:3] and ask()[1]["looked"] == T0 + 3600)

put("p1", "Late night", [5, 1, 2, 9], "for the road")
look(3600)
v = versions("p1")
check("changed: how it was stays, newest first, with what the change did", len(v) == 2 and v[1]["next"] == {"added": 1, "removed": 2, "moved": 1, "renamed": True, "comment": False}
      and v[0]["next"] is None and (v[1]["from"], v[1]["until"], v[0]["from"], v[0]["until"]) == (T0, T0 + 7200, T0 + 7200, 0) and v[1]["name"] == "Night", v)
got = ask()[1]
check("now the list has it", [(p["id"], p["name"], p["songs"], p["versions"], p["gone"]) for p in got["playlists"]] == [("p1", "Late night", 4, 2, 0)] and got["none"] == "", got)
got = ask("?id=p1&at=%d" % v[1]["at"])[1]
check("the old songs in order, with their ids", [s["id"] for s in got["songs"]] == ["s1", "s2", "s3", "s4", "s5"] and got["lost"] == 0 and got["comment"] == "for the road" and got["name"] == "Night", got)
check("a song with its title, artist and album", got["songs"][0] == {"id": "s1", "missing": False, "title": "Song 1", "artist": "Artist 1", "album": "Album"}, got["songs"][0])
check("a song that is in it twice is twice", [s["id"] for s in songs("p2", versions("p2")[0]["at"])] == ["s1", "s1", "s2"])
put("p1", "Late night", [5, 1, 2, 9], "for the road", public=1)
look(3600)
check("made public: no new version, and the newest one says so", len(versions("p1")) == 2 and ask("?id=p1&at=%d" % v[0]["at"])[1]["public"] is True and ask("?id=p1&at=%d" % v[1]["at"])[1]["public"] is False)
put("p1", "Late night", [5, 1, 2, 9], "other words", public=1)
look(3600)
check("another comment is a new version", versions("p1")[1]["next"] == {"added": 0, "removed": 0, "moved": 0, "renamed": False, "comment": True})
check("a version that isn't kept: 404, in words", all(ask("?id=p1&at=" + x)[0] == 404 for x in ("999", "x", "-1", "9" * 30, "%C2%B2")) and ask("?id=p2&at=%d" % v[0]["at"])[0] == 404)
check("a playlist nobody knows: nothing kept, in words", ask("?id=zzz") [1]["none"] == "Nothing is kept of this playlist yet." and ask("?id=smart")[1]["versions"] == [])

print("\n  -- what a change did")
A = list(range(10))
for what, new, want in [
    ("nothing", A, (0, 0, 0)), ("one at the end", A + [77], (1, 0, 0)), ("one from the middle", A[:4] + A[5:], (0, 1, 0)),
    ("the first to the end", A[1:] + [0], (0, 0, 1)), ("the last to the front", [9] + A[:9], (0, 0, 1)), ("two swapped", [1, 0] + A[2:], (0, 0, 1)),
    ("turned around", A[::-1], (0, 0, 9)), ("emptied", [], (0, 10, 0)), ("one twice", A + [3], (1, 0, 0)), ("one of two", A[:5], (0, 5, 0)),
]:
    check("%s: %d added, %d taken out, %d moved" % ((what,) + want), M.changes(A, new) == want, M.changes(A, new))
rnd = random.Random(1)
for _ in range(300):
    a, b = [[rnd.randrange(6) for _ in range(rnd.randrange(9))] for _ in "ab"]
    add, out, moved = M.changes(a, b)
    if len(a) - out + add != len(b) or min(add, out, moved) < 0 or M.changes(b, a) != (out, add, moved) or (not (add or out or moved)) != (a == b):
        check("counts that add up for %s and %s" % (a, b), False, (add, out, moved))
check("numbers come back as they went in", all(M.unpack(M.pack(x)) == x for x in ([], [7], [5, 1, 1, 9000000, 2], A)))

print("\n  -- deleted")
drop("p2")
look(3600)
p2 = [p for p in ask()[1]["playlists"] if p["id"] == "p2"][0]
check("a deleted playlist is in the list, first, though it never changed", ask()[1]["playlists"][0]["id"] == "p2" and p2["songs"] == 3 and p2["gone"] == now[0] and p2["seen"] == now[0] - 3600, p2)
v = versions("p2")
check("and its songs can still be had", v[0]["until"] == now[0] and [s["id"] for s in songs("p2", v[0]["at"])] == ["s1", "s1", "s2"])
put("p2b", "Day", [1, 1, 2])
look(3600)
check("made again under a new id: another playlist, and the deleted one stays deleted", versions("p2b")[0]["from"] == now[0] and ask("?id=p2")[1]["gone"] > 0 and len(versions("p2")) == 1)
put("p2", "Day", [1, 1, 2], public=1)
look(3600)
check("back under its old id (a restored backup): not deleted any more", ask("?id=p2")[1]["gone"] == 0 and versions("p2")[0]["until"] == 0 and len(versions("p2")) == 1)

print("\n  -- a deleted one that was made again")
FOLDERS = os.path.join(HOME, "playlist-folders.json")


def folders(**held):
    with open(FOLDERS, "w") as f:
        json.dump({"v": 1, "folders": [{"id": "f1", "name": "Trips"}], "in": held}, f)


def back(old, new, after=60):
    now[0] += after
    return ask(body={"action": "back", "id": old, "as": new})


state = lambda pid: (lambda got: (got.get("folder"), got.get("cover"), got.get("gone")))(ask("?id=" + pid)[1])
put("b1", "Road", [1, 2, 2, 3], "by car")
folders(b1="f1")
look(3600)
check("the folder it is in, and no cover of its own", state("b1") == ("f1", False, 0), state("b1"))
nd.execute("update playlist set uploaded_image = 'b1.jpg' where id = 'b1'")
with open(FOLDERS, "w") as f:
    f.write("{half")
look(3600)
check("a cover of its own is known, and folders that can't be read take nothing away", state("b1") == ("f1", True, 0) and len(versions("b1")) == 1, state("b1"))
folders(b1="f1")
put("b1", "Road", [1, 2, 2, 3, 4], "by car")
look(3600)
drop("b1")
folders()
look(3600)
check("deleted: where it was and that it had a cover are still known", state("b1") == ("f1", True, now[0]), state("b1"))
was = all_kept()
check("not made again yet: refused, and nothing changes", [back("b1", "b2", 0)[0], back("b1", "b1", 0)[0], back("b1", "p1", 0)[0], back("p1", "p2", 0)[0]] == [409] * 4 and all_kept()[:3] == was[:3])
check("a request that isn't whole: refused", [ask(body=b)[0] for b in ({"action": "back"}, {"action": "back", "id": "b1"}, {"action": "back", "id": "b1", "as": 7}, {"action": "back", "id": "", "as": "b2"})] == [400] * 4)
put("b2", "Road", [1, 2, 2, 3, 4], "by car", public=1)
old = versions("b1")
code, got = back("b1", "b2")
v = versions("b2")
check("made again: its versions go on under the new id", code == 200 and got["ok"] and [(x["at"], x["from"]) for x in v] == [(x["at"], x["from"]) for x in old] and v[0]["until"] == 0 and [s["id"] for s in songs("b2", v[1]["at"])] == ["s1", "s2", "s2", "s3"], v)
check("who may see it is as it is now", ask("?id=b2&at=%d" % v[0]["at"])[1]["public"] is True)
check("and it is no longer among the deleted ones", not any(p["id"] == "b1" for p in ask()[1]["playlists"]) and ask("?id=b1")[1]["versions"] == [] and state("b2") == ("", False, 0))
was = all_kept()
check("asked again: the same answer, and nothing changes", back("b1", "b2")[0] == 200 and all_kept()[:3] == was[:3])
look(3600)
check("the next look has nothing to add", all_kept()[:3] == was[:3])
drop("b2")
look(3600)
check("deleted once more: there with all its versions", [x["at"] for x in versions("b2")] == [x["at"] for x in v] and state("b2")[2] == now[0])
put("b3", "Road", [1, 2, 2, 3], "by car")
check("made again as an older version: that one is a new version, after the last one", back("b2", "b3")[0] == 200 and [x["songs"] for x in versions("b3")] == [4, 5, 4] and versions("b3")[1]["next"]["removed"] == 1 and versions("b3")[1]["until"] < now[0], versions("b3"))
put("b4", "Other", [9])
drop("b3")
look(3600)
nd.execute("insert or ignore into user values ('u2', 'ann')")
nd.execute("update playlist set owner_id = 'u2' where id = 'b4'")
check("somebody else's playlist: they stay two", back("b3", "b4")[0] == 409 and len(versions("b3")) == 3)
drop("b4")
look(3600)

print("\n  -- not kept")
NOTE = "AudioMuse mood mix. A fresh one replaces it each time AudioMuse re-clusters."
put("m1", "Rock_Indie_Medium_Relaxed_Happy_automatic", [1])
put("m2", "Rock_automatic (2)", [2])
put("m3", "Relaxed & Happy · Rock, Indie", [3], NOTE)
put("m4", "Hip-Hop, Pop", [4], NOTE)
put("m5", "Slow, Relaxed & Sad · Pop 2", [5], NOTE)
with open(os.path.join(DOCTOR, "moodlists.json"), "w") as f:
    json.dump({"managed": {"m4": {"original": "Hip-Hop_Pop_Medium_automatic", "friendly": "Hip-Hop, Pop", "named": "Hip-Hop, Pop"}}}, f)
put("o1", "Relaxed & Happy · mine", [6])
put("o2", "automatic", [7])
look(3600)
check("AudioMuse's mixes: neither by the name it gives nor by the one Doctor does", not any(versions(m) for m in ("m1", "m2", "m3", "m4", "m5")))
check("somebody's own with such a name is kept", all(versions(o) for o in ("o1", "o2")))
put("m4", "Gym", [4, 5], NOTE)
put("m3", "Sunday", [3], NOTE)
look(3600)
check("a mix renamed by hand is somebody's own from then on", len(versions("m4")) == len(versions("m3")) == 1)
drop("m1")
look(3600)
check("a mix that goes is no deleted playlist", not any(p["id"] == "m1" for p in ask()[1]["playlists"]))
put("p2b", "Day", [1, 9, 9], rules='{"all":[]}')
look(3600)
check("one that becomes smart is left as it was, not deleted", len(versions("p2b")) == 1 and ask("?id=p2b")[1]["gone"] == 0)
put("p2b", "Day", [1, 1, 2])

print("\n  -- finding a song again")
put("f", "Find", [10, 11, 12, 13, 14, 15, 16, 17])
look(3600)
at = versions("f")[0]["at"]
nd.execute("update media_file set missing = 1 where id = 's10'")                                                            # its drive is away
look(3600)
check("a song whose file is away stays in its playlist, which hasn't changed", len(versions("f")) == 1)
nd.execute("update media_file set path = 'moved.flac', title = 'Song eleven' where id = 's11'")                             # renamed, known by a look
look(3600)
check("a song with another name or place is still the same song", len(versions("f")) == 1)
nd.execute("update media_file set id = 'n11', mbz_recording_id = '' where id = 's11'")                                       # by its new path
nd.execute("update media_file set id = 'n12', path = 'elsewhere', title = 'x' where id = 's12'")                             # by its recording
nd.execute("update media_file set id = 'n13', path = 'elsewhere 2', mbz_recording_id = '', title = 'SONG  13' where id = 's13'")   # by its names
nd.execute("update media_file set id = 'n14', path = 'elsewhere 3', mbz_recording_id = '' where id = 's14'")                 # two such songs
nd.execute("insert into media_file values ('n14b', 'elsewhere 4', 'Song 14', 'Album', 'Artist 4', '', 0)")
nd.execute("update media_file set id = 'n15', path = 'elsewhere 5' where id = 's15'")                                        # two of one recording, one on the album
nd.execute("insert into media_file values ('n15b', 'elsewhere 6', 'Song 15', 'Best of', 'Artist 0', 'rec-15', 0)")
nd.execute("delete from media_file where id = 's16'")
got = ask("?id=f&at=%d" % at)[1]
check("away: its own id, and that it is away", (got["songs"][0]["id"], got["songs"][0]["missing"]) == ("s10", True), got["songs"][0])
check("found by the path of the last look", got["songs"][1]["id"] == "n11", got["songs"][1])
check("found by its recording id, in capitals or not", got["songs"][2]["id"] == "n12")
check("found by artist, title and album, in capitals or not", got["songs"][3]["id"] == "n13")
check("two that fit: none is picked", got["songs"][4]["id"] is None and got["songs"][4]["title"] == "Song 14")
check("two of one recording: the one on its album", got["songs"][5]["id"] == "n15")
check("gone: no id, with its title and artist", (got["songs"][6]["id"], got["songs"][6]["title"], got["songs"][6]["artist"], got["songs"][6]["missing"]) == (None, "Song 16", "Artist 1", False))
check("still there: its own id", got["songs"][7]["id"] == "s17" and got["lost"] == 2)
first = lambda: (lambda s: (s["id"], s["missing"]))(songs("f", at)[0])
nd.execute("insert into media_file values ('n10', 'elsewhere 7', 'Song 10', 'Best of', 'Artist 0', 'rec-10', 0)")
check("away, and there is another copy: still its own id, because the copy may be in the same playlist", first() == ("s10", True), first())
nd.execute("update media_file set path = (select path from media_file where id = 's10') where id = 'n10'")
check("away, and its file is there under another id: that one", first() == ("n10", False), first())
nd.execute("update media_file set path = 'elsewhere 7' where id = 'n10'")
nd.execute("delete from media_file where id = 's10'")
check("gone for good: then the copy is the best there is", first() == ("n10", False), first())

print("\n  -- a Navidrome that can't be right")
drop("f")
look(3600)
good, plain = all_kept(), ask()[1]


def refused(what, words):
    code, got = look(3600)
    check(what, code == 503 and words in got["error"] and all_kept() == good, (code, got))
    seen = ask()[1]
    check("  what is kept can still be seen, with why the last look failed", seen["error"] == got["error"] and seen["playlists"] == plain["playlists"] and seen["looked"] == plain["looked"])


nd.execute("pragma wal_checkpoint(truncate)")
nd.close()
shutil.copy(ND, ND + ".good")
whole = open(ND, "rb").read()


def swap(raw):
    for x in ("", "-wal", "-shm"):
        if os.path.exists(ND + x):
            os.remove(ND + x)
    if raw is not None:
        with open(ND, "wb") as f:
            f.write(raw)


def change(*sql):
    swap(whole)
    con = sqlite3.connect(ND, isolation_level=None)
    for s in sql:
        con.execute(s)
    return con


swap(None)
refused("no database", "can't read Navidrome")
check("  and the songs of a version say so too, instead of calling them lost", ask("?id=p1&at=%d" % versions("p1")[0]["at"])[0] == 503)
swap(b"")
refused("an empty file", "isn't as Atlas knows it")
swap(b"nonsense " * 5000)
refused("not a database", "can't read Navidrome")
for part in (0.15, 0.4, 0.7, 0.95):
    swap(whole[:int(len(whole) * part) // 4096 * 4096])
    code, got = look(3600)
    check("the first %d%% of it: refused, or read as it is" % (part * 100), all_kept()[:3] == good[:3] and (code == 503 or part == 0.95), (code, got))
good, plain = all_kept(), ask()[1]
change("delete from playlist_tracks", "delete from playlist").close()
refused("no playlists all of a sudden", "no playlists at all")
change("delete from media_file").close()
refused("no songs all of a sudden", "no songs at all")
change("delete from playlist_tracks").close()
refused("every playlist empty all of a sudden", "every playlist empty")
change("drop table playlist_tracks").close()
refused("a table that isn't there", "can't read Navidrome")
con = change("pragma locking_mode = exclusive", "begin exclusive")
was, atlas.atlas_memory.opened = M.opened, lambda db: sqlite3.connect("file:%s?mode=ro" % db, uri=True, timeout=0.2)
refused("locked", "can't read Navidrome")
M.opened = was
con.close()
change("pragma journal_mode = delete").close()
refused("no longer in WAL mode, where reading would lock Navidrome out", "isn't as Atlas knows it")
swap(whole)
code, got = look(3600)
check("right again: all as it was, nothing deleted, no word of a fault", code == 200 and all_kept()[:3] == good[:3] and ask()[1]["error"] == "", got)
check("a fault is in the log once, not every hour", sum("no database" in s or "unable to open" in s for s in said) == 1, said)
nd = sqlite3.connect(ND, isolation_level=None)
put("p1", "Late night", [], "other words", public=1)
look(3600)
check("one playlist really emptied: a version of its own, and the one before it stays whole", (versions("p1")[0]["songs"], versions("p1")[1]["songs"]) == (0, 4) and versions("p1")[1]["next"]["removed"] == 4)

print("\n  -- the first look")
kept_file, FILE = FILE, os.path.join(TMP, "first.db")
MEM.file, MEM.checked = FILE, False
tables = M.TABLES
for what, broken in (("before the tables", "nonsense;"), ("after some of them", tables.split("create index")[0] + "nonsense;")):
    M.TABLES = broken
    check("it breaks off %s: said" % what, look(60)[0] == 503 and "couldn't keep" in ask()[1]["error"], ask())
    check("  and no half file is left, that could never be read", not [f for f in os.listdir(TMP) if f.startswith("first.db")], os.listdir(TMP))
M.TABLES = tables
with open("%s.%d.new" % (FILE, os.getpid()), "wb") as f:
    f.write(whole[:4096])           # one that was killed there
check("then it goes on by itself", look(60)[0] == 200 and versions("p1") and [f for f in os.listdir(TMP) if f.startswith("first.db")] == ["first.db"], os.listdir(TMP))
FILE = MEM.file = kept_file
MEM.checked = False

print("\n  -- the kept file")
con = sqlite3.connect(ND, isolation_level=None)
con.execute("begin immediate")
con.execute("update playlist set name = 'half' where id = 'p1'")
check("while Navidrome is writing, a look sees what was there before", look(3600)[0] == 200 and versions("p1")[0]["name"] == "Late night")
con.execute("rollback")
con.close()
raw = open(FILE, "rb").read()
for what, broken in (("cut off", raw[:len(raw) // 2]), ("nonsense", b"nonsense " * 900), ("another program's", None)):
    os.remove(FILE)
    if broken is None:
        with sqlite3.connect(FILE) as con:
            con.execute("create table notes (x)")
        con.close()
        broken = open(FILE, "rb").read()
    else:
        with open(FILE, "wb") as f:
            f.write(broken)
    MEM.checked = False
    check("a kept file that is %s: said, for every question" % what, [ask()[0], ask("?id=p1")[0], ask("?id=p1&at=1")[0], look(3600)[0]] == [503] * 4 and "can't read the playlists it keeps" in ask()[1]["error"])
    check("  and never written over", open(FILE, "rb").read() == broken)
with open(FILE, "wb") as f:
    f.write(raw)
MEM.checked = False
check("the right one back: fine again", look(3600)[0] == 200)
was, take = all_kept(), MEM.thin
MEM.thin = lambda *a: 1 / 0
put("p1", "Broken off", [1, 2])
try:
    MEM.look()
except ZeroDivisionError:
    pass
check("a look that breaks off half way leaves nothing behind", all_kept() == was)
MEM.thin = take
check("and the next one keeps it", look(3600)[0] == 200 and versions("p1")[0]["name"] == "Broken off")

print("\n  -- two looks at once")
M.EVERY, looks, was = 0.5, [], MEM.look_once
MEM.look_once = lambda: (looks.append(time.monotonic()), was())[1]
put("p1", "Twice", [1, 2, 3])
n = len(versions("p1"))
threads = [threading.Thread(target=look) for _ in range(8)]
[t.start() for t in threads]
[t.join() for t in threads]
check("eight asked for at once: one new version, and no eight looks", len(versions("p1")) == n + 1 and len(looks) <= 2, (len(versions("p1")) - n, len(looks)))
put("p1", "Right after", [1, 2, 3])
look()
check("one asked for right after another waits its turn, and sees what there is now", versions("p1")[0]["name"] == "Right after" and looks[-1] - looks[-2] >= 0.49)
M.EVERY, MEM.look_once = 0, was
other = M.Memory(FILE, ND, MEM.mixes, MEM.log, MEM.clock)
put("p1", "Two Atlases", [1, 2, 3])
n, threads = len(versions("p1")), [threading.Thread(target=m.look) for m in (MEM, other)]
[t.start() for t in threads]
[t.join() for t in threads]
check("two Atlases at once: one new version, and neither failed", len(versions("p1")) == n + 1 and MEM.error == other.error == "", (MEM.error, other.error))
check("not a look: refused", [ask(body=b)[0] for b in ({}, {"action": "x"}, [], "look")] == [400] * 4)
check("from a page on another site: refused", ask(body={"action": "look"}, headers={"Sec-Fetch-Site": "cross-site"})[0] == 403)
check("the kept file isn't served", all(atlas.APP6_DIR in atlas.safe_join(atlas.APP6_DIR, x) if atlas.safe_join(atlas.APP6_DIR, x) else True for x in ("playlist-memory.db", "../playlist-memory.db")))

print("\n  -- what stood for a night")
kept_file, FILE = FILE, os.path.join(TMP, "night.db")
MEM.file, MEM.checked, was_now = FILE, False, now[0]
for hour, name, some in ((0, "Begun", [1]), (2, "Finished in the evening", [1, 2, 3]), (14, "Spoiled in the morning", [1]), (15, "And again", [2]), (23, "Later", [2, 3])):
    now[0] = T0 + hour * 3600          # 9 PM, 9 AM, 10 AM and 6 PM in New York: all of them are one day in UTC
    put("night", name, some)
    look()
nights = {}
for n in range(1, 95):
    now[0] = T0 + n * DAY + 23 * 3600
    look()
    nights[n] = [x["name"] for x in versions("night")][::-1]
want = ["Finished in the evening", "And again", "Later"]
check("it stays for 90 days, also when it was spoiled on the same day in UTC", len(nights[12]) == 5 and nights[16] == nights[60] == nights[88] == want, (nights[12], nights[16], nights[88]))
check("after that, the last one of a week", nights[94] == ["Later"], nights[94])
drop("night")
MEM.file, MEM.checked, now[0] = kept_file, False, was_now
FILE = kept_file

print("\n  -- the only playlist there is")
srv_file, FILE = FILE, os.path.join(TMP, "single.db")
MEM.file, MEM.checked = FILE, False
others = nd.execute("select id from playlist where id != 'p1' and rules is null").fetchall()
for (pid,) in others + [(r[0],) for r in nd.execute("select id from playlist where rules is not null").fetchall()]:
    drop(pid)
put("p1", "The only one", [1, 2])
look()
drop("p1")
check("deleted: that is believed, and it is among the deleted ones", look(3600)[0] == 200 and [p["id"] for p in ask()[1]["playlists"]] == ["p1"] and ask("?id=p1")[1]["gone"] == now[0])
put("p1", "Two Atlases", [1, 2, 3])

print("\n  -- thinning")
FILE = os.path.join(TMP, "thin.db")
MEM.file, MEM.checked = FILE, False
now[0] = T0
look()
names = []


def day(n, *lists):
    """Day n, with these versions of p1, two hours apart from 8 o'clock."""
    for i, s in enumerate(lists):
        now[0] = T0 + n * DAY + (8 + 2 * i) * 3600
        put("p1", "Day %d.%d" % (n, i), s)
        look()


day(0, [1], [1, 2], [1, 2, 3])
day(1, [1, 2, 3, 4], [1, 2, 3, 4, 5], [9])
for n in range(2, 14):
    now[0] = T0 + n * DAY
    look()
check("all versions of the last 14 days are there", [v["name"] for v in versions("p1")] == ["Day 1.2", "Day 1.1", "Day 1.0", "Day 0.2", "Day 0.1", "Day 0.0", "Two Atlases"])
for n in range(14, 17):
    now[0] = T0 + n * DAY
    look()
v = versions("p1")
check("after that, the state before a day's changes and the one after them", [x["name"] for x in v] == ["Day 1.2", "Day 0.2", "Two Atlases"], [x["name"] for x in v])
check("what changed is counted against the one that is next now", v[1]["next"] == {"added": 1, "removed": 3, "moved": 0, "renamed": True, "comment": False}, v[1])
check("and it still says until when it was so", v[1]["until"] == T0 + DAY + 8 * 3600)
drop("p1")
look(3600)
gone_at = now[0]
for n in range(17, 130):
    now[0] = T0 + n * DAY
    put("p2", "Every day", [1, 2, n % 50 + 1])
    look()
v = versions("p2")
ages = [(now[0] - x["from"]) // DAY for x in v]
check("one a day until 90 days, then one a week", [a for a in ages if a < 90] == list(range(90)) and [b - a for a, b in zip([a for a in ages if a >= 90][:-1], [a for a in ages if a >= 90][1:])].count(7) >= 2, ages[80:])
for n in range(130, 1000, 1):
    now[0] = T0 + n * DAY
    put("p2", "Every day", [1, 2, n % 50 + 1])
    look()
ages = [(now[0] - x["from"]) // DAY for x in versions("p2")]
check("one every 30 days after a year", len([a for a in ages if a < 90]) == 90 and 38 <= len([a for a in ages if 90 <= a < 365]) <= 41 and 20 <= len([a for a in ages if a >= 365]) <= 23, (len(ages), ages[88:]))
check("a deleted playlist's last version stays for years", [x["name"] for x in versions("p1")] == ["Day 1.2"] and ask("?id=p1")[1]["gone"] == gone_at)

print("\n  -- a clock that is wrong")
n = len(versions("p2"))
now[0] += 4000 * DAY
put("p2", "Far ahead", [1])
for _ in range(20):
    look(3600)
check("years ahead, for less than a day: nothing is thinned out", len(versions("p2")) == n + 1)
now[0] = T0 + 1000 * DAY
put("p2", "Back again", [1, 2])
look()
v = versions("p2")
check("back again: the newest is the newest whatever the clock said", v[0]["name"] == "Back again" and v[1]["name"] == "Far ahead" and v[0]["until"] == 0 and all(x["until"] == 0 or x["until"] >= x["from"] for x in v))
now[0] = T0 - 900 * DAY
put("p2", "Long ago", [2])
look()
look(3600)
check("years back: nothing is thinned out, nothing is deleted", len(versions("p2")) == n + 3 and versions("p2")[0]["name"] == "Long ago" and not ask("?id=p2")[1]["gone"])
now[0] = T0 + 1001 * DAY
look()
look(DAY)
check("right again: it goes on as before", n - 3 <= len(versions("p2")) <= n + 4 and versions("p2")[0]["name"] == "Long ago")

print("\n  -- the most it may weigh")
rnd = random.Random(2)
nd.executemany("insert or ignore into media_file values (?, ?, ?, ?, ?, ?, 0)", [song(i) for i in range(61, 3000)])
for i in range(16):
    put("d%d" % i, "Deleted %d" % i, rnd.sample(range(1, 3000), 1500))
    look(60)
for i in range(16):
    drop("d%d" % i)
    look(60)
for i in range(60):
    put("big", "Big %d" % i, rnd.sample(range(1, 3000), 1500))
    look(60)
size, songs_kept = os.path.getsize(FILE), len(all_kept()[0])
most, M.MOST = M.MOST, size * 85 // 100
look(60)
left = [int(v["name"][4:]) for v in versions("big")]
check("above it, the file is made smaller", os.path.getsize(FILE) <= M.MOST, (size, os.path.getsize(FILE)))
check("the oldest of the earlier versions go first, whichever playlist they are of", left == list(range(59, 59 - len(left), -1)) and 1 < len(left) < 60 and len(versions("p2")) <= 3, (left, versions("p2")))
check("the last one of every deleted playlist is still there", all(len(versions("d%d" % i)) == 1 for i in range(16)))
steps = []
while not steps or any(steps[-1][1]):
    M.MOST = os.path.getsize(FILE) * 98 // 100
    look(60)
    steps.append((len(versions("big")), [len(versions("d%d" % i)) for i in range(16)]))
check("then the deleted ones, the first deleted first", all(sum(d) == 16 or n == 1 for n, d in steps) and all(d == sorted(d) for _n, d in steps) and len({sum(d) for _n, d in steps}) >= 3, steps)
M.MOST = 1000
look(60)
check("how the playlists are now is never dropped", versions("big")[0]["name"] == "Big 59" and len(songs("big", versions("big")[0]["at"])) == 1500 and not any(versions("d%d" % i) for i in range(16)) and versions("p2"))
check("and the songs nobody needs went too", len(all_kept()[0]) < songs_kept)
M.MOST = most
put("big", "Big again", [1, 2, 2990])
look(60)
check("it goes on after that", [v["name"] for v in versions("big")] == ["Big again", "Big 59"] and [s["title"] for s in songs("big", versions("big")[0]["at"])] == ["Song 1", "Song 2", "Song 2990"])

nd.execute("pragma wal_checkpoint(truncate)")
h = hashlib.sha256(open(ND, "rb").read()).hexdigest()
look(60)
ask("?id=big&at=%d" % versions("big")[0]["at"])
check("Navidrome's file is the same after a look as before it", hashlib.sha256(open(ND, "rb").read()).hexdigest() == h)

srv.shutdown()
nd.close()
shutil.rmtree(TMP, ignore_errors=True)
if bad:
    print("FAILED: %d" % len(bad))
    sys.exit(1)
print("  playlists with a memory: all fine")

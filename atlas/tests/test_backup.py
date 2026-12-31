"""ATLAS Backup (backup1): what Atlas hands out for the desktop app's safety copy, and what it never does.

  python3 tests/test_backup.py

A made-up library, Navidrome's database with a made-up sign-in in it, and Atlas's folder with made-up keys. First the module
itself, then the same through Atlas's own server. Standard library only.
"""
import http.client
import importlib.util
import io
import json
import os
import shutil
import sqlite3
import sys
import tempfile
import threading
import urllib.parse
import zipfile
from http.server import ThreadingHTTPServer

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "server"))
bad = []
SECRET = "do-not-hand-out"


def check(what, ok, more=""):
    print("  %s %s%s" % ("ok  " if ok else "BAD ", what, "" if ok or more == "" else "  %s" % (more,)))
    if not ok:
        bad.append(what)


def load(name):
    spec = importlib.util.spec_from_file_location(name, os.path.join(ROOT, "server", name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def put(path, words):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as f:
        f.write(words if isinstance(words, bytes) else words.encode("utf-8"))
    os.utime(path, (1700000000, 1700000000))


TMP = tempfile.mkdtemp(prefix="atlas-backup-")
MUSIC, VIDEOS, HOME, DOCTOR = (os.path.join(TMP, *p) for p in (("music", "library"), ("music", "videos"), ("beets", "atlas"), ("beets", "library-doctor")))
ND, BEETS = os.path.join(TMP, "navidrome", "navidrome.db"), os.path.join(TMP, "beets", "library.db")
put(os.path.join(MUSIC, "Tall Houses/Low Rooms/01 Lanterns.flac"), b"flac" * 5000)
put(os.path.join(MUSIC, "Tall Houses/Low Rooms/cover.jpg"), b"jpg")
put(os.path.join(MUSIC, "草東/醜奴兒/01 #1 & 50%?.flac"), b"abc")
put(os.path.join(MUSIC, ".doctor-trash/old/01.flac"), b"trash")
put(os.path.join(MUSIC, "Tall Houses/.DS_Store"), b"x")
put(os.path.join(TMP, "outside.txt"), SECRET)
os.symlink(os.path.join(TMP, "outside.txt"), os.path.join(MUSIC, "link.flac"))
for name in ("listens.json", "moments.json", "playlists/apple.json", "playlists/covers/a.jpg", "stories/one.json", "english/made/k.json"):
    put(os.path.join(HOME, name), json.dumps({"is": name}))
for name in ("pg.txt", "slskd.json", "deepcrate.json", "listenbrainz-token.txt", "settings.json", "english/want.json", "looks/a.webp"):
    put(os.path.join(HOME, name), SECRET)
put(os.path.join(DOCTOR, "ignore.json"), "{}")
put(os.path.join(DOCTOR, "library-doctor.json"), SECRET)
put(os.path.join(TMP, "beets", "config.yaml"), SECRET)
put(os.path.join(TMP, "navidrome", "artwork", "playlist", "p1.jpg"), b"jpg")
put(os.path.join(TMP, "navidrome", "artwork", "artist", "r1.png"), b"png")
put(os.path.join(TMP, "navidrome", "artwork", "hashed", "74", "98", "7498.png"), b"fetched")
os.utime(os.path.join(HOME, "moments.json"), (0, 0))     # 1970: a zip knows no year before 1980
with sqlite3.connect(BEETS) as con:
    con.execute("create table items (id integer primary key, title text)")
    con.execute("insert into items values (1, 'Lanterns')")
os.makedirs(HOME, exist_ok=True)
memory = sqlite3.connect(os.path.join(HOME, "playlist-memory.db"))
memory.execute("pragma journal_mode = wal")
memory.execute("create table version (no integer)")
memory.execute("insert into version values (7)")
memory.commit()                 # and it stays open: Atlas has it open too
nd = sqlite3.connect(ND)
nd.executescript("""pragma journal_mode = wal;
create table user (id text, user_name text, email text, password text);
create table property (id text, value text);
create table media_file (id text, path text, title text, artist text, album text, mbz_recording_id text, missing integer);
create table album (id text, name text, album_artist text, mbz_album_id text);
create table artist (id text, name text, mbz_artist_id text);
create table playlist (id text, name text, comment text, public integer, owner_id text, rules text, song_count integer, uploaded_image text, created_at integer, updated_at integer);
create table playlist_tracks (id integer, playlist_id text, media_file_id text);
create table annotation (user_id text, item_id text, item_type text, play_count integer, play_date integer, rating integer, starred integer, starred_at integer);
create table scrobbles (id integer primary key, media_file_id text, user_id text, submission_time integer);
insert into media_file values ('s1', 'library/Tall Houses/Low Rooms/01 Lanterns.flac', 'Lanterns', 'Tall Houses', 'Low Rooms', 'REC', 0), ('s2', 'library/草東/醜奴兒/01 #1 & 50%?.flac', '醜奴兒', '草東', '醜奴兒', '', 0);
insert into album values ('a1', 'Low Rooms', 'Tall Houses', 'REL');
insert into artist values ('r1', 'Tall Houses', 'ART');
insert into playlist values ('p1', 'Night: drive?', 'for later', 0, 'u1', null, 2, 'p1.jpg', 1700000000000, 1700000001000), ('p2', 'night: drive?', '', 1, 'u1', '{"all":[{"is":{"loved":true}}]}', 0, '', 1700000000000, null);
insert into playlist_tracks values (1, 'p1', 's2'), (2, 'p1', 's1');
insert into annotation values ('u1', 's1', 'media_file', 3, 1700000000000, 5, 1, 1700000002000), ('u1', 'a1', 'album', 3, 1700000000000, 0, 0, null), ('u1', 'r1', 'artist', 0, null, 0, 1, 1700000003000), ('u1', 's2', 'media_file', 0, null, 0, 0, null);
insert into scrobbles values (1, 's1', 'u1', 1700000000), (2, 'gone', 'u1', 1700000100), (3, 's1', 'u1', 1700000200);""")
nd.execute("insert into user values ('u1', 'somebody', ?, ?)", (SECRET, SECRET))
nd.execute("insert into property values ('token', ?)", (SECRET,))
nd.commit()

print("What there is")
backup = load("atlas_backup")
the = backup.Backup(HOME, DOCTOR, BEETS, ND, MUSIC, VIDEOS)
code, told = the.view()
check("every file of the library, with its size and when it changed", code == 200 and told["music"] == [
    ["Tall Houses/Low Rooms/01 Lanterns.flac", 20000, 1700000000000], ["Tall Houses/Low Rooms/cover.jpg", 3, 1700000000000], ["草東/醜奴兒/01 #1 & 50%?.flac", 3, 1700000000000]], told)
check("  without the trash, the Mac's leftovers and links", "trash" not in str(told) and "DS_Store" not in str(told) and "link" not in str(told))
check("no folder of music videos is no videos", told["videos"] == [])
check("how many playlists, hearts and plays there are", told["holds"] == {"playlists": 2, "loved": [1, 0, 1], "plays": 3}, told["holds"])
check("a file is handed out by its name on the list", the.file("music", "草東/醜奴兒/01 #1 & 50%?.flac") == (os.path.join(MUSIC, "草東/醜奴兒/01 #1 & 50%?.flac"), 1700000000000))
for name in ("../videos", "../../outside.txt", "/etc/passwd", "Tall Houses/../../../outside.txt", ".doctor-trash/old/01.flac", "link.flac", "Tall Houses", "", "nothing.flac", "a\0b"):
    if the.file("music", name) is not None:
        check("nothing else is: %r" % name, False)
check("nothing else is, by whatever name", the.file("home", "pg.txt") is None and the.file("", "x") is None)
empty = os.path.join(TMP, "empty")
os.makedirs(empty)
check("a library that is suddenly empty is an error, not a list", backup.Backup(HOME, DOCTOR, BEETS, ND, empty, VIDEOS).view()[0] == 503)
check("  and so is one that isn't there", backup.Backup(HOME, DOCTOR, BEETS, ND, os.path.join(TMP, "none"), VIDEOS).view()[0] == 503)

print("The rest, in one file")


def looked(words):
    box = zipfile.ZipFile(io.BytesIO(words))
    return box, set(box.namelist())


path = the.data()
with open(path, "rb") as f:
    box, names = looked(f.read())
os.unlink(path)
check("it has Navidrome's, beets', Atlas's and Doctor's", names == {
    "README.txt", "navidrome/playlists/Night_ drive_.m3u8", "navidrome/playlists/night_ drive_ (2).m3u8", "navidrome/playlists.json", "navidrome/marks.json", "navidrome/plays.json",
    "navidrome/artwork/playlist/p1.jpg", "navidrome/artwork/artist/r1.png", "beets/library.db", "atlas/playlist-memory.db", "atlas/listens.json", "atlas/moments.json", "atlas/playlists/apple.json",
    "atlas/playlists/covers/a.jpg", "atlas/stories/one.json", "atlas/english/made/k.json", "doctor/ignore.json"}, sorted(names))
check("  without the pictures Navidrome fetched for itself, thousands of megabytes of them", not [n for n in names if "hashed" in n])
check("  and with a file from before 1980", json.loads(box.read("atlas/moments.json")) == {"is": "moments.json"})
check("no secret is in it, in no file", box.testzip() is None and not [n for n in names if SECRET.encode() in box.read(n)])
lists = json.loads(box.read("navidrome/playlists.json"))
check("the playlists with their songs in order, and the rules of a smart one", [s["title"] for s in lists[0]["songs"]] == ["醜奴兒", "Lanterns"] and lists[0]["owner"] == "somebody" and lists[1]["rules"]["all"], lists)
check("  for any player too, with places inside the music", box.read("navidrome/playlists/Night_ drive_.m3u8").decode().splitlines() == [
    "#EXTM3U", "#PLAYLIST:Night: drive?", "#EXTINF:-1,草東 - 醜奴兒", "草東/醜奴兒/01 #1 & 50%?.flac", "#EXTINF:-1,Tall Houses - Lanterns", "Tall Houses/Low Rooms/01 Lanterns.flac"])
marks = {(m["kind"], m["id"]): m for m in json.loads(box.read("navidrome/marks.json"))}
check("hearts, ratings and counts, and nothing without any", set(marks) == {("song", "s1"), ("album", "a1"), ("artist", "r1")} and marks["song", "s1"]["loved"] and marks["song", "s1"]["rating"] == 5
      and marks["song", "s1"]["plays"] == 3 and marks["song", "s1"]["loved_at"] == 1700000002000 and marks["artist", "r1"]["mbid"] == "ART", marks)
plays = json.loads(box.read("navidrome/plays.json"))
check("every play, also of a song that is gone", [(t, plays["songs"][n]["id"]) for t, n, u in plays["plays"]] == [(1700000000, "s1"), (1700000100, "gone"), (1700000200, "s1")], plays)
with open(os.path.join(TMP, "copy.db"), "wb") as f:
    f.write(box.read("beets/library.db"))
check("beets' database opens", sqlite3.connect(os.path.join(TMP, "copy.db")).execute("select title from items").fetchall() == [("Lanterns",)])
with open(os.path.join(TMP, "copy2.db"), "wb") as f:
    f.write(box.read("atlas/playlist-memory.db"))
check("  and one that is being written in", sqlite3.connect(os.path.join(TMP, "copy2.db")).execute("select no from version").fetchall() == [(7,)])
check("nothing is left behind", os.listdir(os.path.join(HOME, "backup")) == [], os.listdir(os.path.join(HOME, "backup")))

print("Through Atlas's server")
os.environ.update(ATLAS_HOME=HOME, ATLAS_BEETS_DB=BEETS, ATLAS_ND_DB=ND, ATLAS_MUSIC_ROOT=MUSIC, ATLAS_VIDEO_DIR=VIDEOS, ATLAS_DOCTOR_DIR=DOCTOR)
try:
    atlas = load("atlas")
except ImportError as e:
    print("  --   not run: %s" % e)
    shutil.rmtree(TMP, True)
    sys.exit(1 if bad else 0)
said = []
atlas.log = lambda *what: said.append(what)
httpd = ThreadingHTTPServer(("127.0.0.1", 0), atlas.Handler)
httpd.daemon_threads = True
threading.Thread(target=httpd.serve_forever, daemon=True).start()


def ask(path, headers=None):
    con = http.client.HTTPConnection("127.0.0.1", httpd.server_address[1], timeout=40)
    con.request("GET", "/atlas/api/backup" + path, None, headers or {})
    answer = con.getresponse()
    held = answer.read()
    con.close()
    return answer.status, dict(answer.getheaders()), held


code, head, held = ask("")
check("the list", code == 200 and len(json.loads(held)["music"]) == 3)
where = "/file?part=music&name=" + urllib.parse.quote("草東/醜奴兒/01 #1 & 50%?.flac", safe="")
code, head, held = ask(where)
check("a file, with when it changed", code == 200 and held == b"abc" and head["ETag"] == '"1700000000000-3"', head)
code, head, held = ask(where, {"Range": "bytes=1-"})
check("  and the rest of one", code == 206 and held == b"bc")
check("one that isn't there", ask("/file?part=music&name=no")[0] == 404 and ask("/file")[0] == 404 and ask("/other")[0] == 404)
code, head, held = ask("/data")
check("the rest, whole, and its file is gone again", code == 200 and looked(held)[1] == names and int(head["Content-Length"]) == len(held) and os.listdir(os.path.join(HOME, "backup")) == [])
check("a page from elsewhere gets nothing", [ask(p, {"Sec-Fetch-Site": "cross-site"})[0] for p in ("", where, "/data")] == [403] * 3)
nd.execute("drop table media_file")
nd.commit()
check("when Navidrome's database can't be right it says so, and hands out no half", ask("/data")[0] == 503 and os.listdir(os.path.join(HOME, "backup")) == [])
check("no name of a file is in the log", "Lanterns" not in str(said) and SECRET not in str(said), said)
httpd.shutdown()
shutil.rmtree(TMP, True)
print("backup: %s" % ("all good" if not bad else "%d BAD" % len(bad)))
sys.exit(1 if bad else 0)

"""The Opus copies (copies1): which songs there are, making a copy once, and handing both out to a phone over days.

  python3 tests/test_copies.py

Made-up songs, a made-up Navidrome database, and a stand-in for ffmpeg that writes how long its copy is and nothing to hear. First the
module itself, then the same through Atlas's own server. Where there is a real ffmpeg (ATLAS_FFMPEG, or one on the PATH) it makes a few
real copies at the end. Standard library only.
"""
import gzip
import hashlib
import http.client
import importlib.util
import json
import os
import shutil
import sqlite3
import struct
import subprocess
import sys
import tempfile
import threading
import time
from datetime import datetime, timezone
from http.server import ThreadingHTTPServer

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "server"))
import atlas_backup  # noqa: E402
import atlas_copies  # noqa: E402
from atlas_memory import Unsure  # noqa: E402

bad = []
REAL = os.environ.get("ATLAS_FFMPEG") or shutil.which("ffmpeg")


def check(what, ok, more=""):
    print("  %s %s%s" % ("ok  " if ok else "BAD ", what, "" if ok or more == "" else "  %s" % (more,)))
    if not ok:
        bad.append(what)


TMP = tempfile.mkdtemp(prefix="atlas-copies-")
MUSIC, HOME, ND, SCRIPT = os.path.join(TMP, "music"), os.path.join(TMP, "atlas"), os.path.join(TMP, "navidrome.db"), os.path.join(TMP, "ffmpeg.py")
FFMPEG = sys.executable         # which runs SCRIPT: on the NAS nothing in /tmp can be run by itself
ASKED = os.path.join(TMP, "asked")
STAND_IN = r'''# As long as the song says it is. What is in the song says what goes wrong with it.
import json, os, struct, sys
song, out = sys.argv[sys.argv.index("-i") + 1], sys.argv[-1]
words = open(song, "rb").read()
with open(%r, "a") as f:
    f.write(json.dumps([os.path.basename(song), sys.argv[1:], os.nice(0)]) + "\n")
if b"broken" in words:
    sys.exit("Invalid data found when processing input")
long = (int.from_bytes(words[21:26], "big") & (1 << 36) - 1) / 44100 if words[:4] == b"fLaC" else float(words.split(b"|")[1])
if b"breaks off" in words:
    long /= 2
if b"scratched" in words:
    sys.stderr.write("invalid residual\n")
if b"changes" in words:
    os.utime(song, (1, 1))
page = lambda at: b"OggS" + bytes(2) + struct.pack("<q", at) + bytes(14)
with open(out, "wb") as f:
    f.write(page(0) + b"OpusHead" + bytes([1, 2]) + struct.pack("<H", 312) + bytes(40) + words[-40:] * 50 + page(int(long * 48000) + 312) + bytes(200))
'''
with open(SCRIPT, "w") as f:
    f.write(STAND_IN % ASKED)


class Runs:
    DEVNULL, TimeoutExpired = subprocess.DEVNULL, subprocess.TimeoutExpired

    @staticmethod
    def run(words, **more):
        at = words.index(FFMPEG) + 1 if FFMPEG in words else len(words)
        return subprocess.run(words[:at] + [SCRIPT] * (at < len(words)) + words[at:], **more)


class Clock:
    """Days go by without waiting for them."""
    gone = 0

    def time(self):
        return time.time() + self.gone


clock = atlas_copies.time = Clock()
atlas_copies.subprocess = Runs
room, atlas_copies.ROOM = atlas_copies.ROOM, 0      # wherever this runs there is less
nd = sqlite3.connect(ND)
nd.executescript("""pragma journal_mode = wal;
create table media_file (id text, path text, size integer, duration real, channels integer, missing integer, title text, artist text, album text, mbz_recording_id text);""")
nd.commit()


def put(rel, words, at=1700000000):
    path = os.path.join(MUSIC, *rel.split("/"))
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as f:
        f.write(words)
    os.utime(path, (at, at))
    return len(words)


def flac(sound, seconds, tags=b"", md5=True):
    samples = int(seconds * 44100)
    told = ((44100 << 44) | (1 << 41) | (15 << 36) | samples).to_bytes(8, "big") + (hashlib.md5(sound).digest() if md5 else bytes(16))
    return b"fLaC" + bytes([0, 0, 0, 34]) + bytes(10) + told + bytes([132]) + len(tags).to_bytes(3, "big") + tags + b"\xff\xf8" + sound * 200


def song(id_, rel, words, seconds, channels=2, at=1700000000):
    """In the library and in Navidrome, or there again as another file."""
    size = put(rel, words, at)
    nd.execute("delete from media_file where id = ?", (id_,))
    nd.execute("insert into media_file (id, path, size, duration, channels, missing) values (?, ?, ?, ?, ?, 0)", (id_, rel, size, seconds, channels))
    nd.commit()


def asked():
    """What the stand-in was asked since the last time, and forgets it."""
    try:
        with open(ASKED) as f:
            out = [json.loads(line) for line in f]
        os.unlink(ASKED)
        return out
    except FileNotFoundError:
        return []


def view(the, **more):
    code, got = the.view(**more)
    return json.loads(got[1]) if isinstance(got, tuple) else got


def rows(the):
    return {r[0]: r[1:] for r in view(the)["list"]}


said, switch, opened = [], {"on": True}, []
plain = atlas_copies.sound_of
atlas_copies.sound_of = lambda path, *more: opened.append(os.path.basename(path)) or plain(path, *more)


def fresh():
    return atlas_copies.Copies(HOME, ND, MUSIC, FFMPEG, lambda: switch["on"], lambda *what: said.append(" ".join(map(str, what))))


def go(the, ring=False):
    """One turn of its loop: which songs ffmpeg was asked about."""
    the.bell.clear()
    the.look()
    if ring:
        the.kick()
    the.work()
    return [a[0] for a in asked()]


try:
    print("What there is")
    song("one", "Tall Houses/Low Rooms/01 Lanterns.flac", flac(b"lanterns", 200, b"tags"), 200.2)
    song("two", "Tall Houses/Low Rooms/02 Stairs.flac", flac(b"stairs", 100, b"tags", md5=False), 100)
    song("mono", "草東/醜奴兒/01 #1 & 50%?.flac", flac(b"mono", 50), 50, 1)
    song("mp3", "Tall Houses/Low Rooms/03 Attic.mp3", b"attic|60|", 60)
    song("same", "Tall Houses/Singles/Lanterns.flac", flac(b"lanterns", 200, b"another album"), 200)
    the = fresh()
    check("before the first look it says so, and not that there are no songs", the.view()[0] == 503 and the.file("one", True)[0] == 503)
    the.look()
    told = view(the)
    check("every song, as it is and as an estimate", told["songs"] == 5 and told["ready"] == 0 and told["making"] and not told["exact"] and not told["why"]
          and told["opus"] == round(200.2 * 40200) + 100 * 40200 + round(50 * 257300 / 8) + 60 * 40200 + 200 * 40200, told)
    check("  without a mark for what isn't made", all(r[4] is None and r[2] for r in told["list"]) and told["whole"] == sum(r[1] for r in told["list"]), told["list"])
    check("  and a copy that isn't made can't be had now, but later", the.file("one", True)[0] == 409)
    the = fresh()
    opened.clear()

    print("Making them")
    made = go(the)
    check("each sound once, also when two songs have it", sorted(made) == ["01 #1 & 50%?.flac", "01 Lanterns.flac", "02 Stairs.flac", "03 Attic.mp3"], made)
    told, first = view(the), rows(the)
    check("all are there, and the bytes are exact", told["ready"] == 5 and told["exact"] and not told["making"] and told["lost"] == [] and told["opus"] == sum(r[2] for r in first.values()), told)
    code, (path, mark) = the.file("one", True)
    check("the copy is handed out under its mark, with the bytes that were said", code == 200 and mark == first["one"][3] and os.path.getsize(path) == first["one"][2])
    check("a song and its copy have one word for the sound, and two for the bytes", first["one"][1].split(".")[0] == first["one"][3].split(".")[0] and first["one"][1] != first["one"][3])
    check("two songs with one sound have one copy", first["one"][3] == first["same"][3] and told["made"] == told["opus"] - first["one"][2])
    check("nothing is opened twice, also after a start", opened == [] and go(fresh()) == [] and opened == [], opened)
    the.work()
    os.utime(os.path.join(HOME, "copies", "known.json"), (5, 5))
    the.look()
    check("  and nothing is written when nothing is new", os.stat(os.path.join(HOME, "copies", "known.json")).st_mtime == 5)
    turn = view(the)["turn"]
    check("the same answer is short", the.view(turn) == (200, {"turn": turn, "same": True}) and view(the, turn="old")["turn"] == turn and view(fresh_look := fresh(), turn=turn) == {"error": fresh_look.unsure})
    check("  and one without the list has all the rest", the.view(whole=False)[1] == {k: v for k, v in told.items() if k not in ("list", "lost")})

    song("more", "Tall Houses/Low Rooms/04 Cellar.flac", flac(b"cellar", 30), 30)
    the.look()
    the.work()
    (name, words, nice), = asked()
    after = lambda w: words[words.index(w) + 1]
    check("made as Navidrome makes one, at the lowest priority", name == "04 Cellar.flac" and nice == 19 and after("-b:a") == "320k" and after("-c:a") == "libopus" and after("-map") == "0:a:0" and after("-f") == "opus", (words, nice))
    check("  without tags, and the same bytes each time", after("-map_metadata") == "-1" and after("-fflags") == after("-flags:a") == "+bitexact" and words.count("-threads") == 2)
    shutil.rmtree(os.path.join(HOME, "copies"))
    the.look()
    check("the folder can be deleted", rows(the)["one"][3] is None and the.file("one", True)[0] == 409)
    the.work()
    words = {a[0]: a[1] for a in asked()}
    check("  all are made again, and a phone notices nothing", len(words) == 5 and {k: v for k, v in rows(the).items() if k != "more"} == first)
    check("one channel gets 256, where Opus stops", "256k" in words["01 #1 & 50%?.flac"] and "320k" in words["01 Lanterns.flac"])

    print("New tags, another name, another sound")
    before, opened[:] = rows(the), []
    song("one", "Tall Houses/Low Rooms/01 Lanterns.flac", flac(b"lanterns", 200, b"many more tags, and a picture"), 200, at=1700000100)
    song("two", "Tall Houses/Low Rooms/02 Stairs.flac", flac(b"stairs", 100, b"many more tags, and a picture", md5=False), 100, at=1700000100)
    check("new tags make no new copy, with an MD5 in the file or without", go(the) == [] and sorted(opened) == ["01 Lanterns.flac", "02 Stairs.flac"], opened)
    now = rows(the)
    check("  the copy keeps its mark", now["one"][2:] == before["one"][2:] and now["two"][2:] == before["two"][2:])
    check("  the song as it is keeps its sound, and says its bytes are others", all(now[i][1].split(".")[0] == before[i][1].split(".")[0] and now[i][1] != before[i][1] for i in ("one", "two")), (now, before))
    os.rename(os.path.join(MUSIC, "Tall Houses/Low Rooms"), os.path.join(MUSIC, "Tall Houses/Low Rooms (live)"))
    code, got = the.file("one", False)
    check("while an album gets another name a song of it is not now, and not gone", code == 409 and the.bell.is_set() and the.file("one", True)[0] == 200, (code, got))
    nd.execute("update media_file set missing = 1 where path like '%Low Rooms%'")
    nd.commit()
    the.count = 1                   # half of this small library is away now, which is too much for enough()
    check("  also when Navidrome doesn't show it for that moment", go(the) == [] and the.file("one", False)[0] == 409 and the.file("one", True)[0] == 200 and rows(the).keys() == now.keys())
    nd.execute("update media_file set missing = 0, path = replace(path, 'Low Rooms', 'Low Rooms (live)')")
    nd.commit()
    check("  nothing is made again for it", go(the) == [] and rows(the) == now and the.file("one", False)[0] == 200 and the.away == {})
    song("mp3", "Tall Houses/Low Rooms (live)/03 Attic.mp3", b"attic|60|tags", 60)
    song("more", "Tall Houses/Low Rooms (live)/04 Cellar.flac", flac(b"cellar, another take", 31), 31)
    check("another sound gets another copy, and an MP3 with new tags counts as one", sorted(go(the)) == ["03 Attic.mp3", "04 Cellar.flac"] and rows(the)["more"][3] != now["more"][3] and rows(the)["mp3"][3] != now["mp3"][3])

    print("What goes wrong")
    song("broken", "X/broken.flac", flac(b"broken", 10), 10)
    song("half", "X/half.flac", flac(b"breaks off", 100), 100)
    song("turns", "X/turns.flac", flac(b"changes", 10), 10)
    song("unread", "X/unread.flac", flac(b"unread", 10), 4)
    nd.execute("update media_file set size = 7 where id = 'unread'")
    nd.commit()
    tried = go(the)
    told = view(the)
    check("one that can't be read says why, and hides no other", "Invalid data" in dict(told["lost"])["broken"] and told["ready"] == 6 and dict((r[0], r[3:]) for r in told["list"])["broken"] == [0, None], told["lost"])
    check("  neither is one that breaks off a copy", "0:50" in dict(told["lost"])["half"] and the.file("half", True)[0] == 410 and "1:40" in the.file("half", True)[1]["error"], told["lost"])
    check("  as they are they can be had", the.file("broken", False)[0] == 200)
    check("a file that changes meanwhile gets no copy of what it was", "turns.flac" in tried and "turns" not in dict(told["lost"]) and rows(the)["turns"][3] is None and the.bell.is_set())
    check("nor does one Navidrome hasn't read yet: its length is another one's", "unread.flac" not in tried and told["making"])
    song("turns", "X/turns.flac", flac(b"turned", 10), 10)
    again = go(the)
    check("none of them is tried again until it is another file", again == ["turns.flac"] and go(fresh()) == [], again)
    song("half", "X/half.flac", flac(b"whole", 100), 100)
    check("  then it is", go(the) == ["half.flac"] and rows(the)["half"][3])
    told = flac(b"lamp scratched", 20)
    song("lamp", "X/lamp.flac", told, 20)
    check("one ffmpeg found something wrong with gets its copy", go(the) == ["lamp.flac"] and rows(the)["lamp"][3])
    was = rows(the)["lamp"][3]
    song("lamp", "X/lamp.flac", told.replace(b"scratched", b"is  whole"), 20, at=1700000100)
    check("  and the whole one in its place another, though both files have the same MD5", go(the) == ["lamp.flac"] and rows(the)["lamp"][3] not in (None, was))
    with open(os.path.join(HOME, "copies", "0123456789abcdef.part"), "wb") as f:
        f.write(b"half")
    the.look()
    check("what was half made when Atlas was stopped is taken away", not [n for n in os.listdir(os.path.join(HOME, "copies")) if n.endswith(".part")])

    print("What is held back")
    song("new", "X/new.flac", flac(b"new", 10), 10)
    switch["on"] = False
    check("switched off nothing is made, and what there is can be had", go(the) == [] and "switched off" in view(the)["why"] and not view(the)["making"] and the.file("one", True)[0] == 200)
    switch["on"] = True
    atlas_copies.ROOM = 10 ** 18
    check("with too little room on the NAS neither, and it says so", room == 200 * 10 ** 9 and go(the) == [] and "GB free" in view(the)["why"] and [s for s in said if "GB free" in s], view(the)["why"])
    atlas_copies.ROOM = 0
    the.ffmpeg = os.path.join(TMP, "none")
    check("nor without ffmpeg", go(the) == [] and "ffmpeg" in view(the)["why"])
    the.ffmpeg = FFMPEG
    check("a hand puts its work down when somebody rings", go(the, ring=True) == [])
    check("  and goes on after the next look", go(the) == ["new.flac"])
    at = lambda *when: atlas_copies.hands(datetime(*when, tzinfo=timezone.utc).astimezone(atlas_copies.HERE))
    check("two at once at night where Joey is, one by day", [at(2027, 1, 2, h, 30) for h in (5, 6, 12, 13, 23)] == [1, 2, 2, 1, 1])
    check("  by the clock there, in summer too", not hasattr(atlas_copies.HERE, "key") or [at(2027, 7, 2, h, 30) for h in (4, 5, 11, 12)] == [1, 2, 2, 1])

    print("Songs that go")
    there = lambda: {n[:16] for n in os.listdir(os.path.join(HOME, "copies")) if n.endswith(".opus")}
    the.look()
    full, had = rows(the), there()
    old = had - {r[3].split(".")[0] for r in full.values() if r[3]}
    check("the copy of a sound no song has any more stays for now", len(old) == 3, old)
    nd.execute("update media_file set missing = 1 where id not in ('one', 'mp3')")
    nd.commit()
    why = ""
    try:
        the.look()
    except Unsure as e:
        why = str(e)
    check("a library that lost most of its songs at once is not believed", "shows 2 songs where there were" in why and rows(the) == full and there() == had, why)
    clock.gone = 20 * 86400
    nd.execute("drop table media_file")
    nd.commit()
    for db in (ND, os.path.join(TMP, "nothing.db")):
        the.db = db
        try:
            the.look()
            why = ""
        except Unsure as e:
            why = str(e)
        check("nor is one that can't be read, however long", "can't read" in why and rows(the) == full and there() == had, why)
    the.db, clock.gone = ND, 0
    nd.executescript("create table media_file (id text, path text, size integer, duration real, channels integer, missing integer);")
    for id_, (rel, seconds, mono, _) in the.songs.items():
        nd.execute("insert into media_file values (?, ?, ?, ?, ?, 0)", (id_, rel, os.path.getsize(os.path.join(MUSIC, rel)), seconds, 1 if mono else 2))
    nd.commit()
    the.look()
    check("when they are back nothing was lost", rows(the).keys() == full.keys() and go(the) in ([], ["unread.flac"]) and the.fewer == 0 and there() >= had)
    nd.execute("delete from media_file where id = 'new'")
    nd.commit()
    the.look()
    check("a song that went is on the list for a day", "new" in rows(the) and the.file("new", True)[0] == 200)
    clock.gone = 2 * 86400
    the.look()
    check("  then it is gone, and its copy stays for some days more", the.file("new", True) == the.file("new", False) == (404, {"error": "That song isn't in the library."}) and there() >= had)
    clock.gone = 9 * 86400
    the.look()
    check("  and then goes too, with the others nobody needs", there() == {r[3].split(".")[0] for r in rows(the).values() if r[3]} and "one" in rows(the), len(there()))
    nd.execute("update media_file set missing = 1 where id not in ('one', 'mp3')")
    nd.commit()
    try:
        the.look()
    except Unsure:
        pass
    clock.gone = 13 * 86400
    the = fresh()
    the.look()
    check("a library that stays small for days is believed", rows(the).keys() == {"one", "mp3"})
    nd.execute("update media_file set missing = 0")
    nd.commit()
    clock.gone = 0
    the.look()
    the.work()
    asked()

    print("Through Atlas's server")
    os.environ.update(ATLAS_HOME=HOME, ATLAS_ND_DB=ND, ATLAS_MUSIC_ROOT=MUSIC, ATLAS_FFMPEG=FFMPEG, ATLAS_BEETS_DB=os.path.join(TMP, "none.db"), ATLAS_DOCTOR_DIR=os.path.join(TMP, "doctor"))
    with open(os.path.join(HOME, "settings.json"), "w") as f:
        json.dump({"listenbrainz": "somebody"}, f)
    spec = importlib.util.spec_from_file_location("atlas", os.path.join(ROOT, "server", "atlas.py"))
    atlas = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(atlas)
    atlas.log = lambda *what: said.append(what)
    httpd = ThreadingHTTPServer(("127.0.0.1", 0), atlas.Handler)
    httpd.daemon_threads = True
    threading.Thread(target=httpd.serve_forever, daemon=True).start()

    def ask(path, headers=None, body=None, method=None):
        con = http.client.HTTPConnection("127.0.0.1", httpd.server_address[1], timeout=40)
        con.request(method or ("POST" if body is not None else "GET"), "/atlas/api/copies" + path, None if body is None else json.dumps(body), headers or {})
        answer = con.getresponse()
        held = answer.read()
        con.close()
        return answer.status, dict(answer.getheaders()), held

    check("right after a start: not now, and neither gone nor empty", [ask(p)[0] for p in ("", "/one", "/one.opus")] == [503] * 3)
    atlas.COPIES.look()
    code, head, held = ask("")
    told = json.loads(held)
    check("the list", code == 200 and told["songs"] == len(told["list"]) == len(rows(atlas.COPIES)) and told["turn"] and isinstance(told["lost"], list))
    code, head, held = ask("", {"Accept-Encoding": "gzip"})
    check("  packed", head["Content-Encoding"] == "gzip" and json.loads(gzip.decompress(held)) == told)
    check("  nothing when the asker has it", ask("", {"Accept-Encoding": "gzip", "If-None-Match": head["ETag"]})[0] == 304 and json.loads(ask("?turn=" + told["turn"])[2]) == {"turn": told["turn"], "same": True})
    check("  and short without the songs", "list" not in json.loads(ask("?list=no")[2]) and json.loads(ask("?list=no")[2])["made"] == told["made"])
    marks = {r[0]: r for r in told["list"]}
    for where, mark, size, kind in (("/one.opus", marks["one"][4], marks["one"][3], "audio/ogg"), ("/one", marks["one"][2], marks["one"][1], "audio/flac"), ("/mp3", marks["mp3"][2], marks["mp3"][1], "audio/mpeg")):
        code, head, whole = ask(where)
        check("%s: whole, with its length and its mark" % where, code == 200 and len(whole) == size == int(head["Content-Length"]) and head["ETag"] == '"%s"' % mark and head["Accept-Ranges"] == "bytes" and head["Content-Type"] == kind, head)
        code, head, part = ask(where, {"Range": "bytes=7-"})
        check("  a part of it", code == 206 and part == whole[7:] and head["Content-Range"] == "bytes 7-%d/%d" % (size - 1, size) and head["ETag"] == '"%s"' % mark, head)
        code, head, part = ask(where, {"Range": "bytes=7-", "If-Range": '"%s"' % mark})
        check("  the rest, when it is the same one still", code == 206 and part == whole[7:])
        check("  all of it, when it is another one now", all((code, held, int(head["Content-Length"])) == (200, whole, size) and "Content-Range" not in head for code, head, held in
              (ask(where, {"Range": "bytes=7-", "If-Range": r}) for r in ('"another.00000000"', 'W/"%s"' % mark, "Fri, 01 Jan 2027 10:00:00 GMT"))))
        code, head, part = ask(where, method="HEAD")
        check("  its length alone", code == 200 and part == b"" and int(head["Content-Length"]) == size)
    check("gone, can't be made, not now: never with a 200", [ask(p)[0] for p in ("/nobody", "/nobody.opus", "/broken.opus", "/")] == [404, 404, 410, 404])
    check("  in words", json.loads(ask("/broken.opus")[2])["error"] and ask("/broken")[0] == 200)
    os.utime(os.path.join(MUSIC, "X/lamp.flac"), (3, 3))
    check("  a file that was changed just now comes later", ask("/lamp")[0] == 409 and ask("/lamp", {"Range": "bytes=7-"})[0] == 409 and ask("/lamp.opus")[0] == 200 and atlas.COPIES.bell.is_set())
    check("no id becomes a path", [ask(p)[0] for p in ("/../settings.json", "/..%2f..%2fsettings.json", "/known.json", "/%2e%2e/known", "/X/lamp.flac", "/" + marks["one"][4].split(".")[0] + ".opus")] == [404] * 6)
    check("a page from elsewhere gets nothing", [ask(p, {"Sec-Fetch-Site": "cross-site"})[0] for p in ("", "/one", "/one.opus")] == [403] * 3 and ask("", {"Sec-Fetch-Site": "cross-site"}, {"on": False})[0] == 403)
    check("the switch", ask("", body={"on": "no"})[0] == 400 and json.loads(ask("", body={"on": False})[2]) == {"on": False} and atlas.settings() == {"listenbrainz": "somebody", "copies_off": True} and not atlas.COPIES.on())
    check("  and back on", json.loads(ask("", body={"on": True})[2]) == {"on": True} and atlas.settings() == {"listenbrainz": "somebody"} and atlas.COPIES.on())
    httpd.shutdown()

    print("And the backup")
    check("the copies are not in it", "copies" not in json.dumps([atlas_backup.ATLAS, atlas_backup.ATLAS_FOLDERS, atlas_backup.ATLAS_BASES]))

    if REAL and os.access(REAL, os.X_OK):
        print("With a real ffmpeg")
        shutil.rmtree(MUSIC)
        nd.execute("delete from media_file")
        nd.commit()
        HOME = os.path.join(TMP, "real")

        def real(id_, rel, seconds, *more, channels=2):
            path = os.path.join(MUSIC, rel)
            os.makedirs(os.path.dirname(path), exist_ok=True)
            subprocess.run([REAL, "-nostdin", "-y", "-loglevel", "error", "-f", "lavfi", "-i", "anoisesrc=d=%s:c=pink:r=96000:a=0.3:seed=%d" % (seconds, ord(id_)), "-ac", str(channels), "-metadata", "title=Secret", *more, path], check=True)
            nd.execute("insert into media_file values (?, ?, ?, ?, ?, 0)", (id_, rel, os.path.getsize(path), seconds, channels))
            nd.commit()
            return path
        whole = real("a", "a.flac", 20, "-sample_fmt", "s32")
        real("b", "b.flac", 20, channels=1)
        real("c", "c.mp3", 20)
        scratched = real("d", "d.flac", 20)
        with open(scratched, "r+b") as f:
            f.seek(os.path.getsize(scratched) // 2)
            f.write(b"\0" * 3000)
        cut = real("e", "e.flac", 20, "-metadata", "title=Cut")
        with open(cut, "r+b") as f:
            f.truncate(os.path.getsize(cut) // 2)
        nd.execute("update media_file set size = ? where id = 'e'", (os.path.getsize(cut),))
        nd.commit()
        the = atlas_copies.Copies(HOME, ND, MUSIC, REAL, log=lambda *what: said.append(what))
        the.look()
        sounds = {r[0]: r[2].split(".")[0] for r in view(the)["list"]}
        the.work()
        told = view(the)
        one = {r[0]: r for r in told["list"]}
        check("copies of FLAC and MP3, and one of a file that breaks off is refused", told["ready"] == 4 and [i for i, _ in told["lost"]] == ["e"], told)
        with open(the.file("a", True)[1][0], "rb") as f:
            words = f.read()
        check("  without tags", b"Secret" not in words and b"OpusHead" in words and words[words.index(b"OpusHead") + 9] == 2)
        with open(the.file("b", True)[1][0], "rb") as f:
            words = f.read()
        check("  with one channel where there was one", words[words.index(b"OpusHead") + 9] == 1 and one["b"][3] < one["a"][3])
        check("  one with a scratch goes by its time, not by its MD5", one["d"][2].split(".")[0] != sounds["d"] and one["a"][2].split(".")[0] == sounds["a"])
        shutil.rmtree(os.path.join(HOME, "copies"))
        the.look()
        the.work()
        check("  and made again it has the same bytes", hashlib.sha1(open(the.file("b", True)[1][0], "rb").read()).digest() == hashlib.sha1(words).digest())
finally:
    nd.close()
    shutil.rmtree(TMP, True)
print("copies: %s" % ("all good" if not bad else "%d BAD" % len(bad)))
sys.exit(1 if bad else 0)

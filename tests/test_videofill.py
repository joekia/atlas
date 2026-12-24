"""The helper beside Vidarr (vidarr/fill.py): which song is next, and how a finished video gets into the videos folder.

  python3 tests/test_videofill.py

Standard library only. Vidarr itself is not asked: the parts here are the ones that touch Joey's folder.
"""
import importlib.util
import os
import shutil
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("fill", os.path.join(ROOT, "vidarr", "fill.py"))
f = importlib.util.module_from_spec(spec)
spec.loader.exec_module(f)
TMP = tempfile.mkdtemp(prefix="videofill-test-")
f.MEDIA, f.VIDEOS = os.path.join(TMP, "media"), os.path.join(TMP, "videos")
bad = []


def check(what, ok, got=""):
    print("  %s %s%s" % ("ok  " if ok else "BAD ", what, "" if ok else "  %s" % (got,)))
    if not ok:
        bad.append(what)


def made(name, data=b"x" * 5000):
    path = os.path.join(f.MEDIA, "Gorillaz", name)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as h:
        h.write(data)
    return path


print("Into the videos folder")
os.makedirs(f.VIDEOS)
path = made("Gorillaz - Dare.mp4")
made("Gorillaz - Dare.nfo")
made("Gorillaz - Stylo.mp4")
to = f.place(path, "Gorillaz", "DARE")
check("in the artist's folder, under artist and title", to == os.path.join(f.VIDEOS, "Gorillaz", "Gorillaz - DARE.mp4") and os.path.getsize(to) == 5000, to)
check("Vidarr's copy and its note are gone, another song's file isn't", os.listdir(os.path.join(f.MEDIA, "Gorillaz")) == ["Gorillaz - Stylo.mp4"], os.listdir(os.path.join(f.MEDIA, "Gorillaz")))
check("nothing half done is left", os.listdir(os.path.join(f.VIDEOS, "Gorillaz")) == ["Gorillaz - DARE.mp4"])
again = made("Gorillaz - Dare.mp4", b"other")
try:
    f.place(again, "Gorillaz", "DARE")
    check("a file that is there is never written over", False)
except OSError:
    check("a file that is there is never written over", os.path.getsize(to) == 5000 and os.path.exists(again))
real, f.os.chmod = os.chmod, lambda *a: (_ for _ in ()).throw(PermissionError("chmod"))
try:
    f.place(made("Gorillaz - Stylo.mp4"), "AC/DC", 'Who Made Who? "x"')
    check("no chmod (the music folder refuses it), and names a file can have", os.listdir(os.path.join(f.VIDEOS, "AC_DC")) == ["AC_DC - Who Made Who_ _x_.mp4"], os.listdir(f.VIDEOS))
finally:
    f.os.chmod = real
check("a name can't lead out of the folder", f.safe("../../etc") == ".._.._etc" and f.safe("..") == "_" and f.safe("") == "_")

print("Which video is a song's")
KINO, CREEP = {"artist": "Молчат Дома", "title": "Судно"}, {"artist": "Radiohead", "title": "Creep"}


def tube(i, title, channel, views=10, seconds=200, verified=True):
    return {"id": i, "title": title, "channel": channel, "view_count": views, "duration": seconds, "channel_is_verified": verified or None}


def pick(song, *rows):
    return (f.fitting(song, rows) or (None,))[0]


check("the artist's own upload, called just that", pick(CREEP, tube("x", "Creep - Radiohead", "websofrytos", 9e7, verified=False), tube("a", "Radiohead - Creep", "Radiohead")) == "a")
check("a fan's upload isn't official because it says so", pick(CREEP, tube("a", "Radiohead Creep Official Video", "Moises", 43122, verified=False)) is None)
check("but a small artist's own is", pick(CREEP, tube("a", "Radiohead - Creep (Official Video)", "Radiohead", 5, verified=False)) == "a")
check("one called official by a label, if there is no better", pick(CREEP, tube("a", "Radiohead - Creep (Official Video)", "XL", 5)) == "a"
      and pick(CREEP, tube("a", "Radiohead - Creep (Official Video)", "XL", 5e6), tube("b", "Radiohead - Creep", "Radiohead", 1)) == "b")
check("a sign in brackets doesn't matter", pick({"artist": "alt-J", "title": "Breezeblocks"}, tube("a", "alt-J (∆) Breezeblocks", "alt-J")) == "a")
check("Cyrillic, also where the band spells it in Latin", pick(KINO, tube("a", "Molchat Doma - Sudno (dir. by @blood.doves)", "Molchat Doma")) == "a"
      and pick(KINO, tube("b", "Молчат Дома - Судно (Official Video)", "Молчат Дома")) == "b")
check("not live, lyrics, a visualiser, an audio upload", not any(pick(CREEP, tube("a", "Radiohead - Creep " + x, "Radiohead")) for x in (
    "(Live at Reading)", "(Official Lyric Video)", "(Official Visualiser)", "(Official Audio)", "Official Video (Remix)")))
check("not another song or artist, an album track with the album's name, or an hour of it", pick(
    CREEP, tube("a", "Radiohead - Creeping (demo tape)", "Radiohead"), tube("b", "TLC - Creep (Official Video)", "TLC"),
    tube("c", "Radiohead - Creep - Pablo Honey", "Radiohead"), tube("d", "Radiohead - Creep", "Radiohead", seconds=3600)) is None)
check("not the album's sound under the bare title", pick({"artist": "Pixies", "title": "Where Is My Mind?"}, tube("a", "Where Is My Mind?", "PixiesOfficial", 2e8)) is None)
check("a song called like the artist needs its title besides", pick({"artist": "Кино", "title": "Кино"}, tube("a", "Кино - Группа крови (Official Video)", "Кино")) is None)

print("Whose turn it is")
song, now, day = {"mb": "m", "artist": "A", "title": "Song"}, 1e9, 86400
check("a new song", f.due(song, {}, now))
check("one without a video waits three months", not f.due(song, {"m|song": {"what": "none", "at": now - 60 * day}}, now) and f.due(song, {"m|song": {"what": "none", "at": now - 91 * day}}, now))
check("one that failed waits a day", not f.due(song, {"m|song": {"what": "fail", "at": now - 100, "fails": 1}}, now) and f.due(song, {"m|song": {"what": "fail", "at": now - 2 * day, "fails": 1}}, now))
check("and is left after four times", not f.due(song, {"m|song": {"what": "fail", "at": now - 9 * day, "fails": 4}}, now))
ledger = {"m|%d" % i: {"what": "none", "at": now} for i in range(15)}
check("an artist with nothing in fifteen songs is left alone", f.dull(ledger, now) == {"m"})
check("not one with a single find", f.dull({**ledger, "m|x": {"what": "got", "at": now}}, now) == set())
check("what counts as refused", all(f.REFUSED.search(x) for x in ("HTTP Error 403: Forbidden", "Sign in to confirm you're not a bot", "HTTP Error 429")) and not f.REFUSED.search("Video unavailable"))

print("Where it is, for Atlas's page")
f.PROGRESS = os.path.join(TMP, "progress.json")
ledger = {"m|a": {"what": "got", "at": 100, "line": "/videos/x"}, "m|b": {"what": "none", "at": 200, "line": "nothing"}, "m|c": {"what": "fail", "at": 300, "line": "403", "fails": 1},
          "m|d": {"what": "fail", "at": 400, "line": "403", "fails": 4}}
f.tell("work", ledger, [song] * 20, song)
told = f.read(f.PROGRESS, {})
check("the song it is at, what is left, the next few", told["state"] == "work" and told["now"] == song and told["left"] == 20 and len(told["next"]) == 12, told)
check("when each is looked for again", [r["again"] for r in told["songs"]] == [0, 200 + f.NONE_AGAIN, 300 + f.FAIL_AGAIN, 0], told["songs"])
f.PROGRESS = os.path.join(TMP, "no", "such", "place")
f.log = lambda *a: None
f.tell("idle", ledger, [])
check("a note that can't be written stops nothing", True)
shutil.rmtree(TMP)
print("%d BAD" % len(bad) if bad else "all good")
sys.exit(1 if bad else 0)

"""Music videos: which file is which song's, what plays, and how it is handed over (server/atlas_videos.py, musicvid1).

  python3 tests/test_videos.py

The library is made up and the videos are only the parts of an MP4 that Atlas reads. Standard library only; nothing is
fetched. The part with Atlas's own server is skipped where Python is too old for it.
"""
import gzip
import http.client
import importlib.util
import json
import os
import shutil
import struct
import sys
import tempfile
import threading
import unicodedata

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "server"))
sys.dont_write_bytecode = True
import atlas_videos as av  # noqa: E402
import re  # noqa: E402

TMP = tempfile.mkdtemp(prefix="atlas-videos-test-")
bad = []


def check(what, ok, got=""):
    print("  %s %s%s" % ("ok  " if ok else "BAD ", what, "" if ok else "  %s" % (got,)))
    if not ok:
        bad.append(what)


def fold(name):                       # atlas.py's own
    s = unicodedata.normalize("NFKD", name)
    s = "".join(c for c in s if not unicodedata.combining(c)).lower().replace("&", "and")
    s = re.sub(r"[\W_]+", "", s)
    return s or name.strip().lower()


def box(kind, *parts):
    body = b"".join(parts)
    return struct.pack(">I4s", len(body) + 8, kind) + body


def trak(what, codec, wide=0, high=0):
    stsd = box(b"stsd", struct.pack(">II", 0, 1), box(codec, bytes(70)))
    return box(b"trak", box(b"tkhd", bytes(76), struct.pack(">II", wide << 16, high << 16)),
               box(b"mdia", box(b"hdlr", bytes(8), what, bytes(12)), box(b"minf", box(b"stbl", stsd))))


def mp4(seconds=240, picture=b"avc1", sound=b"mp4a", wide=1920, high=1080, weight=4000, long_header=False, moov_last=True):
    head = struct.pack(">IQQIQ", 1 << 24, 0, 0, 1000, seconds * 1000) if long_header else struct.pack(">IIIII", 0, 0, 0, 1000, seconds * 1000)
    traks = ([trak(b"vide", picture, wide, high)] if picture else []) + ([trak(b"soun", sound)] if sound else [])
    moov, mdat = box(b"moov", box(b"mvhd", head, bytes(76)), *traks), box(b"mdat", bytes(range(256)) * (weight // 256))
    return box(b"ftyp", b"isom", bytes(4)) + (mdat + moov if moov_last else moov + mdat)


FOLDER, HOME = os.path.join(TMP, "music", "videos"), os.path.join(TMP, "atlas")
os.makedirs(HOME)


def put(rel, data):
    path = os.path.join(FOLDER, rel)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as f:
        f.write(data)
    return path


# ---- a made-up library: albums [key, title, artist, artist id], songs [key, title, album, artist id, artist, no, seconds]
ALBUMS = [["a1", "Sound of Silver", "LCD Soundsystem", "ar1"], ["a2", "The Long Goodbye: LCD Soundsystem live at Madison Square Garden", "LCD Soundsystem", "ar1"],
          ["a3", "All My Friends", "LCD Soundsystem", "ar1"], ["a4", "MM..FOOD", "MF DOOM", "ar2"], ["a5", "Hail to the Thief", "Radiohead", "ar3"],
          ["a6", "Definitely Maybe", "Oasis", "ar4"], ["a7", "Demon Days", "Gorillaz", "ar5"], ["a8", "Love Songs", "山下達郎", "ar6"],
          ["a9", "Hits of the Year", "Various Artists", "va"], ["a10", "The Dark Side of the Moon", "Pink Floyd", "ar7"], ["a11", "Blurryface", "twenty one pilots", "ar8"],
          ["a12", "Clancy", "twenty one pilots", "ar8"]]
SONGS = [["t1", "All My Friends", "a1", None, None, 1, 458], ["t2", "All My Friends", "a2", None, None, 2, 470], ["t3", "All My Friends", "a3", None, None, 1, 458],
         ["t4", "One Beer (Madlib remix)", "a4", None, None, 1, 200], ["t5", "Hoe Cakes (Jake One remix)", "a4", None, None, 2, 200], ["t6", "Hoe Cakes", "a4", None, None, 3, 230],
         ["t7", "There There. (The Boney King of Nowhere.)", "a5", None, None, 1, 324], ["t8", "Live Forever", "a6", None, None, 1, 276],
         ["t9", "Feel Good Inc.", "a7", None, "Gorillaz feat. De La Soul", 1, 222], ["t10", "愛を描いて", "a8", None, None, 1, 240, 0, 0, 1, None, "Let's Kiss the Sun"],
         ["t11", "Somebody Told Me", "a9", None, "The Killers", 1, 197], ["t12", "Breathe (in the Air)", "a10", None, None, 1, 163],
         ["t13", "Overcompensate (live in Columbus)", "a12", None, None, 1, 236], ["t14", "Overcompensate", "a12", None, None, 2, 236],
         ["t15", "99 Problems", "a11", None, None, 1, 235], ["t16", "Stressed Out", "a11", None, None, 2, 202], ["t17", "Doubt (Interlude)", "a11", None, None, 3, 100]]
SONGS = [s + [0, 0, 1, None, ""][len(s) - 7:] if len(s) < 12 else s for s in SONGS]
ARTISTS = [["ar1", "LCD Soundsystem", 0, 0, 0, None, [], ""], ["ar6", "山下達郎", 0, 0, 0, None, [], "Tatsuro Yamashita"]]


def library(songs=SONGS):
    json.dump({"albums": ALBUMS, "tracks": songs, "artists": ARTISTS}, open(os.path.join(HOME, "lib.json"), "w"))
    json.dump({"nd": {s[0]: "nd-" + s[0] for s in songs}}, open(os.path.join(HOME, "match.json"), "w"))


logged = []
library()
v = av.Videos(HOME, FOLDER, fold, log=lambda *a: logged.append(" ".join(map(str, a))))

print("No folder, an empty one")
check("a folder that isn't there is no videos, not an error", v.view() == {"mark": "", "songs": {}, "left": []}, v.view())
check("and nothing is written for it", not os.path.exists(v.kept))
os.makedirs(FOLDER)
v.scan()
check("nor is an empty one", v.view()["songs"] == {})

print("What a file's name means")


def whose(rel):
    v.read_songs()
    return [s["key"] for s in v.find(rel)]


for rel, want in (("LCD Soundsystem - All My Friends.mp4", ["t1", "t3"]), ("LCD Soundsystem - All My Friends (Official Video) [1080p].mp4", ["t1", "t3"]),
                  ("LCD Soundsystem - All My Friends (Official Music Video) [HD] [AbCdEfGh1-_].mp4", ["t1", "t3"]), ("LCD_Soundsystem_-_All_My_Friends.mp4", ["t1", "t3"]),
                  ("LCD Soundsystem – All My Friends Official Video.mp4", ["t1", "t3"]), ("LCD Soundsystem/All My Friends.mp4", ["t1", "t3"]),
                  ("LCD Soundsystem/Sound of Silver (2007)/05 - All My Friends.mp4", ["t1", "t3"]), ("LCD Soundsystem/All My Friends-video.mp4", ["t1", "t3"]),
                  ("LCD Soundsystem/LCD Soundsystem - All My Friends.mp4", ["t1", "t3"]), ("LCD Soundsystem - All My Friends - Official Video.mp4", ["t1", "t3"]),
                  ("LCD Soundsystem - All My Friends (Live at Madison Square Garden).mp4", ["t2"]), ("LCD Soundsystem - All My Friends - Live at Madison Square Garden.mp4", ["t2"]),
                  ("LCD Soundsystem - All My Friends (Live at Glastonbury).mp4", []), ("LCD Soundsystem - All My Friends (Live).mp4", []),
                  ("twenty one pilots - Overcompensate (Live at Some Theatre).mp4", []),
                  ("LCD Soundsystem - All My Friends live.mp4", []), ("LCD Soundsystem/All My Friends-live.mp4", []),
                  ("LCD Soundsystem - All My Friends (Lyric Video).mp4", []), ("LCD Soundsystem - All My Friends (Official Video with Lyrics).mp4", []),
                  ("LCD Soundsystem - All My Friends (with lyrics).mp4", []),
                  ("LCD Soundsystem - All My Friends (Visualizer).mp4", []), ("LCD Soundsystem - All My Friends (Official Audio).mp4", []),
                  ("LCD Soundsystem - All My Friends (Making of).mp4", []), ("LCD Soundsystem - All My Friends (Franz Ferdinand cover).mp4", []),
                  ("LCD Soundsystem - All My Friends (Somebody Remix).mp4", []), ("Franz Ferdinand - All My Friends.mp4", []), ("All My Friends.mp4", []),
                  ("MF DOOM - One Beer (Madlib Remix).mp4", ["t4"]), ("MF DOOM - One Beer.mp4", []), ("MF DOOM - Hoe Cakes (Ant remix).mp4", []),
                  ("MF DOOM - Hoe Cakes (Jake One Remix) (Official Video).mp4", ["t5"]), ("MF DOOM - Hoe Cakes.mp4", ["t6"]),
                  ("Radiohead - There There.mp4", ["t7"]), ("Radiohead - There There (The Boney King of Nowhere).mp4", ["t7"]), ("Pink Floyd - Breathe.mp4", ["t12"]),
                  ("twenty one pilots - Doubt.mp4", []),
                  ("Oasis - Live Forever.mp4", ["t8"]), ("Oasis - Live Forever (Official HD Remastered Video).mp4", ["t8"]), ("Oasis - Live Forever (Live at Knebworth).mp4", []),
                  ("Gorillaz - Feel Good Inc. (Official Video).mp4", ["t9"]), ("Gorillaz - Feel Good Inc (feat. De La Soul).mp4", ["t9"]),
                  ("Gorillaz ft. De La Soul - Feel Good Inc.mp4", ["t9"]), ("Gorillaz - Feel Good Inc ft. De La Soul.mp4", ["t9"]),
                  ("山下達郎 - 愛を描いて.mp4", ["t10"]), ("Tatsuro Yamashita - Let's Kiss The Sun.mp4", ["t10"]),
                  ("The Killers - Somebody Told Me.mp4", ["t11"]), ("Various Artists - Somebody Told Me.mp4", []), ("Various Artists/The Killers - Somebody Told Me.mp4", ["t11"]),
                  ("twenty one pilots - Overcompensate (Live in Columbus, Ohio 2024).mp4", ["t13"]), ("twenty one pilots - Overcompensate (Live from Mexico City).mp4", []),
                  ("twenty one pilots - Overcompensate (Official Video).mp4", ["t14"]), ("twenty one pilots/99 Problems.mp4", ["t15"]),
                  ("twenty one pilots/07 99 Problems.mp4", ["t15"]), ("Twenty One Pilots - Stressed Out [OFFICIAL VIDEO].mp4", ["t16"])):
    check("%s: %s" % (rel, ", ".join(want) or "nobody's"), sorted(whose(rel)) == sorted(want), whose(rel))

print("What is in a file")


def said(data):
    path = put("probe.mp4", data)
    try:
        return av.probe(path)
    except av.Unfit as e:
        return str(e)
    finally:
        os.remove(path)


GOOD = {"seconds": 240.0, "width": 1920, "height": 1080}
check("H.264 and AAC, the index at the end", said(mp4()) == GOOD, said(mp4()))
check("the index first, and the long header", said(mp4(moov_last=False, long_header=True)) == GOOD, said(mp4(moov_last=False, long_header=True)))
check("HEVC the way Safari takes it", said(mp4(picture=b"hvc1")) == GOOD)
check("HEVC the way it doesn't", "hev1" in said(mp4(picture=b"hev1")))
check("AV1, VP9", "AV1" in said(mp4(picture=b"av01")) and "VP9" in said(mp4(picture=b"vp09")))
check("sound that isn't AAC", "Opus" in said(mp4(sound=b"Opus")))
check("no sound, no picture", "no sound" in said(mp4(sound=None)) and "no picture" in said(mp4(picture=None)))
check("half copied, either way round", all("all there" in str(said(mp4(moov_last=m)[:-300])) for m in (True, False)))
check("something else under that name", "isn't an MP4" in said(b"<html>not a video at all</html>" * 20))
check("nothing in it", "all there" in said(b""))

print("Files to songs")
put("LCD Soundsystem - All My Friends.mp4", mp4(259, high=720, wide=1280))
put("LCD Soundsystem/All My Friends (Official Video).mp4", mp4(267))
put("LCD Soundsystem - All My Friends (Live at Glastonbury).mp4", mp4(400))
put("Oasis - Live Forever.mkv", b"\x1aE\xdf\xa3")
put("Lovejoy - Call Me What You Like.mp4", mp4())
put("Radiohead - There There.mp4", mp4(30))
put("Gorillaz - Feel Good Inc.mp4", mp4()[:-10])
put(".hidden/Oasis - Live Forever.mp4", mp4())
put("._Oasis - Live Forever.mp4", mp4())
put("notes.txt", b"hello")
os.symlink("/etc/passwd", os.path.join(FOLDER, "MF DOOM - Hoe Cakes.mp4"))
v.scan()
got = v.view()
check("two files for one song: every copy of the song gets one, a live album doesn't", got["songs"] == {"nd-t1": "file", "nd-t3": "file"}, got)
check("by Atlas's own keys too", v.view(False)["songs"] == {"t1": "file", "t3": "file"})
left = {r["name"]: r["why"] for r in got["left"]}
check("what isn't used says why", set(left) == {"LCD Soundsystem - All My Friends (Live at Glastonbury).mp4", "Oasis - Live Forever.mkv", "Lovejoy - Call Me What You Like.mp4",
                                                "Radiohead - There There.mp4", "Gorillaz - Feel Good Inc.mp4"} and "MKV" in left["Oasis - Live Forever.mkv"]
      and "length" in left["Radiohead - There There.mp4"] and "all there" in left["Gorillaz - Feel Good Inc.mp4"], left)
code, one = v.one("nd-t1")
check("the sharper one is it", code == 200 and one["file"]["called"] == "All My Friends (Official Video).mp4" and one["file"]["height"] == 1080
      and one["file"]["seconds"] == 267.0 and one["tube"] is None, one)
check("a song without one, and one that isn't there", v.one("t8") == (200, {"file": None, "tube": None}) and v.one("nope")[0] == 404)
name, mark = one["file"]["name"], got["mark"]
check("the name leads to the file", v.path(name) == os.path.realpath(os.path.join(FOLDER, "LCD Soundsystem/All My Friends (Official Video).mp4")))
check("nothing else does", not any(v.path(n) for n in ("../../etc/passwd", "All My Friends (Official Video).mp4", "0" * 20 + ".mp4", "", name + "/")))
real, opened = av.probe, []
av.probe = lambda p: opened.append(p) or real(p)
v.scan()
check("a second look opens nothing again", opened == [], opened)
again = av.Videos(HOME, FOLDER, fold, log=lambda *a: None)
check("nor does Atlas after a restart, and it says the same", again.view() == got and opened == [], opened)
put("Gorillaz - Feel Good Inc.mp4", mp4())
v.scan()
check("a file that has arrived whole is taken", "nd-t9" in v.view()["songs"] and len(opened) == 1 and v.view()["mark"] != mark)
path = put("LCD Soundsystem/All My Friends (Official Video).mp4", mp4(268))
os.utime(path, (1, 1))
check("a file that changed is not handed over under its old name", v.path(name) is None)
v.scan()
check("it gets another", v.one("t1")[1]["file"]["name"] != name)
av.probe = real

print("The wrong video")
first = v.one("t1")[1]["file"]
mark = v.view()["mark"]
code, res = v.post({"action": "wrong", "song": "nd-t1", "which": "file", "name": first["name"]})
check("the next best comes in its place", code == 200 and res["file"]["called"] == "LCD Soundsystem - All My Friends.mp4", res)
check("on every album the song is on", v.one("t3")[1]["file"]["name"] == res["file"]["name"] and v.view()["mark"] != mark)
second = res["file"]["name"]
code, res = v.post({"action": "wrong", "song": "t3", "which": "file", "name": second})
check("and then there is none", res == {"file": None, "tube": None} and "nd-t1" not in v.view()["songs"], res)
check("after a restart too", av.Videos(HOME, FOLDER, fold, log=lambda *a: None).one("t1")[1]["file"] is None)
v.post({"action": "right", "song": "t1", "which": "file", "name": second})
code, res = v.post({"action": "right", "song": "t1", "which": "file", "name": first["name"]})
check("taken back", res["file"] == first and json.load(open(v.no))["wrong"] == {}, res)
check("nonsense is refused", [v.post(b)[0] for b in (None, {}, {"action": "wrong", "song": "t1", "which": "tube"}, {"action": "wrong", "song": "t1", "which": "file", "name": "x"},
                                                     {"action": "wrong", "song": "zz", "which": "file", "name": second})] == [400, 400, 400, 404, 404])
v.post({"action": "wrong", "song": "t1", "which": "file", "name": first["name"]})
kept = open(v.no).read()
open(v.no, "w").write("{half")
check("a list of wrong ones that can't be read is not written over", v.post({"action": "wrong", "song": "t1", "which": "file", "name": second})[0] == 503 and open(v.no).read() == "{half")
library(SONGS[:3])
check("and what was known still counts", v.one("t1")[1]["file"]["name"] == second, v.one("t1"))
open(v.no, "w").write(kept)
v.post({"action": "right", "song": "t1", "which": "file", "name": first["name"]})

print("A new build, a folder that goes")
check("the songs are read again after a build", v.one("t9")[0] == 404)
library()
check("and are back with the next", v.one("t9")[1]["file"] is not None)
os.rename(FOLDER, FOLDER + "-away")
v.scan()
check("the folder is away: none, and no error", v.view()["songs"] == {})
os.rename(FOLDER + "-away", FOLDER)
v.scan()
check("it is back", len(v.view()["songs"]) == 3, v.view())

print("Still pictures")
v.make_stills()
check("none without ffmpeg", not os.path.exists(v.stills))


class Pretend:                             # ffmpeg: a fuller picture past 110 s, and nothing for one of the files
    DEVNULL = None

    @staticmethod
    def run(cmd, **_):
        out = b"" if "Glastonbury" in " ".join(cmd) else b"the fullest picture" if float(cmd[cmd.index("-ss") + 1]) > 110 else b"plain"
        return type("Done", (), {"returncode": 0 if out else 1, "stdout": out})


kept_run, av.subprocess = av.subprocess, Pretend
v.ffmpeg = sys.executable
v.scan()
v.make_stills()
name = v.one("t9")[1]["file"]["name"][:20] + ".jpg"
check("the fullest of a few places", v.still(name) and open(v.still(name)).read() == "the fullest picture", v.still(name))
check("one it can't be made of is not tried for ever", len(v.no_still) == 1 and all(not n.endswith(".tmp") for n in os.listdir(v.stills)), (v.no_still, os.listdir(v.stills)))
check("nothing but pictures by that address", not any(v.still(n) for n in ("../videos.json", "x.jpg", name[:-4] + ".mp4", "")))
open(os.path.join(v.stills, "0" * 20 + ".jpg"), "w").close()
v.make_stills()
check("the picture of a file that went goes too", "0" * 20 + ".jpg" not in os.listdir(v.stills) and v.still(name))

av.subprocess, v.ffmpeg = kept_run, ""

print("where the song is in its video")
import random  # noqa: E402
dice = random.Random(7)
made = lambda seconds: [[dice.uniform(-1, 1) for _ in range(int(seconds * av.SYNC_RATE))] for _ in range(3)]
piece = lambda bands, a, b: [one[int(a * av.SYNC_RATE):int(b * av.SYNC_RATE)] for one in bands]
joined = lambda *parts: [sum((p[i] for p in parts), []) for i in range(3)]
worse = lambda bands: [[x + dice.uniform(-.4, .4) for x in one] for one in bands]
tune = made(120)
check("the same all along", av.places(tune, worse(tune)) == [[0.0, 0.0]], av.places(tune, worse(tune)))
got = av.places(tune, joined(made(31), worse(tune), made(20)))
check("a beginning of its own", got == [[0.0, 31.0]], got)
got = av.places(joined(made(4), tune), joined(worse(tune), made(9)))
check("a song that begins before its video does", len(got) == 1 and abs(got[0][0] - got[0][1] - 4) < 0.01, got)
got = av.places(tune, joined(worse(piece(tune, 0, 60)), made(25), worse(piece(tune, 60, 120))))
check("a scene in the middle", len(got) == 2 and got[0] == [0.0, 0.0] and got[1][1] - got[1][0] == 25 and 54 <= got[1][0] <= 66, got)
got = av.places(tune, joined(worse(piece(tune, 0, 48)), worse(piece(tune, 72, 120))))
check("a verse that the video leaves out", len(got) == 2 and got[1][0] - got[1][1] == 24, got)
got = av.places(joined(piece(tune, 0, 60), piece(tune, 0, 14), piece(tune, 74, 120)), worse(joined(piece(tune, 0, 60), made(14), piece(tune, 74, 120))))
check("a chorus that comes twice doesn't send it back", got == [[0.0, 0.0]], got)
beat = made(6)
loop = joined(beat, beat, beat, beat, made(90))
got = av.places(loop, worse(joined(made(0.5), loop)))
check("nor does a beat that repeats", got == [[0.0, 0.5]], got)
check("another recording is not found", av.places(tune, made(130)) == [] and av.places(tune, made(3)) == [])
check("nor is one with hardly any of it", av.places(tune, joined(made(100), worse(piece(tune, 0, 24)))) == [])

v.music = os.path.join(TMP, "music")
pairs = v.pairs()
check("without a list of the songs' files nothing is compared", pairs == {} and v.make_places() is False)
with_one = sorted(k for k, rels in v.state()["songs"].items() if rels)
os.makedirs(v.music, exist_ok=True)
for k in with_one:
    open(os.path.join(v.music, k + ".flac"), "w").close()
json.dump({"songs": {k: {"path": k + ".flac"} for k in with_one}}, open(os.path.join(v.home, "songkeys.json"), "w"))
asked, v.ffmpeg = [], sys.executable
v.compare = lambda song, video: asked.append(os.path.basename(song)) or ([[0.0, 9.0]] if len(asked) > 1 else (_ for _ in ()).throw(RuntimeError("no sound in it")))
one = lambda k: v.one(k)[1]["file"]["at"]
check("not compared yet", one(with_one[0]) is None, one(with_one[0]))
check("a few at a time", v.make_places(most=0) is False and not asked or len(with_one) > 0 and v.make_places(most=60) is False and len(asked) == len(with_one), (len(asked), len(with_one)))
check("each song's place in its video is told, and one that can't be compared is not found", sorted(map(str, map(one, with_one))) == ["[[0.0, 9.0]]"] * (len(with_one) - 1) + ["[]"], list(map(one, with_one)))
v.make_places()
check("none is compared twice", len(asked) == len(with_one))
w = av.Videos(v.home, v.folder, fold, lambda *a: None, sys.executable, v.music)
check("also after a restart", w.make_places() is False and w.one(with_one[-1])[1]["file"]["at"] == one(with_one[-1]))
with open(os.path.join(v.music, with_one[0] + ".flac"), "w") as f:
    f.write("another file")
v.make_places()
check("a song whose file was replaced is compared again", len(asked) == len(with_one) + 1)
v.ffmpeg = ""

print("The list for the helper beside Vidarr")
MB = "e21857d5-3256-4547-afb3-4b6ded592596"
KEPT = [a[:] for a in ALBUMS]
for a in ALBUMS:
    if a[3] in ("ar1", "ar2", "ar5"):
        a[3] = MB[:-1] + a[3][-1]
library([s[:7] + [{"t1": 2, "t6": 9, "t9": 50}.get(s[0], 0)] + s[8:] for s in SONGS] + [["t18", "Dare \u2013 (Intro)", "a7", None, None, 9, 200, 0, 0, 1, None, ""], ["t19", "Don\u2019t Get Lost (feat. Somebody)", "a7", None, None, 8, 200, 3, 0, 1, None, ""],
                                                                                                ["t20", "Skip", "a7", None, None, 7, 30, 3, 0, 1, None, ""]])
v.want()
rows = json.load(open(v.want_file))["songs"]
check("songs without a video, the most played first, in plain words, no remix, live take, intro or snippet, and only artists MusicBrainz knows",
      [r["title"] for r in rows] == ["Hoe Cakes", "Don't Get Lost"] and rows[1] == {"mb": MB[:-1] + "5", "artist": "Gorillaz", "title": "Don't Get Lost"}, rows)
at = os.stat(v.want_file).st_mtime_ns
v.want()
check("written only when it changed", os.stat(v.want_file).st_mtime_ns == at)
name = v.one("t9")[1]["file"]["name"]
v.post({"action": "wrong", "song": "t9", "which": "file", "name": name})
v.want()
check("a song whose video was wrong is not asked for again", "Feel Good Inc." not in [r["title"] for r in json.load(open(v.want_file))["songs"]])
v.post({"action": "right", "song": "t9", "which": "file", "name": name})

print("How far the helper is")
now = int(av.time.time())
check("no helper: off, and the videos all the same", v.progress()["state"] == "off" and [r["title"] for r in v.progress()["videos"]] != [] and v.progress()["missed"] == [])
HER = MB[:-1] + "5"
json.dump({"v": 1, "at": now, "state": "work", "now": rows[1], "until": 0, "left": 2, "next": [rows[0], {"mb": "x", "artist": "Gone", "title": "Away"}],
           "songs": [{"key": HER + "|don't get lost", "what": "none", "at": now - 100, "again": now + 9, "line": "nothing"},
                     {"key": HER + "|gone since", "what": "fail", "at": now - 50, "again": now + 5, "line": "403"}, {"key": HER + "|feel good inc.", "what": "got", "at": now - 10, "again": 0, "line": ""}]},
          open(v.told_file, "w"))
p = v.progress()
check("what it is at, as this library has it", p["state"] == "work" and p["now"] == {"key": "t19", "title": "Don\u2019t Get Lost (feat. Somebody)", "artist": "Gorillaz", "album": "a7"}, p["now"])
check("what comes next, also a song that went", [r.get("key") for r in p["next"]] == ["t6", None] and p["next"][1] == {"title": "Away", "artist": "Gone"}, p["next"])
check("the songs without one, the latest first, a reason only for what failed", [(r["title"], r["what"], r.get("line")) for r in p["missed"]] == [
    ("gone since", "fail", "403"), ("Don\u2019t Get Lost (feat. Somebody)", "none", None)] and p["tried"] == 3 and p["left"] == 2, p["missed"])
check("a video once, though its song is on two albums", sorted(r["title"] for r in p["videos"]) == ["All My Friends", "Feel Good Inc."] and p["bytes"] > 0, p["videos"])
told = json.load(open(v.told_file))
json.dump({**told, "at": now - 3 * 3600}, open(v.told_file, "w"))
check("one that says nothing any more is off", v.progress()["state"] == "off" and v.progress()["now"] is None)
json.dump({**told, "at": now - 3 * 3600, "state": "rest", "until": now + 3600}, open(v.told_file, "w"))
check("but not one that said it would rest", v.progress()["state"] == "rest")
open(v.told_file, "w").write("{half")
check("a half written note is no error", v.progress()["state"] == "off")
json.dump(told, open(v.told_file, "w"))
ALBUMS[:] = KEPT
library()

print("Through Atlas's server")
os.environ.update(ATLAS_HOME=HOME, ATLAS_DOCTOR_DIR=os.path.join(TMP, "doctor"), ATLAS_MUSIC_ROOT=os.path.join(TMP, "music", "library"))
spec = importlib.util.spec_from_file_location("atlas", os.path.join(ROOT, "server", "atlas.py"))
atlas = importlib.util.module_from_spec(spec)
try:
    spec.loader.exec_module(atlas)
except SyntaxError as e:
    print("  skipped: server/atlas.py needs a newer Python than %d.%d (%s)" % (sys.version_info[0], sys.version_info[1], e))
    atlas = None
if atlas:
    atlas.log = lambda *a: None
    httpd = atlas.ThreadingHTTPServer(("127.0.0.1", 0), atlas.Handler)
    threading.Thread(target=httpd.serve_forever, daemon=True).start()

    def ask(method, path, body=None, **headers):
        c = http.client.HTTPConnection("127.0.0.1", httpd.server_address[1], timeout=10)
        c.request(method, path, json.dumps(body) if body is not None else None, {k.replace("_", "-"): x for k, x in headers.items()})
        r = c.getresponse()
        data = r.read()
        c.close()
        return r.status, dict(r.getheaders()), data
    code, head, data = ask("GET", "/atlas/api/videos/progress", Accept_Encoding="gzip")
    check("the progress, packed", code == 200 and head.get("Content-Encoding") == "gzip" and json.loads(gzip.decompress(data))["tried"] == 3, head)
    code, _, data = ask("GET", "/atlas/api/videos")
    check("the list", code == 200 and json.loads(data) == json.loads(json.dumps(v.view())), data[:200])
    check("the list by Atlas's keys", set(json.loads(ask("GET", "/atlas/api/videos?by=t")[2])["songs"]) == {"t1", "t3", "t9"})
    one = json.loads(ask("GET", "/atlas/api/video/nd-t1")[2])
    whole = open(v.path(one["file"]["name"]), "rb").read()
    code, head, data = ask("GET", "/atlas/videos/" + one["file"]["name"])
    check("the whole file, as a video, to be kept", code == 200 and data == whole and head["Content-Type"] == "video/mp4" and "immutable" in head["Cache-Control"], head)
    code, head, data = ask("GET", "/atlas/videos/" + one["file"]["name"], Range="bytes=1000-1999")
    check("a part from the middle", code == 206 and data == whole[1000:2000] and head["Content-Range"] == "bytes 1000-1999/%d" % len(whole), head)
    code, head, data = ask("GET", "/atlas/videos/" + json.loads(ask("GET", "/atlas/api/video/t9")[2])["file"]["name"][:20] + ".jpg")
    check("its still picture", code == 200 and head["Content-Type"] == "image/jpeg" and data == b"the fullest picture", head)
    check("not anything else", [ask("GET", "/atlas/videos/" + n)[0] for n in ("..%2f..%2fetc%2fpasswd", "a.mp4", "")] == [404] * 3)
    code, _, data = ask("POST", "/atlas/api/video", {"action": "wrong", "song": "nd-t1", "which": "file", "name": one["file"]["name"]})
    check("\"wrong\" gets through", code == 200 and json.loads(data)["file"]["name"] == second, data)
    check("not from another site", ask("POST", "/atlas/api/video", {"action": "right"}, Origin="https://example.org")[0] == 403)
    httpd.shutdown()

shutil.rmtree(TMP)
print("%d BAD" % len(bad) if bad else "all good")
sys.exit(1 if bad else 0)

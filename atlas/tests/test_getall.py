"""Which folders of a playlist's "Get all" may go in with one press (doctor/doctor_inbox.py: single_of, import_bundle).

  python3 tests/test_getall.py

Lifts the functions out of the file by name (tests/pyextract.py) and gives them a made-up library, wishlist and lookups. The
whole way through, with real beets, is tests/beets/inbox_getall.sh, run by tools/nas-check.sh. Standard library only, Python 3.9
compatible.
"""
import json
import os
import re
import sys
import tempfile
import threading
import time
import unicodedata

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pyextract import lift  # noqa: E402

SOURCE = os.path.join(ROOT, "doctor", "doctor_inbox.py")
CODE = open(SOURCE, encoding="utf-8").read()
TMP = tempfile.mkdtemp(prefix="atlas-getall-test-")
os.environ["DOCTOR_WANTS"] = os.path.join(TMP, "wants.json")
FAILED, PASSED = [], []


def check(name, ok, detail=""):
    (PASSED if ok else FAILED).append(name)
    print("  %s %s%s" % ("ok  " if ok else "FAIL", name, "" if ok else "  " + str(detail)))


class Library:
    """beets' library, as far as this asks it: rows of songs, and the copy of an album by its number."""
    def __init__(self):
        self.songs, self.albums = [], {}

    def transaction(self):
        return self

    def __enter__(self):
        return self

    def __exit__(self, *_):
        return False

    def query(self, _):
        return [(s["title"], s["artist"], s.get("albumartist") or s["artist"], "Cannibalism", 1978, 1998, C, s.get("length"), s.get("aid"), 1, 3) for s in self.songs]

    def get_album(self, aid):
        return type("Album", (), {"items": lambda _: self.albums[aid]})()


class Doctor:
    LIB = Library()

    @staticmethod
    def completeness(its):
        most = max(i["tracktotal"] for i in its)
        return [n for n in range(1, most + 1) if n not in {i["track"] for i in its}], 0, most


DOCTOR = Doctor()
ns = {"re": re, "os": os, "json": json, "time": time, "unicodedata": unicodedata, "D": lambda: DOCTOR, "READY_PCT": 90, "now": time.time,
      "_st": {"songs": (0, None), "ran": 0, "wished": (0, None), "lock": threading.Lock(), "jobs": [], "running": None, "jkick": threading.Event()}}
for name in ("OTHER_TAKE", "NO_ALBUM", "EDITION", "CHOICE", "ALIKE", "KINDS", "SAME_SONG", "BESIDE_IT", "WITH_MORE", "WITH", "NUMBER", "A_NUMBER", "PART", "CREDIT", "NOT_THEM"):
    exec(re.search(r"^%s = .*(?:\n .*)*" % name, CODE, re.M)[0], ns)
exec(re.search(r"^SIGNS = .*?(?=^def unique)", open(os.path.join(ROOT, "doctor", "doctor_intake.py"), encoding="utf-8").read(), re.M | re.S)[0], ns)
lift(SOURCE, ["read_json", "_tnorm", "file_title", "misplaced", "album_name", "artist_name", "kinds", "beside", "song_name", "a_song", "same_song", "library_songs", "in_library", "there",
              "by_itself", "wished_songs",
              "is_full", "song_in", "file_song", "single_of", "goes_into", "import_bundle"], ns)
A, B, C = ("%08d-0000-4000-8000-000000000000" % n for n in (1, 2, 3))


def wishes(*songs):
    with open(os.environ["DOCTOR_WANTS"], "w") as f:
        json.dump({"items": [{"kind": "song", "artist": a, "title": t, "album": al} for a, t, al in songs]}, f)
    ns["_st"]["wished"] = (0, None)


def library(*songs, **albums):
    DOCTOR.LIB.songs = [{"title": t, "artist": a} for a, t in songs]
    DOCTOR.LIB.albums = {int(k[1:]): v for k, v in albums.items()}
    ns["_st"]["songs"] = (0, None)


def file(title, artist="Can", length=214.0, name=None):
    return {"title": title, "artist": artist, "length": length, "file": name or "01 - %s.flac" % title, "path": "/r/x/%s" % title}


def release(mbid, album, tracks, files, fit, artist="Can", pct=30, dups=(), extra=(), **info):
    """A candidate: `tracks` as (title, length), `files` by the number of the track beets put each on."""
    rows = [{"track": {"title": t, "artist": info.get("by", artist), "length": n, "index": i + 1}, "file": files.get(i)} for i, (t, n) in enumerate(tracks)]
    for r in rows:
        if r["file"]:
            r["lengthDiff"] = round(r["file"]["length"] - r["track"]["length"], 1)
    return {"pct": pct, "fit": fit, "extra": list(extra), "missing": len(tracks) - len(files), "rows": rows, "dups": list(dups),
            "info": dict({"id": mbid, "album": album, "artist": artist}, **info)}


def looked(files, *found, **more):
    tags = more.get("tags") or {"artist": files[0]["artist"] if files else None, "album": more.get("album", "Ege Bamyasi")}
    return {"stale": False, "result": {"albums": [{"n": 0, "files": files, "tags": tags, "candidates": list(found)}]}}


def single(*args, **more):
    ns["_st"]["songs"] = (0, None)
    return ns["single_of"]({"key": "k", "name": "x"}, looked(*args, **more))


def into(*args, **more):
    """The album the card names: it has to be the one the import goes by, whichever beets likes best."""
    return ns["goes_into"](looked(*args, **more), *single(*args, **more))


EGE = [("Pinch", 571), ("Sing Swan Song", 290), ("One More Night", 336), ("Vitamin C", 214), ("Soup", 632), ("I'm So Green", 186), ("Spoon", 184)]
copy = {"id": 7, "mbid": B, "album": "Ege Bamyasi", "albumartist": "Can"}
wishes(("Can", "Vitamin C", "Ege Bamyasi"), ("Can", "Spoon", "Ege Bamyasi"))
library(("Neu!", "Hallogallo"))
c = file("Vitamin C")

print("One song of an album")
r = single([c], release(A, "Ege Bamyasi", EGE, {3: c}, 97))
check("a perfect song alone is ready, though beets calls it 30%", r == ("ready", {"choices": ["0=" + A], "dup": "skip"}), r)
r = single([c], release(C, "Vitamin C", [("Vitamin C", 214)], {0: c}, 54, pct=54), release(A, "Ege Bamyasi", EGE, {3: c}, 89))
check("the album that was asked for goes before the single beets likes best", r[1] and r[1]["choices"] == ["0=" + A], r)
r = into([c], release(C, "Vitamin C", [("Vitamin C", 214)], {0: c}, 54, pct=54), release(A, "Ege Bamyasi", EGE, {3: c}, 89, year=2004, original_year=1972, releasegroup_id=B))
check("  and that is the one the card names", r == {"album": "Ege Bamyasi", "artist": "Can", "year": 1972, "rg": B}, r)
check("  where it needs a look, or was not looked up yet, none is named", into([c], release(A, "Some Other Record", EGE, {3: c}, 70)) is None and ns["goes_into"](None, None, None) is None)
r = single([c], release(A, "Ege Bamyasi", EGE, {3: c}, 67))
check("another year, country or medium doesn't matter when all the names are right", r[0] == "ready", r)
r = single([c], release(A, "Some Other Record", EGE, {3: c}, 70))
check("an album of another name that beets isn't sure of: a look", r[0] == "look", r)
r = single([c], release(A, "Some Other Record", EGE, {3: c}, 95))
check("  when beets is sure of it, it is ready", r[0] == "ready", r)
r = single([c], release(A, "100 Hits", EGE, {3: c}, 98, va=True), album="100 Hits")
check("a compilation nobody asked for: a look", r[0] == "look", r)
for name, e, rec in (("not looked up yet", {}, None), ("changed since it was looked up", {}, dict(looked([c]), stale=True))):
    check(name + ": not known", ns["single_of"](e, rec) == (None, None))
check("the lookup failed, nobody knows it, or two albums in one folder: a look", ns["single_of"]({}, {"error": "x"})[0] == "look" and single([c])[0] == "look"
      and ns["single_of"]({}, {"result": {"albums": [{"n": 0}, {"n": 1}]}})[0] == "look")
r = single([c], dict(release(A, "Ege Bamyasi", EGE, {3: c}, 97), fit=None))
check("a lookup from before this was there: a look", r[0] == "look", r)
r = single([c], release("not-an-id", "Ege Bamyasi", EGE, {3: c}, 97))
check("a release that can't be named to beets: a look", r[0] == "look", r)

print("Not the song that was asked for")
odd = file("Vitamin C (Live)")
check("a live version nobody asked for", single([odd], release(A, "Ege Bamyasi", EGE, {3: odd}, 95))[0] == "look")
check("on a live album", single([c], release(A, "Live in Stuttgart", EGE, {3: c}, 95), album="Live in Stuttgart")[0] == "look"
      and single([c], release(A, "Ege Bamyasi", EGE, {3: c}, 95, albumtype="live"))[0] == "look")
rem = file("Vitamin C (U.N.K.L.E. Remix)")
check("a remix", single([rem], release(A, "Sacrilege", [("Vitamin C (U.N.K.L.E. Remix)", 214)], {0: rem}, 99))[0] == "look")
wishes(("Can", "Vitamin C (Live)", "Live in Stuttgart"))
check("  asked for live, it is ready", single([odd], release(A, "Live in Stuttgart", [("Vitamin C (live)", 214)], {0: odd}, 95, albumtype="live"))[0] == "ready")
check("  asked for live, and the studio one came", single([c], release(A, "Ege Bamyasi", EGE, {3: c}, 97))[0] == "look")
wishes(("Can", "Vitamin C", "Ege Bamyasi"), ("Can", "Spoon", "Ege Bamyasi"), ("Can", "Suite, Pt. 1", "Suite"))
two = file("Suite, Pt. 2")
check("part two of what part one was asked of", single([two], release(A, "Suite", [("Suite, Pt. 1", 200), ("Suite, Pt. 2", 214)], {1: two}, 99))[0] == "look")
cover = file("Vitamin C", artist="Some Cover Band")
check("the same title by somebody else", single([cover], release(A, "Covers", [("Vitamin C", 214)], {0: cover}, 99, artist="Some Cover Band"))[0] == "look")
long = file("Vitamin C", length=640.0)
check("much longer than the track", single([long], release(A, "Ege Bamyasi", EGE, {3: long}, 92))[0] == "look")
check("on another song's track", single([c], release(A, "Ege Bamyasi", EGE, {6: c}, 92))[0] == "look")
more = file("Pinch", length=571.0)
check("a second song that nobody asked for", single([c, more], release(A, "Ege Bamyasi", EGE, {3: c, 0: more}, 97))[0] == "look")
again = file("Vitamin C", name="vitamin c.mp3")
check("a second copy of it, that fits on no track", single([c, again], release(A, "Ege Bamyasi", EGE, {3: c}, 90, extra=[again]))[0] == "look")
check("no song at all", single([], release(A, "Ege Bamyasi", EGE, {}, 97))[0] == "look")

check("no length on the release to go by", single([c], release(A, "Ege Bamyasi", [(t, 0) for t, _ in EGE], {3: c}, 97))[0] == "look")

print("Another version of it (Dec 30: a second reader of this got a live take and a club mix in with one press)")
wrong = []
VARIANTS = ["(Club Mix)", "(Extended Mix)", "(Sped Up)", "(Slowed + Reverb)", "(Nightcore)", "(8D Audio)", "(Radio Edit)", "(Reprise)", "(Interlude)", "(Skit)", "(Intro)",
            "(Can's Version)", "(A Cappella)", "(Dub)", "(VIP)", "(Piano Version)", "(Japanese Version)", "(Rework)", "(Bootleg)", "(Cover)", "- Club Mix", "- Sped Up Version",
            "- Extended Mix", "(Remix)", "(Orchestral)", "(Unplugged)", "(Alternate Take)", "(Outtake)", "(Rehearsal)", "(with the London Symphony Orchestra)", "- From the Basement",
            "(Clean)", "(Part Two)", "Part 2", "(feat. Somebody) [Club Mix]", "- Live / Remastered 2009", "(Original Version)", "(2009 Mix)"]
for v in VARIANTS:
    v, plain = "Vitamin C " + v, ("Can", "Vitamin C", "Ege Bamyasi")
    f, on = file(v), [("Pinch", 571), (v, 214)]
    wishes(plain)
    library()
    wrong += [("came for the plain one", v)] * (single([f], release(A, "Ege Bamyasi", on, {1: f}, 97))[0] == "ready")
    wrong += [("its own single", v)] * (single([f], release(A, "Vitamin C", [(v, 214)], {0: f}, 97, albumtype="single"), album="Vitamin C")[0] == "ready")
    wrong += [("on the plain one's track", v)] * (single([f], release(A, "Ege Bamyasi", EGE, {3: f}, 97))[0] == "ready")
    library(("Can", v))
    wrong += [("taken for the plain one, that isn't here", v)] * (single([c], release(A, "Ege Bamyasi", EGE, {3: c}, 97))[0] != "ready")
    wishes(("Can", v, "Ege Bamyasi"))
    library()
    wrong += [("asked for, and the plain one came", v)] * (single([c], release(A, "Ege Bamyasi", EGE, {3: c}, 97))[0] == "ready")
    wrong += [("asked for, and it came", v)] * (single([f], release(A, "Ege Bamyasi", on, {1: f}, 97))[0] != "ready")
check("%d ways to be another version" % len(VARIANTS), not wrong, wrong)
wishes(("Can", "Vitamin C", "Ege Bamyasi"), ("Can", "Spoon", "Ege Bamyasi"))
wrong = [n for n in ("Ege Bamyasi (Live at the BBC)", "Ege Bamyasi (Karaoke)", "Ege Bamyasi Unplugged", "Ege Bamyasi: The Remixes", "Ege Bamyasi Concert", "Can in the Mix")
         if single([c], release(A, n, EGE, {3: c}, 97), album=n)[0] != "look"]
check("albums that say it by their name", not wrong, wrong)
wrong = [n for n in ("Can Tribute Band", "The Karaoke Channel", "Can, Karaoke Version", "Made famous by Can")
         if single([dict(c, artist=n)], release(A, "Ege Bamyasi", EGE, {3: dict(c, artist=n)}, 97, artist=n))[0] != "look"]
check("somebody who plays like them", not wrong, wrong)
for kind in ("live", "remix", "dj-mix", "demo"):
    check("an album MusicBrainz calls %s, though its name doesn't" % kind, single([c], release(A, "Stop Making Sense", EGE, {3: c}, 97, albumtype="album", albumtypes=["album", kind]), album="Stop Making Sense")[0] == "look")
live = release(A, "Stop Making Sense", EGE, {3: c}, 97, albumtype="album", albumtypes=["album", "live"])
studio = release(B, "Ege Bamyasi", EGE, {3: c}, 85, albumtype="album", albumtypes=["album"])
check("  the file is off that one, and the studio album fits it as well", single([c], live, studio, album="Stop Making Sense")[0] == "look", single([c], live, studio, album="Stop Making Sense"))
check("  the file says an album nobody knows", single([c], studio, album="Bootlegs 7")[0] == "look" and single([c], studio, album="Who Knows")[0] == "look")
noted = release(A, "Ege Bamyasi", EGE, {3: c}, 97)
noted["rows"][3]["track"]["disambig"] = "live, 1972-02-03: Cologne"
check("a recording MusicBrainz notes as live", single([c], noted)[0] == "look")
wishes(("Can", "Vitamin C", "Stop Making Sense"))
check("  also when that album was asked for, without a word of live", single([c], live, album="Stop Making Sense")[0] == "look")
wishes(("Hole", "Violet", "Live Through This"))
violet = file("Violet", "Hole")
check("  \"Live Through This\" is no live album, and asked for by its name", single([violet], release(A, "Live Through This", [("Violet", 214)], {0: violet}, 97, artist="Hole"), album="Live Through This")[0] == "ready")
wishes(("Can", "Vitamin C", "Ege Bamyasi"), ("Can", "Spoon", "Ege Bamyasi"))
check("an \"alternate cover\" is about the sleeve", single([c], release(A, "Ege Bamyasi", EGE, {3: c}, 97, albumdisambig="alternate cover"))[0] == "ready")

print("Written a little differently")
name = ns["song_name"]
SAME = [("Shine On You Crazy Diamond (Pts. 1-5)", "Shine On You Crazy Diamond, Parts I\u2013V"), ("Another Brick in the Wall, Pt. 2", "Another Brick in the Wall (Part Two)"),
        ("You & Me", "You and Me"), ("Song - 2011 Remaster", "Song"), ("Song (Remastered 2011)", "Song - Remastered"), ("Song - Mono / Remastered 2009", "Song"), ("Song (Album Version)", "Song"),
        ("Song - Live / Remastered", "Song (Live)"), ("Song [Bonus Track]", "Song"), ("Song (feat. A, B & C)", "Song ft. A"), ("Song - From \"Some Film\"", "Song"), ("Song (with Somebody)", "Song"),
        ("(I Can't Get No) Satisfaction - Mono", "I Can\u2019t Get No Satisfaction"), ("Song (Original Mix)", "Song"), ("Song - 50th Anniversary Edition", "Song (Deluxe)"), ("Café", "Cafe")]
OTHER = [("Shine On You Crazy Diamond (Parts 1-5)", "Shine On You Crazy Diamond (Parts 6-9)"), ("Suite, Pt. 1", "Suite, Pt. 15"), ("Suite Pt. 1-5", "Suite Pt. 15"), ("10 ft Tall", "10 ft Under"),
         ("Song No. 2", "Song No. 3"), ("Love Story (Taylor's Version)", "Love Story"), ("???", "!!!"), ("がらす", "からす"), ("Song - Live", "Song")]
wrong = [(a, b) for a, b in SAME if name(a) != name(b)] + [(a, b) for a, b in OTHER if name(a) == name(b)]
check("which names are the same, and which are not", not wrong, [(a, b, name(a), name(b)) for a, b in wrong])
for wished, came, artist in (("Vitamin C - 2004 Remastered Version", "Vitamin C", "Can"), ("Vitamin C (feat. Somebody)", "Vitamin C", "Can"), ("Vitamin C", "VITAMIN C", "CAN"),
                             ("Vitamin C", "Vitamin C feat. Somebody", "Can & Somebody"), ("Vitamín C", "Vitamin C", "Can feat. Somebody")):
    wishes(("Can", wished, "Ege Bamyasi (Remastered)"))
    f = file(came, artist)
    r = single([f], release(A, "Ege Bamyasi", EGE, {3: f}, 90))
    check("  %s for %s by %s" % (wished, came, artist), r[0] == "ready", r)
wishes(("Can", "Vitamin C", "Vitamin C - Single"))
r = single([c], release(A, "Ege Bamyasi", EGE, {3: c}, 89), release(C, "Vitamin C", [("Vitamin C", 214)], {0: c}, 70))
check("Apple's \"- Single\" means the single", r[1] and r[1]["choices"] == ["0=" + C], r)
bare = dict(file(None, name="03 - Can - Vitamin C.flac"), title="", artist="")
wishes(("Can", "Vitamin C", "Ege Bamyasi"), ("Can", "Spoon", "Ege Bamyasi"))
r = single([bare], release(A, "Ege Bamyasi", EGE, {3: bare}, 80), tags={"artist": "Can", "album": "Ege Bamyasi"})
check("a file without a title goes by its name", r[0] == "ready", r)
wishes(("王菲", "容易受傷的女人", "Coming Home"))
f = file("容易受傷的女人", "王菲")
check("in Chinese", single([f], release(A, "Coming Home", [("容易受傷的女人", 214)], {0: f}, 95, artist="王菲"), album="Coming Home")[0] == "ready")
f = file("Fragile Woman", "Faye Wong")
check("  under a name in another language: a look", single([f], release(A, "Coming Home", [("容易受傷的女人", 214)], {0: f}, 80, artist="王菲"), album="Coming Home")[0] == "look")

wishes(("Can", "Vitamin C", "Ege Bamyasi"), ("Can", "Spoon", "Ege Bamyasi"))
r = single([c], release(B, "Ege Bamyasi", EGE, {3: c}, 95, albumtype=None), release(A, "Ege Bamyasi", EGE, {3: c}, 90, albumtype="album"))
check("the album before a sampler by its name, which has no kind", r[1] and r[1]["choices"] == ["0=" + A], r)

print("Already in the library")
wishes(("Can", "Vitamin C", "Ege Bamyasi"), ("Can", "Spoon", "Ege Bamyasi"))
library(("Can", "Vitamin C"))
check("the song is here, on whatever album", single([c], release(A, "Ege Bamyasi", EGE, {3: c}, 97))[0] == "here")
r = into([c], release(A, "Ege Bamyasi", EGE, {3: c}, 97))
check("  and that album is named", r == {"album": "Cannibalism", "artist": "Can", "year": 1978, "rg": C}, r)
library(("Can", "Vitamin C (Live)"), ("Somebody", "Vitamin C"))
check("  a live one, or somebody else's, isn't it", single([c], release(A, "Ege Bamyasi", EGE, {3: c}, 97))[0] == "ready")


def lying(*tracks, **kw):
    return [{"disc": 1, "track": n, "tracktotal": kw.get("of", 7), "disctotal": 1} for n in tracks]


library(("Can", "Pinch"), a7=lying(1))
his = release(B, "Ege Bamyasi", EGE, {3: c}, 89, dups=[copy])
r = single([c], release(A, "Ege Bamyasi", EGE, {3: c}, 97, dups=[copy]), his)
check("the album is here and lacks the song: it joins it", r == ("merge", {"choices": ["0=" + A], "dup": "merge"}), r)
r = into([c], release(A, "Ege Bamyasi (40th Anniversary)", EGE, {3: c}, 97, dups=[dict(copy, year=1972)], releasegroup_id=C), his)
check("  by the name his copy goes by", r == {"album": "Ege Bamyasi", "artist": "Can", "year": 1972, "rg": C}, r)
library(("Can", "Pinch"), a7=lying(1, 2, of=2))
check("  the album is complete without it, so its release doesn't have it: a look", single([c], release(A, "Ege Bamyasi", EGE, {3: c}, 97, dups=[copy]), his)[0] == "look")
library(("Can", "Pinch"), a7=lying(1))
other = release(B, "Ege Bamyasi", [t for t in EGE if t[0] != "Vitamin C"], {}, 40)
check("  the release that copy is doesn't have the song, the deluxe one does: a look", single([c], release(A, "Ege Bamyasi", EGE, {3: c}, 97, dups=[copy]), other)[0] == "look")
check("  nobody knows what is on the copy's release: a look", single([c], release(A, "Ege Bamyasi", EGE, {3: c}, 97, dups=[copy]))[0] == "look")
check("two copies of the album: a look", single([c], release(A, "Ege Bamyasi", EGE, {3: c}, 97, dups=[copy, dict(copy, id=8)]))[0] == "look")
check("the copy has no release to go by: a look", single([c], release(A, "Ege Bamyasi", EGE, {3: c}, 97, dups=[dict(copy, mbid="")]))[0] == "look")
s = file("Spoon", length=184.0)
r = single([c, s], release(A, "Ege Bamyasi", EGE, {3: c, 6: s}, 98))
check("two songs of one album in one folder, both asked for: ready", r[0] == "ready", r)
library(("Can", "Vitamin C"), a7=lying(4))
r = single([c, s], release(A, "Ege Bamyasi", EGE, {3: c, 6: s}, 98, dups=[copy]), release(B, "Ege Bamyasi", EGE, {3: c, 6: s}, 98, dups=[copy]))
check("  one of them is here: the other one joins its album", r[0] == "merge", r)
check("  one of them is here on another album: a look", single([c, s], release(A, "Ege Bamyasi", EGE, {3: c, 6: s}, 98))[0] == "look")

library()
ns["library_songs"]()
ns["_st"]["songs"], slow = (0, None), DOCTOR.LIB.transaction


def meanwhile():        # an import ends while the songs are read
    ns["_st"]["ran"] += 1
    return slow()


DOCTOR.LIB.transaction = meanwhile
ns["library_songs"]()
DOCTOR.LIB.transaction = slow
check("songs read while an import ended are not kept: it may have brought one more", ns["_st"]["songs"] == (0, None))

print("A title written in signs (Dec 30: \"DEEP SPACE\" and Blank Banshee's \"D ☰ ☰ P $ P Λ C E\")")
drawn = {"title": "D ☰ ☰ P $ P Λ C E", "artist": "Blank Banshee", "length": 137.2, "aid": 97}
DOCTOR.LIB.songs, ns["_st"]["songs"] = [drawn, {"title": "W0RLD VISI0N", "artist": "Blank Banshee", "length": 114.0, "aid": 98}], (0, None)
plain, vision, other = file("DEEP SPACE", "Blank Banshee", 137.1), file("World Vision", "Blank Banshee", 114.0), file("Deep Space", "Blank Banshee", 150.0)
check("the song is here", single([plain], release(A, "Blank Banshee 0", EGE, {}, 55, artist="Blank Banshee"))[0] == "here")
check("  and says on which album", into([plain], release(A, "Blank Banshee 0", EGE, {}, 55, artist="Blank Banshee"))["album"] == "Cannibalism")
check("  one that is 13 seconds longer isn't", single([other], release(A, "Blank Banshee 0", EGE, {}, 55, artist="Blank Banshee"))[0] == "look")
files = [dict(f, rel=str(n)) for n, f in enumerate((plain, vision, other))]
its = ns["there"]({"files": files}, {"id": 97})
check("a copy says which of the files it has, with its own song", its == [{"rel": "0", "title": "D ☰ ☰ P $ P Λ C E", "disc": 1, "track": 3, "length": 137.2}], its)
DOCTOR.LIB.songs = [dict(drawn, title="Interlude", length=n) for n in (40.0, 95.0)]
ns["_st"]["songs"] = (0, None)
its = ns["there"]({"files": [dict(file("Interlude", "Blank Banshee", n), rel=str(n)) for n in (94.0, 60.0)]}, {"id": 97})
check("  two of one name go by their length, and a third isn't there", [(x["rel"], x["length"]) for x in its] == [("94.0", 95.0)], its)
check("  not one that went to the trash", ns["there"]({"files": [dict(files[0], gone=True)]}, {"id": 97}) == [])
library()

print("What a folder is called")
check("one song goes by its own name", ns["song_in"](looked([c], release(A, "Ege Bamyasi", EGE, {3: c}, 97))) == "Vitamin C")
check("  two songs, no lookup yet, or no title in the file: by nothing", [ns["song_in"](r) for r in (looked([c, s], release(A, "Ege Bamyasi", EGE, {3: c, 6: s}, 98)), None, looked([dict(c, title="")], release(A, "Ege Bamyasi", EGE, {3: c}, 97)))] == [None] * 3)

print("The press")
library()
wishes(("Can", "Vitamin C", "Ege Bamyasi"), ("Can", "Spoon", "Ege Bamyasi"))
good, bad = looked([c], release(A, "Ege Bamyasi", EGE, {3: c}, 97)), looked([odd], release(A, "Ege Bamyasi", EGE, {3: odd}, 95))
folders = {"a": good, "b": bad, "c": None, "d": good, "e": good}
queued = []
ns.update(entry=lambda k: {"key": k, "name": "folder " + k} if k in folders else None, lookup_of=lambda e: folders[e["key"]],
          queue=lambda job: None if job["key"] == "d" else queued.append(job) or job)
msg, started, left = ns["import_bundle"](["a", "b", "c", "d", "e", "e", "z"])
check("takes the ones that need no look, each once", started == ["a", "e"] and [j["key"] for j in queued] == ["a", "e"] and all(j["single"] and j["op"] == "import" for j in queued), queued)
check("  and says why the others stay", {x["key"]: x["why"] for x in left} == {"b": "look", "c": "waits", "d": "waits", "z": "gone"}, left)
check("  in words", msg == "Importing 2…", msg)
library(("Can", "Vitamin C"))
msg, started, left = ns["import_bundle"](["a"])
check("the song came another way since the page was drawn: nothing goes in", not started and left == [{"key": "a", "why": "here"}] and msg.startswith("Nothing"), (msg, left))
check("nothing asked for: nothing done", ns["import_bundle"]([])[1:] == ([], []))

print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)

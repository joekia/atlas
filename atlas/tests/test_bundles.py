"""Songs of one album that came in one by one become one Inbox folder, and can be taken apart again
(doctor/doctor_inbox.py: album_name, part_of, same_album, bundle_plan, bundle_pass, run_split).

  python3 tests/test_bundles.py

The Inbox is a temporary folder and the songs are empty files; what their tags say is made up here (song_tags). With
real tags and real beets it is tests/beets/inbox_bundle.sh, run by tools/nas-check.sh. Standard library only.
"""
import importlib.util
import os
import shutil
import sys
import tempfile
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TMP = tempfile.mkdtemp(prefix="atlas-bundles-test-")
R = os.path.join(TMP, "review")
os.environ.update(DOCTOR_REVIEW=R, DOCTOR_INBOX_TRASH=os.path.join(TMP, "trash"), DOCTOR_INBOX_SETTLE="45")
os.makedirs(R)


def load(name):
    spec = importlib.util.spec_from_file_location(name, os.path.join(ROOT, "doctor", name + ".py"))
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


# What the modules reach through D(), which is __main__: here, this file.
DATA_DIR, AUDIO = os.path.join(TMP, "data"), {".flac", ".mp3", ".m4a"}
fsize = os.path.getsize
sys.path.insert(0, os.path.join(ROOT, "doctor"))      # the Inbox reads a title the way the intake says
intake, inbox = load("doctor_intake"), load("doctor_inbox")
TAGS = {}
inbox.song_tags = lambda path: dict({"artist": "", "album": "", "title": "", "total": 0, "years": [], "rg": ""}, **TAGS.get(os.path.basename(path), {}))
bad = 0


def check(name, ok, detail=""):
    global bad
    bad += not ok
    print("  %s %s%s" % ("ok  " if ok else "FAIL", name, "" if ok else "  " + str(detail)))


def put(path, artist="Aphex Twin", album="Drukqs", title=None, old=100, **kw):
    """A song in the Inbox that was moved there `old` seconds ago."""
    full = os.path.join(R, path)
    os.makedirs(os.path.dirname(full), exist_ok=True)
    with open(full, "w") as f:
        f.write(path)
    stem = os.path.splitext(os.path.basename(path))[0]
    TAGS[os.path.basename(path)] = dict(artist=artist, album=album, title=stem if title is None else title, **kw)
    t = time.time() - old
    at = full
    while at != R:
        os.utime(at, (t, t))
        at = os.path.dirname(at)


def settle():
    """Nothing in the Inbox has changed for a while."""
    for r, ds, fs in os.walk(R):
        for x in ds + fs:
            os.utime(os.path.join(r, x), (time.time() - 100,) * 2)


def look():
    inbox._st["list"] = (0, None)
    return inbox.bundle_pass()


def files():
    return sorted(os.path.relpath(os.path.join(r, f), R) for r, _, fs in os.walk(R) for f in fs)


def clear():
    for n in os.listdir(R):
        p = os.path.join(R, n)
        shutil.rmtree(p) if os.path.isdir(p) else os.remove(p)
    TAGS.clear()
    if os.path.exists(inbox.book_file()):
        os.remove(inbox.book_file())


print("Which names mean the same album")
A = inbox.album_name
check("spelling, capitals and the disc aside", len({A(x) for x in ("Drukqs", "drukqs", "Drukqs (Disc 3)", "Drukqs [CD2]", "Drukqs, Disc 2", "Drukqs (2001)")}) == 1)
check("an edition is the same album", A("Blurryface") == A("Blurryface (Deluxe Edition)") == A("Blurryface [2015 Remaster]"))
check("live, instrumental and remixed ones are others",
      len({A(x) for x in ("Igor", "Igor (Instrumental)", "Igor (Live)", "Igor (Deluxe Live Edition)", "Igor (Remixes)")}) == 5)
check("a number in the name counts", A("Beat Tape 40") != A("Beat Tape 41") and A("1989") != A("") and A("13") == "13")
check("names in other letters stay names", A("互累") and A("互累") != A("Монумент"))
check("a guest isn't another artist", inbox.artist_name("Aphex Twin feat. X") == inbox.artist_name("aphex twin") and inbox.artist_name("The Beatles") == "beatles")

print("What counts as a part of an album")


def tags(n, total=0, **kw):
    return [("%02d.flac" % i, dict({"artist": "X", "album": "Y", "title": "Song %d" % i, "total": total, "years": [], "rg": ""}, **kw)) for i in range(1, n + 1)]


check("one song", inbox.part_of(tags(1)))
check("four of 34", inbox.part_of(tags(4, 34)))
check("a whole album isn't", not inbox.part_of(tags(12, 12)) and not inbox.part_of(tags(24, 12)))
check("nor many songs that don't say of how many", not inbox.part_of(tags(9)))
check("  unless they were put together here", inbox.part_of(tags(9), whole=True))
check("songs of two albums aren't", not inbox.part_of(tags(2) + tags(1, album="Z")))
check("songs without an album, or in \"Singles\", aren't", not inbox.part_of(tags(1, album="")) and not inbox.part_of(tags(1, album="Singles")))
P = lambda titles, **kw: inbox.part_of([("a.flac", dict({"artist": "Weezer", "album": "Weezer", "title": t, "total": 0, "years": [], "rg": ""}, **kw)) for t in titles])
check("two songs called Weezer by Weezer need the year", not inbox.same_album(P(["Buddy Holly"]), P(["Photograph"]))
      and not inbox.same_album(P(["Buddy Holly"], years=["1994"]), P(["Photograph"], years=["2001"]))
      and inbox.same_album(P(["Hash Pipe"], years=["2001"]), P(["Photograph"], years=["2016", "2001"])))
check("  or MusicBrainz's number", inbox.same_album(P(["Hash Pipe"], rg="g"), P(["Photograph"], rg="g"))
      and not inbox.same_album(P(["Buddy Holly"], rg="f", years=["1994"]), P(["Photograph"], rg="g", years=["1994"])))

print("The Drukqs songs of Dec 24")
put("Drukqs (2001)/Aphex Twin - Drukqs - 15 - Kesson Dalek.flac", album="drukqs", title="Kesson Dalek", total=34, years=["2001"])
put("Drukqs (2001)/Disc 3/07 - Btoum.flac", title="Btoum-Roumada")
put("Drukqs (2001)/Disc 3 (2)/12 - Petiatil.flac", title="Petiatil Cx Htdui")
put("[2001-10-22] Drukqs/09 Avril 14th.flac", total=34, title="Avril 14th", rg="87f1")
put("[2001-10-22] Drukqs/cover.jpg")
put("Whole Album/01.flac", artist="Palace", album="So Long Forever", total=1)
put("Richard D. James Album (1996)/Track 14 - Beetles.flac", album="Richard D. James Album", title="Beetles", total=15)
put("fresh/30 Nanou2.flac", title="Nanou2", old=5)
before = files()
inbox.write_json(inbox.lookup_file(inbox.key_of("[2001-10-22] Drukqs")), {"searched": {"id": "e527b82a"}})
check("they become one folder", look() == 1 and files() == sorted([
    "Aphex Twin - Drukqs/07 - Btoum.flac", "Aphex Twin - Drukqs/09 Avril 14th.flac", "Aphex Twin - Drukqs/12 - Petiatil.flac",
    "Aphex Twin - Drukqs/Aphex Twin - Drukqs - 15 - Kesson Dalek.flac", "Aphex Twin - Drukqs/cover.jpg", "fresh/30 Nanou2.flac",
    "Richard D. James Album (1996)/Track 14 - Beetles.flac", "Whole Album/01.flac"]), files())
check("  the emptied folders are gone", sorted(os.listdir(R)) == ["Aphex Twin - Drukqs", "Richard D. James Album (1996)", "Whole Album", "fresh"], os.listdir(R))
check("  a release that was pasted for one of them is looked up for them all", inbox._st["search"].get(inbox.key_of("Aphex Twin - Drukqs")) == {"id": "e527b82a"})
b = inbox.api_inbox()["items"][0]["bundle"]
check("  the Inbox says it came as two downloads with four songs", (b["downloads"], b["songs"]) == (2, 4), b)
check("a second look finds nothing to do", look() == 0)
d = inbox.api_item(inbox.key_of("Drukqs (2001)"))
check("the page of a folder that went into it answers with it, under its own key", d and d["key"] == inbox.key_of("Aphex Twin - Drukqs"), d)
put("fresh/30 Nanou2.flac", title="Nanou2")
put("again/09 Avril 14th (copy).flac", title="Avril 14th (Remastered)")
check("more songs of that album wait while their folder is still changing", look() == 0 and os.path.isdir(os.path.join(R, "fresh")), files())
settle()
check("a later song goes into the same folder; a second copy of one that is there doesn't", look() == 1
      and os.path.exists(os.path.join(R, "Aphex Twin - Drukqs", "30 Nanou2.flac")) and os.path.isdir(os.path.join(R, "again")), files())

print("Take apart")
msg = inbox.run_split({"op": "split", "key": inbox.key_of("Aphex Twin - Drukqs"), "name": "Aphex Twin - Drukqs"})
check("every song is back in the folder it came in", files() == sorted(before + ["again/09 Avril 14th (copy).flac"]), files())
check("  and it says so", msg.startswith("Taken apart: 5 songs back in 3 folders"), msg)
settle()
check("  they're left alone from then on", look() == 0 and "Aphex Twin - Drukqs" not in os.listdir(R), os.listdir(R))
check("  only once each: taking it apart again is refused", inbox.run_split({"key": "x", "name": "Aphex Twin - Drukqs"}).startswith("That "))

print("Left alone")
clear()
put("a/1.flac", title="One")
put("b/2.flac", title="Two", old=5)
check("a folder that is still changing", look() == 0)
put("b/2.flac", title="Two")
inbox._st["jobs"].append({"key": inbox.key_of("b")})
check("a folder with a job waiting", look() == 0)
inbox._st["jobs"].clear()
with inbox._st["work"]:
    check("anything while a job runs", look() == 0)
put("c/3.flac", title="Three")
os.symlink(os.path.join(R, "c", "3.flac"), os.path.join(R, "c", "link.flac"))
check("a folder with a link in it", look() == 1 and sorted(os.listdir(R)) == ["Aphex Twin - Drukqs", "c"], os.listdir(R))

print("Names that are taken, and files on their own")
clear()
put("Aphex Twin - Drukqs/01.flac", title="One")
put("x/01.flac", title="One")
TAGS["01.flac"] = dict(artist="Aphex Twin", album="Drukqs", title="")
os.remove(os.path.join(R, "x", "01.flac"))
put("x/02.flac", title="Two")
put("loose.flac", title="Three")
put("y/loose.flac", title="Three")
TAGS["loose.flac"] = dict(artist="Aphex Twin", album="Drukqs", title="Three")
check("a folder that has the name already isn't written into, and a file on its own comes along", look() == 1
      and files() == ["Aphex Twin - Drukqs (songs)/01.flac", "Aphex Twin - Drukqs (songs)/02.flac", "Aphex Twin - Drukqs (songs)/loose.flac", "y/loose.flac"], files())
inbox.run_split({"key": "k", "name": "Aphex Twin - Drukqs (songs)"})
check("  and all of it can go back", files() == ["Aphex Twin - Drukqs/01.flac", "loose.flac", "x/02.flac", "y/loose.flac"], files())
clear()
put("p/cover.jpg")
put("p/1 One.flac", title="One")
put("q/cover.jpg")
put("q/2 Two.flac", title="Two")
check("two files of one name are both kept", look() == 1 and files() == ["Aphex Twin - Drukqs/" + f for f in ("1 One.flac", "2 Two.flac", "cover (2).jpg", "cover.jpg")], files())
shutil.rmtree(os.path.join(R, "Aphex Twin - Drukqs"))
look()
check("once it has left the Inbox, that is written down", inbox.book_load()["bundles"][-1]["gone"] and not inbox.bundle_of("Aphex Twin - Drukqs"))
put("r/3 Three.flac", title="Three")
put("s/4 Four.flac", title="Four")
check("  and a later one of that name is one of its own", look() == 1 and len(inbox.book_load()["bundles"]) == 2
      and inbox.pieces_here(inbox.bundle_of("Aphex Twin - Drukqs")) == (2, 2), inbox.book_load())
inbox.BUNDLE = False
put("t/5 Five.flac", title="Five")
check("DOCTOR_BUNDLE=0 switches it off", look() == 0)

# ---- What goes back to the Inbox (restore_library_batch, run_undo), and one folder that can't be looked up
print("Back to the Inbox")
clear()
LIB_DIR, TRASH, GONE, ASKED = os.path.join(TMP, "library"), os.path.join(TMP, "trash"), set(), []
invalidate = nd_rescan_async = lambda: None


class LIB:
    @staticmethod
    def get_album(aid):
        return None if aid in GONE else object()


def made(*path):
    path = os.path.join(TMP, *path)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write("song")
    return path


batch = os.path.join(TRASH, "old copy")
for disc in ("Disc 1", "Disc 2"):
    made("library", "Album", disc, "01 - Intro.flac")
    made("trash", "old copy", "Album", disc, "01 - Intro.flac")
inbox.restore_library_batch(batch, {"label": "Album"})
check("two songs of one name from two discs both stay songs", files() == ["Album/01 - Intro (2).flac", "Album/01 - Intro.flac"], files())
clear()


def unimports(args, timeout):
    """The helper: an album that is still in the library goes into the folder that is named."""
    ASKED.append(args[1])
    if int(args[1]) in GONE:
        return {"error": "That album isn't in the beets library any more."}
    if args[1] in BUSY:
        return {"error": "The library is busy."}
    GONE.add(int(args[1]))
    made("review", os.path.basename(args[2]), args[1] + ".flac")
    return {"ok": True}


def undo(*albums):
    inbox.history_save([{"id": "h", "at": 1, "name": "Two albums", "albums": [{"albumId": a, "album": "Album %d" % a} for a in albums], "leftovers": None, "replaced": None}])
    return lambda: inbox.run_undo({"hid": "h"})


inbox.helper, BUSY = unimports, set()
GONE.add(12)
again = undo(11, 12, 13)
said = again()
check("an album of the import that was trashed since doesn't keep the others from going back", files() == ["Two albums (3)/13.flac", "Two albums/11.flac"]
      and said.startswith("Back in the Inbox: Two albums, Two albums (3). Couldn't undo Album 12:"), (said, files()))
check("  and then it is undone", again() == "That import was already undone.")
clear()
ASKED.clear()
BUSY.add("22")
again = undo(21, 22)
check("one that can't go back for now stops it", again() == "Couldn't undo Album 22: The library is busy." and files() == ["Two albums/21.flac"], files())
BUSY.clear()
check("  and the next Undo goes on from there", again() == "Back in the Inbox: Two albums, Two albums (2)." and ASKED == ["21", "22", "22"], ASKED)
check("with nothing left to put back, it says why", undo(12)() == "Couldn't undo Album 12: That album isn't in the beets library any more.")
clear()
made("review", os.fsdecode(b"caf\xe9"), "1.flac")
inbox._st["list"] = (0, None)
odd = inbox.entries()[0]
inbox.helper = lambda args, timeout: {"ok": True, "albums": [], "path": args[1]}
inbox.do_lookup(odd, None)
check("a folder whose name is no proper text can be looked up", inbox.lookup_of(odd)["result"]["path"] == odd["path"], odd)

shutil.rmtree(TMP, ignore_errors=True)
print("\n%s" % ("all fine" if not bad else "%d FAILED" % bad))
sys.exit(1 if bad else 0)

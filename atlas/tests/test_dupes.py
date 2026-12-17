"""Doctor's pick between duplicate albums (doctor/library_doctor.py: group_choice and the functions it uses).

  python3 tests/test_dupes.py

library_doctor.py needs Python 3.12 and beets, so this lifts just the pure functions out of the file by name
(tests/pyextract.py) and runs them on made-up albums. Runs on the Mac's Python 3.9, standard library only.
"""
import os
import re
import sys
import unicodedata
from collections import defaultdict

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pyextract import lift  # noqa: E402

ns = lift(os.path.join(ROOT, "doctor", "library_doctor.py"),
          ["norm", "has_suffix", "fill_ins", "keep_score", "edition_score", "title_scripts", "song_keys", "has_song",
           "songs_lacking",
           "pick_keep", "group_choice"],
          {"re": re, "unicodedata": unicodedata, "defaultdict": defaultdict, "os": os})
group_choice = ns["group_choice"]

PASSED, FAILED = [], []


def check(name, cond, detail=""):
    (PASSED if cond else FAILED).append(name)
    print("  %s %s%s" % ("ok  " if cond else "FAIL", name, "" if cond else "  " + str(detail)))


def album(aid, songs, total=None, bits=16, rate=44100, release="", folder=None, absent=()):
    """songs: list of (title, recording id or "") or (title, recording id, seconds). Returns (summary, items)."""
    its = []
    for n, (title, rid, *secs) in enumerate(songs, 1):
        its.append({"id": aid * 100 + n, "album_id": aid, "title": title, "mb_trackid": rid, "track": n, "disc": 1,
                    "length": secs[0] if secs else 200.0 + n,
                    "exists": n not in absent, "mb_releasetrackid": (release + "-%d" % n) if release else ""})
    total = total or len(songs)
    missing = [str(n) for n in range(1, total + 1) if n > len(songs)]
    s = {"id": aid, "tracks": len(its), "absent": len(absent), "missing_tracks": missing, "missing_discs": 0,
         "lossless": True, "bitdepth": bits, "samplerate": rate, "folder": folder or "(2022) Album %d" % aid,
         "size": len(its) * bits, "mb_albumid": release, "expected": total}
    return s, its


def run(*albums):
    members = [a[0] for a in albums]
    by_album = {a[0]["id"]: a[1] for a in albums}
    return group_choice(members, by_album)


print("Different editions (Music for Menus): no shared recordings")
mfm_long = album(113, [("Boot", "b1"), ("Home", "h-long"), ("Menu ¹", "m1"), ("Menu ²", "m2"), ("Menu ³", "m3"),
                       ("Menu ⁴", "m4"), ("Menu ⁵", "m5"), ("Menu ⁶", "m6"), ("Menu ⁷", "m7"), ("Menu ⁸", "m8"),
                       ("Settings", "s-long"), ("Update", "u1")], total=15, bits=24, rate=48000, release="r113")
mfm_short = album(280, [("Home", "h-short"), ("Menu II", "x2"), ("Menu III", "x3"), ("Menu IV", "x4"),
                        ("Data", "d1"), ("Settings", "s-short")], release="r280", folder="(2022) Music for Menus [280]")
g = run(mfm_long, mfm_short)
check("keeps the 12-song 24-bit copy, not the complete 6-song one", g["keep"] == 113, g["keep"])
check("same titles with different recordings don't count as the same song",
      g["lost"] == ["Home", "Menu II", "Menu III", "Menu IV", "Data", "Settings"], g["lost"])
check("the pick would lose songs, so Apply all leaves it alone", bool(g["lost"]))
check("the short copy lacks all 12 of the long one's songs", len(g["lack"][280]) == 12, g["lack"][280])
check("nothing to merge across editions", g["fill"] == [], g["fill"])

print("Deluxe has every song of the standard edition")
std = album(1, [("Song %d" % n, "rec%d" % n) for n in range(1, 11)], release="std")
dlx = album(2, [("Song %d" % n, "rec%d" % n) for n in range(1, 14)], total=14, release="dlx")
g = run(std, dlx)
check("keeps the deluxe even though it's incomplete and the standard is complete", g["keep"] == 2, g["keep"])
check("nothing would be lost", g["lost"] == [], g["lost"])
check("the standard lacks the 3 bonus songs", g["lack"][1] == ["Song 11", "Song 12", "Song 13"], g["lack"][1])

print("Same songs, different quality")
cd = album(3, [("A", "ra"), ("B", "rb")], release="r")
hi = album(4, [("A", "ra"), ("B", "rb")], bits=24, rate=96000, release="r")
g = run(cd, hi)
check("keeps the hi-res copy", g["keep"] == 4, g["keep"])
check("nothing lost either way", g["lost"] == [] and g["lack"] == {3: [], 4: []}, g)

print("No recording ids: titles decide")
a = album(5, [("One", ""), ("Two", ""), ("Three", "")], total=4)
b = album(6, [("One", ""), ("Two (Remastered)", "")])
g = run(a, b)
check("keeps the copy that has the other's titles", g["keep"] == 5, g["keep"])
check("a bracketed suffix doesn't make it a different song", g["lost"] == [], g["lost"])

print("One side has ids, the other doesn't")
a = album(7, [("One", "r1"), ("Two", "r2"), ("Three", "r3")])
b = album(8, [("One", ""), ("Two", ""), ("Three", ""), ("Four", "")], total=4)
g = run(a, b)
check("titles match across ids and no ids; keeps the copy with Four", g["keep"] == 8 and g["lost"] == [], g)

print("Same release, different gaps: a merge saves everything")
a = album(9, [("T%d" % n, "r%d" % n) for n in range(1, 7)], total=10, release="same")
b = album(10, [("T%d" % n, "r%d" % n) for n in range(1, 7)], total=10, release="same")
b[1][5].update(track=7, title="T7", mb_trackid="r7", mb_releasetrackid="same-7")  # b has 1-5 and 7; a has 1-6
g = run(a, b)
check("neither has the other's songs whole, but the merge fills the gap", len(g["fill"]) == 1 and g["lost"] == [], g)

print("Missing files don't count")
a = album(11, [("A", "ra"), ("B", "rb"), ("C", "rc")], absent=(3,))
b = album(12, [("A", "ra"), ("B", "rb"), ("C", "rc")])
g = run(a, b)
check("keeps the copy whose files are all there", g["keep"] == 12, g["keep"])
check("the other copy lacks C (its file is gone)", g["lack"][11] == ["C"], g["lack"])

print("Three copies")
a = album(13, [("A", "ra"), ("B", "rb")])
b = album(14, [("A", "ra"), ("B", "rb"), ("C", "rc")], total=3)
c = album(15, [("D", "rd")])
g = run(a, b, c)
check("keeps the copy that has another copy's songs whole", g["keep"] == 14, g["keep"])
check("the song only the third copy has is reported once", g["lost"] == ["D"], g["lost"])

print("The same album with its titles in two alphabets (Монумент / Monument)")
cyr = album(353, [("Утонуть", "r1", 344.0), ("Обречен", "r2", 249.0), ("Звезды", "z-cyr", 226.0)], bits=24, rate=96000,
            release="cyr", folder="(2020) Монумент")
lat = album(360, [("Utonut’", "r1", 344.0), ("Obrechen", "r2", 249.0), ("Zvezdy", "z-lat", 226.0)], bits=24, rate=96000,
            release="lat", folder="(2020) Monument")
g = run(cyr, lat)
check("a track with its own recording id, the same number and length, is the same song",
      g["lack"] == {353: [], 360: []} and g["lost"] == [], g)
check("nothing to merge, and the pick is safe for Do all", g["fill"] == [] and g["keep"] == 353, g)
lat2 = album(360, [("Utonut’", "r1", 344.0), ("Obrechen", "r2", 249.0), ("Zvezdy", "z-lat", 231.5)], release="lat")
g = run(cyr, lat2)
check("a different length is a different song", g["lack"] == {353: ["Zvezdy"], 360: ["Звезды"]} and bool(g["lost"]), g)
lat3 = album(360, [("Utonut’", "r1", 344.0), ("Zvezdy", "z-lat", 226.0), ("Obrechen", "r2", 249.0)], release="lat")
g = run(cyr, lat3)
check("a different track number is a different song", g["lack"][353] == ["Zvezdy"] and bool(g["lost"]), g)
noid = album(360, [("Utonut’", "", 344.2), ("Obrechen", "", 249.0), ("Zvezdy", "", 226.4)], release="")
g = run(cyr, noid)
check("the same with no recording ids on one side", g["lack"] == {353: [], 360: []} and g["lost"] == [], g)
clean = album(21, [("Intro", "i1", 60.0), ("Loud", "l-clean", 200.0)], release="clean")
dirty = album(22, [("Intro", "i1", 60.0), ("Loud", "l-explicit", 200.0)], release="explicit")
g = run(clean, dirty)
check("the same alphabet stays as it was: two recordings of one title are two songs (clean and explicit)",
      g["lack"] == {21: ["Loud"], 22: ["Loud"]} and g["lost"] == ["Loud"], g)
mixed = album(360, [("Utonut’", "r1", 344.0), ("Obrechen", "r2", 249.0), ("DJ Звезды", "z-mix", 226.0)], release="mix")
g = run(cyr, mixed)
check("titles that share an alphabet are compared the old way", bool(g["lost"]), g)
nolen = album(360, [("Utonut’", "r1", 0), ("Obrechen", "r2", 0), ("Zvezdy", "z-lat", 0)], release="lat")
cyr0 = album(353, [("Утонуть", "r1", 0), ("Обречен", "r2", 0), ("Звезды", "z-cyr", 0)], release="cyr")
g = run(cyr0, nolen)
check("no lengths, no match", bool(g["lost"]), g)

print("Merging a folder from the Inbox into an album you have")
same_title = lift(os.path.join(ROOT, "doctor", "atlas_beets.py"), ["same_title"], {"re": re, "unicodedata": unicodedata})["same_title"]
check("the same title, whatever the case, punctuation or bracketed note",
      same_title("Sweater Weather", "sweater weather") and same_title("Flawless", "Flawless.")
      and same_title("Song (Remastered 2011)", "Song") and same_title("Don’t Stop", "Dont Stop [feat. X]"))
check("another title, an empty one, or one in another alphabet isn't the same",
      not same_title("Something Else", "Song 4") and not same_title("", "") and not same_title(None, "Song")
      and not same_title("Звезды", "Zvezdy"))
read = lambda *parts: open(os.path.join(ROOT, *parts), encoding="utf-8").read()
inbox_py, helper_py, inbox_js = read("doctor", "doctor_inbox.py"), read("doctor", "atlas_beets.py"), read("app", "js", "inbox.js")
check("the copies you have are asked for on every read of a lookup, and only by Doctor",
      inbox_py.count("have_already(") == 3 and "def duplicates(" not in helper_py and "asisDups" not in helper_py)
check("a merge passes --same-titles and never beets' own merge", 'args += ["--same-titles"]' in inbox_py
      and "MERGE" not in helper_py and '"merge"' not in helper_py)
check("a merged import has no Undo", 'not r.get("merged")' in inbox_py)
check("the page merges by default when the folder is a part of the album you have",
      "a.files.length < Math.max(...dups.map((d) => d.tracks || 0)) ? 'merge' : 'replace'" in inbox_js
      and inbox_js.count("dupDefault(") == 2 and "|| 'replace'" not in inbox_js)

print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)

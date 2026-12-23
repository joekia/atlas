"""Which albums the Inbox calls copies of the one coming in, and what Replace may put in the trash
(doctor/doctor_inbox.py: other_album, match_facts, unasked).

  python3 tests/test_inbox_copies.py

Lifts the pure functions out of the file by name (tests/pyextract.py). The whole way through, with real beets, is
tests/beets/inbox_twins.sh, run by tools/nas-check.sh. Standard library only, Python 3.9 compatible.
"""
import os
import re
import sys
import unicodedata

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pyextract import lift  # noqa: E402

ns = lift(os.path.join(ROOT, "doctor", "doctor_inbox.py"), ["other_album", "match_facts", "_tnorm", "unasked"],
          {"re": re, "unicodedata": unicodedata})
other, unasked = ns["other_album"], ns["unasked"]
bad = 0


def check(name, ok, detail=""):
    global bad
    bad += not ok
    print("  %s %s%s" % ("ok  " if ok else "FAIL", name, "" if ok else "  " + str(detail)))


BLUE = ["My Name Is Jonas", "No One Else", "The World Has Turned and Left Me Here", "Buddy Holly", "Undone",
        "Surf Wax America", "Say It Ain\u2019t So", "In the Garage", "Holiday", "Only in Dreams"]
GREEN = ["Don\u2019t Let Go", "Photograph", "Hash Pipe", "Island in the Sun", "Crab", "Knock\u2010Down Drag\u2010Out",
         "Smile", "Simple Pages", "Glorious Day", "O Girlfriend"]


def al(titles, year=None, rg=None, rid=None):
    return {"id": rid, "rg": rg, "year": year, "titles": titles}


def both(a, b):
    """The answer has to be the same whichever of the two is asked about."""
    assert other(a, b) == other(b, a)
    return other(a, b)


print("MusicBrainz knows both")
check("Weezer 1994 and 2001: other albums", both(al(BLUE, 1994, "g-blue"), al(GREEN, 2001, "g-green")))
check("one song of the 2001 album is still that album", not both(al(GREEN, 2001, "g-green"), al(GREEN[3:4], 2001, "g-green")))
check("a deluxe edition, another year: the same album", not both(al(BLUE, 1994, "g-blue"), al(BLUE + ["Mykel and Carli"], 2004, "g-blue")))
check("an ID in capitals is the same ID", not both(al(BLUE, 1994, "AB"), al(BLUE, 1994, "ab")))
check("the same release is a copy whatever else differs", not both(al(BLUE, 1994, "x", "r1"), al(GREEN, 2001, "y", "r1")))
print("MusicBrainz knows one of them, or neither")
check("another year and other songs: other albums", both(al(BLUE, 1994, "g-blue"), al(GREEN, 2001)))
check("  one song is enough to tell", both(al(BLUE, 1994), al(GREEN[3:4], 2001)))
check("a reissue: another year, the same songs", not both(al(BLUE, 1994), al([t + " (Remastered)" for t in BLUE], 2016)))
check("part of a reissue", not both(al(BLUE, 1994), al(BLUE[2:4], 2016)))
check("the same year and other songs: not sure, so a copy", not both(al(BLUE, 1994), al(GREEN, 1994)))
check("no year on one side: not sure", not both(al(BLUE, 1994), al(GREEN)) and not both(al(BLUE, 1994), al(GREEN, 0)))
check("no titles on one side: not sure", not both(al(BLUE, 1994), al(["", None], 2001)))
check("one song in common out of ten: other albums", both(al(BLUE, 1994), al(GREEN[:9] + ["Holiday"], 2001)))
check("half the songs in common: not sure, so a copy", not both(al(BLUE, 1994), al(GREEN[:5] + BLUE[:5], 2001)))
f = ns["match_facts"]({"info": {"id": "r", "releasegroup_id": "g", "year": 2016, "original_year": 1994, "artist": "A", "album": "B"},
                       "rows": [{"track": {"title": "One"}, "file": None}, {"track": {"title": "Two"}}]})
check("a match goes by its original year and all of its songs, not only the ones in the folder",
      f["year"] == 1994 and f["titles"] == ["One", "Two"], f)

print("Replace")
one = {"id": 413, "albumartist": "Weezer", "album": "Weezer", "year": 2001, "tracks": 1}
ten = {"id": 139, "albumartist": "Weezer", "album": "Weezer", "year": 1994, "tracks": 10}
check("nothing to replace, or one album: goes ahead", unasked({}, None) is None and unasked({"0": [one]}, None) is None)
m = unasked({"0": [one], "1": [ten]}, None) or ""
check("two, and nobody was asked: named with year and songs, refused", m.startswith("Error: nothing was replaced")
      and "Weezer \u2013 Weezer (2001, 1 song)" in m and "Weezer \u2013 Weezer (1994, 10 songs)" in m, m)
check("two, both agreed to: goes ahead", unasked({"0": [one, ten]}, ["413", "139"]) is None)
check("two, one agreed to: refused", unasked({"0": [one, ten]}, ["413"]) is not None)
check("one, but not the one that was shown: refused", "1994, 10 songs" in (unasked({"0": [ten]}, ["413"]) or ""))
check("the same album under two of the folder's albums counts once", unasked({"0": [one], "1": [one]}, None) is None)
print("\nall passed" if not bad else "\n%d failed" % bad)
sys.exit(1 if bad else 0)

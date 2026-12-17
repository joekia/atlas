"""Atlas's English names reach Doctor (doctor/library_doctor.py: api_tracks, album_english).

  python3 tests/test_english_api.py

The app sends the songs' English names as an object, {beets item id: name}, inside the JSON body. Doctor's API turns
every other field into text and drops objects, so Doctor 2.16 never saw the songs (only the album's name). 2.16.1
hands the object to album_english on its own. Here: the body the app sends, through api_tracks into album_english,
with a fake beets helper that records what it was asked. Standard library only.
"""
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pyextract import lift  # noqa: E402

DOC = os.path.join(ROOT, "doctor", "library_doctor.py")
ASKED = []


class FakeLib:
    def get_album(self, aid):
        return object() if aid == 32 else None


class FakeInbox:
    @staticmethod
    def helper(args, timeout):
        ASKED.append(args)
        tracks = {a.split("=", 2)[1]: a.split("=", 2)[2] for a in args if a.startswith("--track=")}
        if any(k not in ("101", "102") for k in tracks):
            bad = next(k for k in tracks if k not in ("101", "102"))
            return {"ok": False, "error": "Song %s isn't on this album." % bad}
        eng = next((a.split("=", 1)[1] for a in args if a.startswith("--english=")), "The Servile")
        after = {"english": eng, "tracks": dict({"101": "", "102": "Grisly Me"}, **tracks)}
        return {"ok": True, "changed": bool(tracks) or eng != "The Servile", "after": after}


ns = {"LIB": FakeLib(), "inbox": FakeInbox, "nd_rescan_async": lambda: None, "atlas_rebuild": lambda: None}
lift(DOC, ["api_tracks", "album_english"], ns)
api_tracks, album_english = ns["api_tracks"], ns["album_english"]

PASSED, FAILED = [], []


def check(name, cond, detail=""):
    (PASSED if cond else FAILED).append(name)
    print("  %s %s%s" % ("ok  " if cond else "FAIL", name, "" if cond else "  " + str(detail)))


print("What the app sends")
body = {"token": "x", "op": "album_english", "aid": 32, "tracks": {"101": "Intro (song)", "102": ""}}
t = api_tracks(body["tracks"])
check("the songs come through as {id: name}", t == {"101": "Intro (song)", "102": ""}, t)
check("no songs: None", api_tracks(None) is None and api_tracks({}) is None and api_tracks("101=x") is None)
check("a null name means take it off", api_tracks({"101": None}) == {"101": ""})
msg, after = album_english(32, None, t)
check("Doctor asks beets for both songs", ASKED[-1] == ["english", "32", "--track=101=Intro (song)", "--track=102="], ASKED[-1])
check("and says it saved them", msg.startswith("English names saved.") and after["tracks"] == {"t101": "Intro (song)", "t102": ""}, (msg, after))
msg, _ = album_english(32, None, api_tracks({"999": "x"}))
check("a song from another album is refused by name", msg == "Couldn't save the English names: Song 999 isn't on this album.", msg)
msg, _ = album_english(32, None, api_tracks({"t5x": "x"}))
check("a key that isn't a song id is refused", msg.startswith("Couldn't save the English names:"), msg)
msg, _ = album_english(32, "The Servile", None)
check("album name only, unchanged: nothing to change", msg == "Nothing to change.", msg)

print("Doctor's API hands the object over")
src = open(DOC, encoding="utf-8").read()
check("the album_english branch reads tracks from the JSON body",
      re.search(r'album_english\(int\(f\.get\("aid"\) or 0\), f\.get\("english"\), api_tracks\(body\.get\("tracks"\)\)\)', src) is not None)
api = src[src.index("    def api_post(self):"):src.index("    def do_POST(self):")]
check("the artist_english branch (2.17) hands Atlas the name back as 'artist'",
      re.search(r'msg, after = artist_english\(f\.get\("name"\), f\.get\("mbid"\), f\.get\("english"\)\)\n\s+extra = \{"artist": after\}', api) is not None)
fn = src[src.index("def artist_english("):src.index("def atlas_rebuild(")]
check("a missing English name is refused, never read as 'take it off'", "if english is None:" in fn and "Couldn't" in fn)
check("the artist's name goes after --, so a name starting with a dash is a name", '+ ["--", name]' in fn)

print()
print("%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)

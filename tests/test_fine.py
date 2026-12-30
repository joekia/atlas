"""Doctor's "It's fine" for a whole album and its Undo (doctor/library_doctor.py: album_fine, unignore, report_set).

  python3 tests/test_fine.py

"It's fine" used to leave your own report open, so the album came straight back, and the clean copy you'd asked
for stayed on the wishlist with deepcrate still looking. Runs on the Mac's Python 3.9, standard library only.
"""
import json
import os
import shutil
import sys
import tempfile
import threading
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "doctor"))
from pyextract import lift  # noqa: E402
import doctor_inbox as inbox  # noqa: E402

TMP = tempfile.mkdtemp(prefix="doctor-fine-test-")
IGNORE, ATLAS, ASKED = set(), {}, []
HEALTH = {"files": {"a": 1, "b": 1}, "albums": {"5": [["decode", "words", [1, 2]], ["cover", "words", []]], "6": [["short", "words", [1]]], "7": [["decode", "words", [9]]]}}
ns = lift(os.path.join(ROOT, "doctor", "library_doctor.py"),
          ["backlog", "backlog_save", "backlog_entry", "report_set", "album_fine", "unignore", "files_are_fine", "mark_files_fine"],
          {"os": os, "json": json, "time": time, "threading": threading, "inbox": inbox,
           "health": lambda: HEALTH, "health_save": lambda: None, "_health": {"lock": threading.Lock()}, "file_finding": lambda kind, ids: [kind, "words", ids],
           "DATA_DIR": TMP, "BACKLOG_FILE": os.path.join(TMP, "backlog.json"), "_bl_lock": threading.Lock(),
           "load_ignore": lambda: set(IGNORE), "save_ignore": lambda keys: (IGNORE.clear(), IGNORE.update(keys)),
           "api_health": lambda: ({}, None, {}), "rel": lambda p: p, "fine_key": lambda path, st: "file:" + path,
           # Atlas's wishlist: True = there was a clean copy and it's gone now, False = there wasn't, None = no answer
           "atlas_unwant": lambda aid: ATLAS.pop(aid, False), "want_clean": lambda aid, r: ASKED.append(aid)})
album_fine, unignore, backlog = ns["album_fine"], ns["unignore"], ns["backlog"]

PASSED, FAILED = [], []


def check(name, cond, detail=""):
    (PASSED if cond else FAILED).append(name)
    print("  %s %s%s" % ("ok  " if cond else "FAIL", name, "" if cond else "  " + str(detail)))


def report(rid, aid, status="open"):
    return {"id": rid, "aid": aid, "album": "Album %d" % aid, "artist": "Artist", "kinds": ["decode"], "note": "",
            "created": 1, "from": "doctor", "status": status}


ns["backlog_save"]({"items": [report(10, 36), report(7, 101), report(3, 57, "fixed")], "next": 11})
R = {"items": {}, "incomplete": [{"id": 101}], "dupes": []}

print("Kid A: only your report, and a clean copy on the wishlist")
ATLAS[36] = True
msg, keys = album_fine(36, R)
rep = next(e for e in backlog()["items"] if e["id"] == 10)
check("the report closes, so the album doesn't come back", rep["status"] == "fixed" and rep.get("fine"), rep)
check("the clean copy comes off the wishlist", keys == ["report:10", "want:36"], keys)
check("the message says deepcrate stops", "deepcrate stops" in msg, msg)
check("report and wishlist keys stay out of the ignore list", not IGNORE, IGNORE)

print("Undo puts it all back")
out = unignore(keys)
rep = next(e for e in backlog()["items"] if e["id"] == 10)
check("the report is open again", rep["status"] == "open" and not rep.get("fine") and rep.get("fixed") is None, rep)
check("the clean copy is asked for again", ASKED == [36], ASKED)
check("says how many things came back", out == "Put back 2 things to fix.", out)

print("Whales: missing a song, your report, and a clean copy")
ATLAS[101] = True
msg, keys = album_fine(101, R)
check("missing song ignored, report closed, clean copy off", keys == ["inc:101", "report:7", "want:101"], keys)
check("only the missing-song key goes into the ignore list", IGNORE == {"inc:101"}, IGNORE)

print("Edge cases")
msg, keys = album_fine(57, R)
check("nothing flagged and nothing wanted: nothing to mark", keys == [] and msg.startswith("Nothing left"), (msg, keys))
ATLAS[36] = None
msg, keys = album_fine(36, R)
check("Atlas not answering: still marks it, and says to check the wishlist", keys == ["report:10"] and "Atlas didn't answer" in msg,
      (msg, keys))
check("a fine report shows in the fixed list", next(e for e in backlog()["items"] if e["id"] == 10)["status"] == "fixed")

print("One file")
IGNORE.clear()
said = ns["mark_files_fine"](["1", "3"], {"items": {1: {"id": 1, "path": "a"}, 3: {"id": 3, "path": "never checked"}}})
check("it comes off every album's list, and what is left stays", HEALTH["albums"] == {"5": [["decode", "words", [2]], ["cover", "words", []]], "7": [["decode", "words", [9]]]}, HEALTH)
check("  and it is remembered", IGNORE == {"file:a"} and said.startswith("Marked 1 file as fine."), (IGNORE, said))

shutil.rmtree(TMP, ignore_errors=True)
print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)

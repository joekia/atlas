"""Readable names for AudioMuse's mood playlists (doctor/library_doctor.py: mood_friendly, mood_plan, mood_tick).

  python3 tests/test_moodlists.py

AudioMuse names its clustering playlists like "Electronic_Pop_Indie_Medium_Relaxed_Danceable_automatic", and each run
deletes every playlist ending in "_automatic" before it makes the new set. Doctor 2.14 renames each set to readable
names and, when AudioMuse makes a fresh set, deletes the old one itself. 2.15: while AudioMuse clusters (Atlas can
tell), the mixes get their AudioMuse names back so AudioMuse's own cleanup replaces them. Here a fake Navidrome and a fake AudioMuse
run go through first adoption, refreshes, a playlist you renamed yourself, stray playlists and failures. Standard
library only.
"""
import calendar
import json
import os
import re
import shutil
import sys
import tempfile
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "doctor"))
from pyextract import lift  # noqa: E402
import doctor_inbox as inbox  # noqa: E402

TMP = tempfile.mkdtemp(prefix="doctor-moods-test-")
NAV = {}            # the fake Navidrome: id -> {"name", "created", "owner", "comment"}
FAIL = {"update": set(), "delete": set()}
CALLS = []
SEQ = [100]
RUN = [False]       # what Atlas says about AudioMuse: clustering (True), not (False), can't tell (None)


def subsonic(method, **q):
    CALLS.append((method, q))
    if method == "getPlaylists":
        return {"playlists": {"playlist": [dict(p, id=k) for k, p in NAV.items()]}}
    if method == "updatePlaylist":
        if q["playlistId"] in FAIL["update"]:
            raise RuntimeError("Navidrome said no")
        NAV[q["playlistId"]].update(name=q["name"], comment=q.get("comment"))
        return {}
    if method == "deletePlaylist":
        if q["id"] in FAIL["delete"]:
            raise RuntimeError("Navidrome said no")
        del NAV[q["id"]]
        return {}
    raise AssertionError(method)


ns = lift(os.path.join(ROOT, "doctor", "library_doctor.py"), ["mood_friendly", "mood_when", "mood_plan", "mood_tick"],
          {"os": os, "re": re, "json": json, "time": time, "calendar": calendar, "subsonic": subsonic, "ND_USER": "joey",
           "MOOD_FILE": os.path.join(TMP, "moodlists.json"), "MOOD_AUTO": re.compile(r"_automatic(?: \((\d+)\))?$"),
           "MOOD_TEMPO": ("Slow", "Medium", "Fast"), "MOOD_FEEL": ("Danceable", "Aggressive", "Happy", "Party", "Relaxed", "Sad"),
           "MOOD_NOTE": "AudioMuse mood mix.", "mood_running": lambda: RUN[0], "_mood": {}, "inbox": inbox})
# keep the test's output to the checks
ns["print"] = lambda *a, **k: None
friendly, tick = ns["mood_friendly"], ns["mood_tick"]

PASSED, FAILED = [], []


def check(name, cond, detail=""):
    (PASSED if cond else FAILED).append(name)
    print("  %s %s%s" % ("ok  " if cond else "FAIL", name, "" if cond else "  " + str(detail)))


def iso(t):
    return time.strftime("%Y-%m-%dT%H:%M:%S", time.gmtime(t)) + ".51551708Z"


def add(name, t, owner="joey"):
    SEQ[0] += 1
    NAV[str(SEQ[0])] = {"name": name, "created": iso(t), "owner": owner, "comment": ""}
    return str(SEQ[0])


def audiomuse_run(names, t):
    """What AudioMuse's clustering does at the end of a run: delete every '_automatic' playlist, make the new set."""
    for k in [k for k, p in NAV.items() if p["name"].endswith("_automatic") and p["owner"] == "joey"]:
        del NAV[k]
    return [add(n, t + i * 0.01) for i, n in enumerate(names)]


def names():
    return sorted(p["name"] for p in NAV.values())


TODAY = ["Electronic_Rock_Indie_Medium_Danceable_Relaxed_automatic", "Electronic_Pop_Indie_Medium_Relaxed_Danceable_automatic",
         "Indie_Rock_Alternative_Medium_Happy_Party_automatic", "Rock_Alternative_Indie_Medium_Aggressive_Party_1_automatic",
         "Electronic_Rock_Pop_Medium_Relaxed_Happy_automatic", "Indie_Rock_Alternative_Medium_Sad_Happy_automatic",
         "Electronic_Rock_Indie_Medium_Relaxed_Sad_automatic", "Rock_Indie_Alternative_Medium_Aggressive_Happy_automatic",
         "Rock_Indie_Alternative_Medium_Party_Happy_automatic", "Indie_Electronic_Rock_Medium_Party_Danceable_automatic"]
WANT = ["Danceable & Relaxed · Electronic, Rock", "Relaxed & Danceable · Electronic, Pop", "Happy & Party · Indie, Rock",
        "Aggressive & Party · Rock, Alternative", "Relaxed & Happy · Electronic, Rock", "Sad & Happy · Indie, Rock",
        "Relaxed & Sad · Electronic, Rock", "Aggressive & Happy · Rock, Indie", "Party & Happy · Rock, Indie",
        "Party & Danceable · Indie, Electronic"]

print("Names")
check("today's ten AudioMuse names read as moods and genres", [friendly(n) for n in TODAY] == WANT, [friendly(n) for n in TODAY])
check("a slow or fast tempo leads", friendly("Rock_Pop_Indie_Slow_Relaxed_Sad_automatic") == "Slow, Relaxed & Sad · Rock, Pop")
check("tempo alone", friendly("Rock_Pop_Fast_automatic") == "Fast · Rock, Pop")
check("decades keep a small s", friendly("80S_Rock_Medium_Happy_automatic") == "Happy · 80s, Rock")
check("Mixed", friendly("Mixed_Medium_automatic") == "Mixed")
check("a split cluster keeps its part number", friendly("Rock_Pop_Medium_Happy_automatic (2)") == "Happy · Rock, Pop (2)")
check("an AI name (AudioMuse with a naming model) stays as it is", friendly("Late Night Drive_automatic") == "Late Night Drive")
check("anything else isn't AudioMuse's", friendly("Workout") is None and friendly("automatic") is None and friendly("") is None)

print("First time: adopt today's set")
T0 = calendar.timegm((2026, 12, 7, 12, 52, 50, 0, 0, 0))
mine = [add("Favorites", T0 - 86400), add("Workout", T0 - 86400 * 8)]
others = add("Somebody_Medium_Happy_automatic", T0, owner="guest")
first = audiomuse_run(TODAY, T0)
tick()
check("each one has its readable name", sorted(NAV[k]["name"] for k in first) == sorted(WANT), sorted(NAV[k]["name"] for k in first))
check("and a note saying what it is", all(NAV[k]["comment"] == "AudioMuse mood mix." for k in first))
check("your own playlists are untouched", [NAV[k]["name"] for k in mine] == ["Favorites", "Workout"])
check("another user's playlist is untouched", NAV[others]["name"] == "Somebody_Medium_Happy_automatic")
state = json.load(open(ns["MOOD_FILE"]))
check("moodlists.json remembers each AudioMuse name", {state["managed"][k]["original"] for k in first} == set(TODAY))
CALLS.clear()
tick()
check("a second look changes nothing", [c[0] for c in CALLS] == ["getPlaylists"], CALLS)

print("AudioMuse refreshes")
second = audiomuse_run(TODAY[:8] + ["Jazz_Soul_Slow_Relaxed_automatic", "Metal_Rock_Fast_Aggressive_automatic"], T0 + 86400)
check("AudioMuse's own cleanup left the renamed set alone (the reason Doctor deletes it)", all(k in NAV for k in first))
tick()
check("the old set is gone", not any(k in NAV for k in first), [NAV[k]["name"] for k in first if k in NAV])
check("the new set has readable names, no '2' on the ones that came back",
      sorted(NAV[k]["name"] for k in second) == sorted(WANT[:8] + ["Slow & Relaxed · Jazz, Soul", "Fast & Aggressive · Metal, Rock"]),
      sorted(NAV[k]["name"] for k in second))
check("your playlists are still there", [NAV[k]["name"] for k in mine] == ["Favorites", "Workout"])

print("A mix you rename yourself is yours")
keep = second[0]
NAV[keep]["name"] = "Sunday cleaning"
tick()
third = audiomuse_run(TODAY, T0 + 2 * 86400)
tick()
check("it survives the next refresh", NAV.get(keep, {}).get("name") == "Sunday cleaning")
check("and the rest were replaced", not any(k in NAV for k in second[1:]) and sorted(NAV[k]["name"] for k in third) == sorted(WANT))

print("Something that isn't a clustering run")
stray = add("Road Trip_automatic", T0 + 3 * 86400)
tick()
check("one stray '_automatic' playlist gets a readable name", NAV[stray]["name"] == "Road Trip")
check("but doesn't count as a fresh set: the current mixes stay", all(k in NAV for k in third))

print("Two mixes with the same readable name")
dup = audiomuse_run(["Rock_Indie_Medium_Happy_automatic", "Rock_Indie_Medium_Happy_1_automatic", "Pop_Medium_Sad_automatic"], T0 + 4 * 86400)
tick()
check("the second one gets a 2", sorted(NAV[k]["name"] for k in dup) == ["Happy · Rock, Indie", "Happy · Rock, Indie 2", "Sad · Pop"],
      sorted(NAV[k]["name"] for k in dup))
check("the old mixes and the stray were replaced", not any(k in NAV for k in third + [stray]))

print("When Navidrome refuses")
fifth = audiomuse_run(TODAY[:3], T0 + 5 * 86400)
FAIL["update"].add(fifth[0])
FAIL["delete"].add(dup[0])
tick()
check("a refused rename keeps its AudioMuse name for now", NAV[fifth[0]]["name"] == TODAY[0])
check("a refused delete leaves that one for now", dup[0] in NAV and not any(k in NAV for k in dup[1:]))
FAIL["update"].clear()
FAIL["delete"].clear()
tick()
check("next time: renamed", NAV[fifth[0]]["name"] == WANT[0])
check("next time: deleted", dup[0] not in NAV)
check("in the end: your two, the guest's, the one you renamed, and the newest three",
      names() == sorted(["Favorites", "Workout", "Somebody_Medium_Happy_automatic", "Sunday cleaning"] + WANT[:3]), names())

print("While AudioMuse clusters (Atlas can tell, 2.15)")
cur = sorted(k for k, p in NAV.items() if p["name"] in WANT[:3])
RUN[0] = True
tick()
check("the mixes get their AudioMuse names back", sorted(NAV[k]["name"] for k in cur) == sorted(TODAY[:3]), [NAV[k]["name"] for k in cur])
check("nothing else is touched", NAV[keep]["name"] == "Sunday cleaning" and [NAV[k]["name"] for k in mine] == ["Favorites", "Workout"])
CALLS.clear()
tick()
check("and it doesn't do that twice", [c[0] for c in CALLS] == ["getPlaylists"], CALLS)
sixth = audiomuse_run(TODAY[3:7], T0 + 6 * 86400)
check("AudioMuse's own cleanup deleted them", not any(k in NAV for k in cur))
tick()
check("the new set waits while the run is still going", sorted(NAV[k]["name"] for k in sixth) == sorted(TODAY[3:7]))
RUN[0] = False
CALLS.clear()
tick()
check("when it ends, the new set gets readable names", sorted(NAV[k]["name"] for k in sixth) == sorted(WANT[3:7]), sorted(NAV[k]["name"] for k in sixth))
check("and Doctor had nothing to delete", not any(c[0] == "deletePlaylist" for c in CALLS), CALLS)

print("A run that fails")
RUN[0] = True
tick()
check("the mixes have their AudioMuse names while it runs", sorted(NAV[k]["name"] for k in sixth) == sorted(TODAY[3:7]))
RUN[0] = False
tick()
check("it failed before its cleanup: the same mixes get their readable names back", sorted(NAV[k]["name"] for k in sixth) == sorted(WANT[3:7]))

print("When Atlas can't tell")
RUN[0] = None
seventh = audiomuse_run(TODAY[:5], T0 + 7 * 86400)
tick()
check("Doctor still replaces the old set after the refresh", not any(k in NAV for k in sixth) and sorted(NAV[k]["name"] for k in seventh) == sorted(WANT[:5]))
check("in the end: your two, the guest's, the one you renamed, and the newest five",
      names() == sorted(["Favorites", "Workout", "Somebody_Medium_Happy_automatic", "Sunday cleaning"] + WANT[:5]), names())

shutil.rmtree(TMP, ignore_errors=True)
print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)

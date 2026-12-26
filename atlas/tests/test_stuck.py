"""Downloads slskd never handed on (doctor/doctor_intake.py: stuck, stuck_action, disc_home, and tick's disc tidy),
and downloads that are here but not in the Inbox yet (coming, soon).

  python3 tests/test_stuck.py

slskd's hook only moves a folder to Doctor's intake once every file in it downloaded, so an album with one refused or
failed file stays in slskd's complete folder. Doctor lists those and can send one on or trash it. Folders and files
are made up in a temporary folder; the tags that would need mutagen are stand-ins. Runs on the Mac's Python 3.9,
standard library only.
"""
import importlib.util
import os
import shutil
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TMP = tempfile.mkdtemp(prefix="doctor-stuck-test-")
for d in ("intake", "review", "quarantine", "complete", "data", "trash"):
    os.makedirs(os.path.join(TMP, d))
os.environ.update(DOCTOR_INTAKE=os.path.join(TMP, "intake"), DOCTOR_REVIEW=os.path.join(TMP, "review"),
                  DOCTOR_QUARANTINE=os.path.join(TMP, "quarantine"), DOCTOR_SLSKD_DONE=os.path.join(TMP, "complete"),
                  DOCTOR_INTAKE_SETTLE="0")

# What doctor_intake reaches through D() (Doctor's __main__): here, this test module.
AUDIO = {".flac", ".mp3"}
DATA_DIR = os.path.join(TMP, "data")


class repair:                # doctor_repair: no song is being repaired here
    @staticmethod
    def claim():
        return False


def fsize(path):
    return os.path.getsize(path)


def new_batch(label):
    return os.path.join(TMP, "trash", label)


spec = importlib.util.spec_from_file_location("doctor_intake", os.path.join(ROOT, "doctor", "doctor_intake.py"))
intake = importlib.util.module_from_spec(spec)
spec.loader.exec_module(intake)
TAGS = {}   # folder name -> (artist, album), standing in for what mutagen reads
intake.tag_names = lambda files: next((TAGS[k] for k in TAGS if files and ("/%s/" % k) in files[0]), ("", ""))
intake.track_total = lambda files: 34 if files and "BEAT TAPE" in files[0] else 0
CHECKED = []
intake.check_unit = lambda path, origin, held_id=None: CHECKED.append(os.path.relpath(path, TMP))

PASSED, FAILED = [], []


def check(name, cond, detail=""):
    (PASSED if cond else FAILED).append(name)
    print("  %s %s%s" % ("ok  " if cond else "FAIL", name, "" if cond else "  " + str(detail)))


def songs(where, n):
    os.makedirs(os.path.join(TMP, where), exist_ok=True)
    for i in range(n):
        with open(os.path.join(TMP, where, "%02d Song.flac" % (i + 1)), "w") as f:
            f.write("x" * 100)
    open(os.path.join(TMP, where, "cover.jpg"), "w").close()


def there(*parts):
    return os.path.exists(os.path.join(TMP, *parts))


print("Listing what's stuck in slskd's complete folder")
songs("complete/[2020] BEAT TAPE 34", 22)
songs("complete/Depression Cherry (2015)", 1)
songs("complete/.incomplete-bits", 2)
open(os.path.join(TMP, "complete", ".DS_Store"), "w").close()
TAGS["[2020] BEAT TAPE 34"] = ("your best friend jippy", "BEAT TAPE 34.")
st = intake.stuck()
names = [x["name"] for x in st]
check("lists both folders, not .DS_Store or hidden folders", sorted(names) == ["Depression Cherry (2015)", "[2020] BEAT TAPE 34"], names)
bt = next(x for x in st if x["name"] == "[2020] BEAT TAPE 34")
check("counts songs, not the cover, and what the tags say it should have", bt["songs"] == 22 and bt["of"] == 34, bt)
check("reads the tags", (bt["artist"], bt["album"]) == ("your best friend jippy", "BEAT TAPE 34."), bt)
check("adds up the songs' size", bt["size"] == 2200, bt)
check("a folder that just changed isn't settled (slskd may still be filling it)", not bt["settled"], bt)
intake.STUCK_AFTER = -1
check("one left alone long enough is", all(x["settled"] for x in intake.stuck()))

print("Sending one on and trashing one")
msg = intake.stuck_action("intake_stuck_send", "[2020] BEAT TAPE 34")
check("send on moves it into intake", there("intake", "[2020] BEAT TAPE 34") and not there("complete", "[2020] BEAT TAPE 34"), msg)
check("  and wakes the check", intake._st["kick"].is_set())
check("  and says so", msg.startswith("Sent [2020] BEAT TAPE 34 to Doctor's check"), msg)
msg = intake.stuck_action("intake_stuck_trash", "Depression Cherry (2015)")
check("trash moves it into Doctor's trash", there("trash", "download Depression Cherry (2015)", "Depression Cherry (2015)", "01 Song.flac"), msg)
check("  and it's gone from slskd's folder", not there("complete", "Depression Cherry (2015)"))
check("the list is empty now", intake.stuck() == [], intake.stuck())

print("Refusing anything that isn't a folder in slskd's complete folder")
songs("elsewhere/Keep Me", 1)
for bad in ("", "../elsewhere/Keep Me", "x/../../elsewhere/Keep Me", ".incomplete-bits", "Not There"):
    msg = intake.stuck_action("intake_stuck_trash", bad)
    check("refuses %r" % bad, msg.startswith("That folder isn't"), msg)
check("nothing outside was touched", there("elsewhere", "Keep Me", "01 Song.flac") and there("complete", ".incomplete-bits"))

print("Disc folders go under their album")
songs("complete/CD 1", 3)
TAGS["CD 1"] = ("The Weeknd", "Starboy")
intake.stuck_action("intake_stuck_send", "CD 1")
check("a stuck \"CD 1\" goes to intake/<album>/CD 1", there("intake", "Starboy", "CD 1", "01 Song.flac"))
songs("intake/Disc", 1)
TAGS["Disc"] = ("The Weeknd", "I Feel It Coming / Starboy")
CHECKED.clear()
intake.tick()
check("a bare \"Disc\" in intake is moved under its album (slashes made safe)", there("intake", "I Feel It Coming - Starboy", "Disc", "01 Song.flac"))
check("  and isn't checked as \"Disc\"", "intake/Disc" not in CHECKED, CHECKED)
CHECKED.clear()
intake.tick()
check("  the album folder is checked on the next pass", "intake/I Feel It Coming - Starboy" in CHECKED, CHECKED)
songs("intake/Disc 2", 1)
intake.tick()
check("a disc folder with no album tag stays as it is", there("intake", "Disc 2", "01 Song.flac") and "intake/Disc 2" in CHECKED, CHECKED)
check("names like \"Discovery\" aren't disc folders", intake.disc_home("/x", "Discovery", ["/a/Discovery/1.flac"]) == "/x/Discovery")
name = intake.safe_name("../../etc")
check("a tag can't climb out of the folder", "/" not in name and not name.startswith("."), name)

print("Here, and not in the Inbox yet")
for e in os.listdir(os.path.join(TMP, "intake")):
    shutil.rmtree(os.path.join(TMP, "intake", e))
intake.SETTLE = 90
check("nothing on its way", intake.coming() == [] and intake.soon() == intake.POLL, intake.coming())
songs("intake/Dogpark - September", 1)
one = (intake.coming() + [None])[0]
check("named from the first second, with when it will be checked", one and (one["name"], one["files"], one["size"], one["state"], one["due"]) == ("Dogpark - September", 1, 100, "settling", one["since"] + 90), one)
CHECKED.clear()
intake.tick()
check("  and it isn't checked before that", CHECKED == [] and intake.soon() == intake.POLL, CHECKED)
real = intake.newest_change
intake.newest_change = lambda path: real(path) - 87
check("the next look is when it is due, not twenty seconds on", 2 < intake.soon() < 3.5, intake.soon())
intake.newest_change = lambda path: real(path) - 91
seen = []
intake.check_unit = lambda path, origin, held_id=None: (intake._st.update(at=path), seen.append(intake.coming()[0]))
intake.tick()
check("while it is played through it says so", [(x["state"], x["due"]) for x in seen] == [("checking", None)], seen)
check("  and no longer than that", intake.coming()[0]["state"] == "settling" and intake._st["at"] is None, intake.coming())


def breaks(path, origin, held_id=None):
    raise OSError("no room")


intake.check_unit = breaks
err, sys.stderr = sys.stderr, open(os.devnull, "w")
intake.tick()
sys.stderr = err
check("one that couldn't be taken on says that", intake.coming()[0]["state"] == "failed", intake.coming())
check("  and doesn't keep the worker spinning", intake.soon() == intake.POLL, intake.soon())
open(os.path.join(TMP, "intake", ".DS_Store"), "w").close()
songs("intake/.part", 1)
os.makedirs(os.path.join(TMP, "intake", "Only a cover"))
open(os.path.join(TMP, "intake", "Only a cover", "cover.jpg"), "w").close()
check("hidden things and a folder without a song aren't named", len(intake.coming()) == 1, intake.coming())
songs("intake/For a repair", 1)
repair.wanted = staticmethod(lambda: {"s": {}})
repair.found = staticmethod(lambda root, settle, want: [("s", os.path.join(root, "For a repair", "01 Song.flac"))])
check("nor is the file for repairing one song", [x["name"] for x in intake.coming()] == ["Dogpark - September"], intake.coming())
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pyextract import lift  # noqa: E402
soon = lift(os.path.join(ROOT, "doctor", "doctor_inbox.py"), ["soon"], {"SETTLE": 45})["soon"]
check("the Inbox looks a folder up when it has sat still long enough", [round(soon([{"files": f, "changed": c}], 100), 1) for f, c in ((1, 60), (1, 99), (1, 10), (0, 60))] == [5.2, 30, 30, 30])

shutil.rmtree(TMP, ignore_errors=True)
print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)

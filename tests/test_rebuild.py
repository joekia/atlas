"""Atlas builds again after the library changes (server/atlas.py: beets_changed, rebuild_due, rebuild_watcher).

  python3 tests/test_rebuild.py

Albums imported from the Inbox used to reach the Library only at the nightly build. Now Atlas watches beets' library
file and builds once it has been quiet for two minutes, at most every ten. The library file and the clock are made up.
Standard library only.
"""
import importlib.util
import os
import shutil
import sys
import tempfile
import types

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TMP = tempfile.mkdtemp(prefix="atlas-rebuild-test-")
DB = os.path.join(TMP, "library.db")
os.environ.update(ATLAS_HOME=os.path.join(TMP, "atlas"), ATLAS_BEETS_DB=DB)
spec = importlib.util.spec_from_file_location("atlas", os.path.join(ROOT, "server", "atlas.py"))
atlas = importlib.util.module_from_spec(spec)
try:
    spec.loader.exec_module(atlas)
except SyntaxError as e:
    print("  skipped: server/atlas.py needs a newer Python than %d.%d (%s)" % (sys.version_info[0], sys.version_info[1], e))
    sys.exit(0)

PASSED, FAILED = [], []


def check(name, cond, detail=""):
    (PASSED if cond else FAILED).append(name)
    print("  %s %s%s" % ("ok  " if cond else "FAIL", name, "" if cond else "  " + str(detail)))


print("When beets' library last changed")
check("no library file: 0, so nothing is ever due", atlas.beets_changed() == 0)
open(DB, "w").close()
os.utime(DB, (1000, 1000))
check("the library file's time", atlas.beets_changed() == 1000, atlas.beets_changed())
open(DB + "-wal", "w").close()
os.utime(DB + "-wal", (1500, 1500))
check("or its write-ahead log's, if that's newer", atlas.beets_changed() == 1500, atlas.beets_changed())

print("When a build is due")
due = atlas.rebuild_due
check("nothing changed since the last build: no", not due(changed=900, built=1000, last_auto=0, now=5000))
check("changed after the last build, quiet for 2 minutes: yes", due(changed=1100, built=1000, last_auto=0, now=1220))
check("changed only a minute ago (an import burst may go on): not yet", not due(changed=1100, built=1000, last_auto=0, now=1160))
check("an automatic build 5 minutes ago: not yet", not due(changed=1100, built=1000, last_auto=1220 - 300, now=1220))
check("an automatic build 10 minutes ago: yes", due(changed=1100, built=1000, last_auto=1220 - 600, now=1220))
check("changed during a build: built again afterwards", due(changed=1050, built=1000, last_auto=0, now=1300))

print("The watcher")
clock = {"now": 10000.0, "ticks": 0}
BUILDS = []


def fake_sleep(s):
    clock["ticks"] += 1
    if clock["ticks"] > 40:
        raise KeyboardInterrupt   # stop the endless loop
    clock["now"] += s


def fake_build():
    BUILDS.append(clock["now"])
    atlas.STATUS["started"] = clock["now"]
    return True


atlas.time = types.SimpleNamespace(time=lambda: clock["now"], sleep=fake_sleep)
atlas.build = fake_build
atlas.log = lambda *a: None
atlas.STATUS.update(state="idle", started=9000.0)
changes = iter([9500.0] * 10 + [10100.0] * 6 + [10400.0] * 25)   # an import before the watcher starts, then a burst
atlas.beets_changed = lambda: next(changes, 10400.0)
try:
    atlas.rebuild_watcher()
except KeyboardInterrupt:
    pass
check("a change since the last build, already quiet: builds on the first look", BUILDS[:1] == [10030.0], BUILDS)
check("the burst after it makes one more build, ten minutes after the first", BUILDS[1:] == [10630.0], BUILDS)
atlas.STATUS["state"] = "building"
BUILDS.clear()
clock["ticks"] = 0
atlas.beets_changed = lambda: clock["now"] - 500
try:
    atlas.rebuild_watcher()
except KeyboardInterrupt:
    pass
check("never starts one while a build is running", BUILDS == [], BUILDS)

shutil.rmtree(TMP, ignore_errors=True)
print("The album's ID as the app gets it (mbidlink1)")
check("a MusicBrainz release in small letters", atlas.album_id(" 632DB411-6199-4033-AEA7-7E75FDD9C65F ") == "632db411-6199-4033-aea7-7e75fdd9c65f")
check("a Spotify album's ID kept exactly as it is", atlas.album_id("5vp7bbNiVPPhm4lz767EUg") == "5vp7bbNiVPPhm4lz767EUg")
check("none: empty", atlas.album_id(None) == "" and atlas.album_id("") == "")

print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)

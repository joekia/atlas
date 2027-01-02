#!/bin/sh
# Doctor is killed in the middle of an album's job (doctor/doctor_album.py), at every step and in the middle of a file, and started again: the
# job is finished as if nothing had happened, for an import again, for its Undo, for a cover and for its Undo. Real beets and made-up songs,
# run by tools/nas-check.sh inside a throwaway copy of Doctor's container (no network); Navidrome is stood in for (album_here.py).
# Prints one line per check and exits 1 if any failed.
set -e
T=$(mktemp -d)
export T
. /src/tests/beets/album_songs.sh
# The cover that is "fetched": what doctor_album.py's "get" would leave in the room.
mkdir -p $T/scripts
cat > $T/scripts/fixcover.py <<'PY'
import io, os, types
ac, LARGEST = None, 4000
kind = lambda data: ".jpg"
def apple_picture(art, most=4000):
    from PIL import Image
    f = io.BytesIO()
    Image.new("RGB", (800, 800), (10, 200, 10)).save(f, "JPEG")
    return f.getvalue()
PY
export DOCTOR_COVER_SCRIPTS=$T/scripts

# One life of Doctor: `press` starts a job and is killed where it is told to, `on` is the next start, which finishes what is there.
cat > $T/life.py <<'PY'
import json, os, signal, sys
from album_here import LIB, T, album, albums, ask, everything, folder, ld, nd, number, press, until
what, stop = sys.argv[1], sys.argv[2:]
die = lambda: os.kill(os.getpid(), signal.SIGKILL)
if stop and stop[0] == "step":                     # right after it is written down that this step begins
    note = albums.note
    def noted(job, **more):
        note(job, **more)
        if more.get("step") == stop[1]:
            die()
    albums.note = noted
if stop and stop[0] == "move":                     # after so many covers have moved
    move, left = os.rename, [int(stop[1])]
    def moved(a, b):
        move(a, b)
        if "/.doctor-trash/" in b or "/.doctor-album/" in a or "/.doctor-trash/" in a:
            left[0] -= 1
            if not left[0]:
                die()
    os.rename = moved
low = lambda: next(a for a in ld.LIB.albums() if a.album.startswith("Low Tide"))
if what == "on":
    albums.start()
elif what == "release":
    albums.save("releases", albums.tag_of(low()), json.load(open(T + "/releases.json")))
    press("album_set_release", id=number(low()), key="fake-new")
elif what == "cover":
    albums.save("covers", albums.tag_of(low()), {"looked": 9e9, "finds": [{"key": "us-1", "name": "x", "source": "Apple Music", "artist": "", "year": None, "songs": 4, "moves": False, "side": 800, "still": None, "film": None,
                                                                           "apple": {"id": "1", "sf": "us", "art": {}}}]})
    press("album_set_cover", id=number(low()), key="us-1", moving="")
elif what == "undo":
    print(press("album_set_undo", job=next(j["job"] for j in ask("api/album/jobs")[1]["done"] if j["undo"])))
until(lambda: not (j := ask("api/album/jobs")[1])["now"] and not j["next"], 60)
a = low()
have = everything(a)
have = {str(k): v[:3] + v[4:] if isinstance(v, tuple) else v for k, v in have.items()}
have["covers"] = {n: os.path.getsize(os.path.join(LIB, folder(a), n)) for n in have["inside"] if n.startswith("cover")}
json.dump({"have": have, "songs": {i.title.split(" (")[0]: next((s["id"] for s in nd.songs.values() if s["path"] == os.path.relpath(os.fsdecode(i.path), LIB) and not s["missing"]), None) for i in a.items()},
           "state": [(j["kind"], j["state"], bool(j["undoes"])) for j in ask("api/album/jobs")[1]["done"]], "room": sorted(os.listdir(LIB + "/.doctor-album")),
           "art": os.path.relpath(os.fsdecode(a.artpath), LIB) if a.artpath else None}, open(T + "/life.json", "w"), default=repr)
PY
cat > $T/first.py <<'PY'
import json, os
from album_here import LIB, T, album, albums, ask, folder, ld, nd, number, press, until
from PIL import Image
nd.scan()
low = album("Low Tide")
for name in ("cover.jpg", "cover.webp"):
    Image.new("RGB", (100, 100), (7, 7, 7)).save(os.path.join(LIB, folder(low), name))
low.artpath = os.fsencode(os.path.join(LIB, folder(low), "cover.jpg"))
low.store()
press("album_set_releases", id=number(low))
until(lambda: ask("api/album/%s/releases" % number(low))[1]["looked"])
json.dump(albums.record("releases", low, 9e9), open(T + "/releases.json", "w"))
PY
/venv/bin/python - <<'PY'
import json, os, shutil, subprocess, sys
T = os.environ["T"]
PY = "/venv/bin/python"
wrong = []
def check(name, ok, detail=""):
    wrong.extend([] if ok else [name])
    print("  %s %s%s" % ("ok  " if ok else "FAIL", name, "" if ok else "  " + str(detail)[:1500]), flush=True)
def keep(name):
    shutil.rmtree(T + "/kept-" + name, ignore_errors=True)
    os.makedirs(T + "/kept-" + name)
    for x in ("lib", "lib.db", "data", "navidrome.json"):
        subprocess.run(["cp", "-a", T + "/" + x, T + "/kept-" + name + "/" + x], check=True)
def put(name):
    for x in ("lib", "lib.db", "lib.db-wal", "lib.db-shm", "data", "navidrome.json", "kill"):
        subprocess.run(["rm", "-rf", T + "/" + x], check=True)
    subprocess.run("cp -a %s/kept-%s/. %s/" % (T, name, T), shell=True, check=True)
def life(*how):
    r = subprocess.run([PY, T + "/life.py", *how], capture_output=True, text=True, timeout=200)
    return r.returncode, json.load(open(T + "/life.json")) if r.returncode == 0 else r.stdout[-1500:] + r.stderr[-1500:]
subprocess.run([PY, T + "/first.py"], check=True, capture_output=True)
keep("start")
seen = {}
for kind, steps in (("release", [("step", s) for s in ("write", "read", "move", "follow")] + [("kill", "write %d" % n) for n in (1, 2, 3, 4)] + [("kill", "place %d" % n) for n in (1, 3, 4)]),
                    ("cover", [("step", s) for s in ("get", "put", "show")] + [("move", str(n)) for n in (1, 2, 3)])):
    put("start")
    code, whole = life(kind)
    check("%s: done, when nothing stops it" % kind, code == 0 and whole["state"] == [[kind, "done", False]] and None not in whole["songs"].values(), whole)
    keep(kind)
    code, back = life("undo")
    check("%s: and taken back" % kind, code == 0 and back["state"] == [[kind, "done", True], [kind, "undone", False]], back)
    for what, start, end in ((kind, "start", whole), ("undo", kind, back)):
        for how, n in steps:
            if what == "undo" and n == "get":
                continue
            n = n.replace("write", "back") if what == "undo" and how == "kill" else n
            put(start)
            if how == "kill":
                with open(T + "/kill", "w") as f:
                    f.write(n)
            code, out = life(what, *(() if how == "kill" else (how, n)))
            killed = code == -9
            code, out = life("on")
            name = "%s%s, killed at %s %s: finished at the next start" % ("its Undo: " if what == "undo" else "", kind, how, n)
            check(name, killed and code == 0 and out == end, (killed, {k: (out[k], end[k]) for k in end if out[k] != end[k]} if code == 0 else out))
sys.exit(1 if wrong else 0)
PY

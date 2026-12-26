#!/bin/bash
# Repairing one song (doctor/doctor_repair.py) with a real Navidrome, real beets and Doctor's own code and API: the new file
# takes the old one's place, and the song stays the same song, with its heart, stars, plays and place in a playlist. Then
# Undo, and Restore from the trash. Run by tools/nas-check.sh; needs docker. Nothing of the real library is used and
# nothing can reach the internet. The songs are made here: notes by chance, so that two songs are two songs.
set -u
REPO="$(cd "$(dirname "$0")/../.." && pwd)"
ND_IMAGE=${ND_IMAGE:-deluan/navidrome:latest}
DOC_IMAGE=${DOC_IMAGE:-metasauce/beets-flask:latest}
NET=ndrepair-$$
C=ndrepair-$$
T="$(mktemp -d "${TMPDIR:-/tmp}/ndrepair.XXXXXX")"
cleanup() { docker rm -f "$C" >/dev/null 2>&1; docker network rm "$NET" >/dev/null 2>&1; rm -rf "$T"; }
trap cleanup EXIT
mkdir -p "$T/music/library" "$T/music/intake" "$T/music/review" "$T/music/complete" "$T/data" "$T/beets/atlas"
chmod -R 777 "$T"
docker network create --internal "$NET" >/dev/null || { echo "FAIL: no network"; exit 1; }

docker run --rm -i --network "$NET" --entrypoint /venv/bin/python -v "$T:/t" "$DOC_IMAGE" - <<'PY' || { echo "FAIL: couldn't make the songs"; exit 1; }
import random, subprocess, os, wave
import numpy as np
from mutagen.flac import FLAC, Picture
from mutagen.id3 import ID3, TIT2, TPE1, TPE2, TALB, TRCK, TXXX, APIC, USLT, TDRC, TCON
RATE = 22050
def tune(seed, seconds, speed=1.0):
    rng = random.Random(seed)
    out = []
    while sum(map(len, out)) < seconds * RATE:
        t = np.arange(int(RATE * rng.choice((.25, .5, .5, 1)) / speed)) / RATE
        root = 220 * 2 ** (rng.randrange(12) / 12) * speed
        out.append(sum(np.sin(2 * np.pi * root * k * t) * a for k, a in ((1, .3), (1.5, .2), (2.52, .15))) * np.minimum(1, (len(t) - np.arange(len(t))) / 800))
    return np.concatenate(out)[:int(seconds * RATE)]
def save(x, path, fade=True, *args):
    if fade:
        x = x.copy(); x[-RATE * 2:] *= np.linspace(1, 0, RATE * 2) ** 2
    with wave.open("/tmp/x.wav", "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(RATE); w.writeframes((x * 32000).astype("<i2").tobytes())
    os.makedirs(os.path.dirname(path), exist_ok=True)
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", "/tmp/x.wav", *args, path], check=True)
A = "/t/music/library/Kites/(1999) Low Tide/"
save(tune(1, 90), A + "01 Alpha.flac")
save(tune(2, 90)[:70 * RATE], A + "02 Bravo.flac", False)       # breaks off
save(tune(3, 90), A + "03 Charlie.flac")
save(tune(4, 90)[:70 * RATE], A + "04 Delta.mp3", False, "-b:a", "192k")
N = "/t/new/"
save(tune(2, 90), N + "whole.flac")
save(tune(2, 90, 1.02), N + "faster.flac")
save(tune(9, 90), N + "other.flac")
save(tune(2, 90)[:71 * RATE], N + "early.flac", False)
save(tune(4, 90), N + "whole.mp3", True, "-b:a", "256k")
pic = Picture(); pic.type = 3; pic.mime = "image/png"
subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "lavfi", "-i", "testsrc=s=60x60", "-frames:v", "1", "/tmp/c.png"], check=True)
pic.data = open("/tmp/c.png", "rb").read()
for n, t in ((1, "Alpha"), (2, "Bravo"), (3, "Charlie")):
    f = FLAC(A + "%02d %s.flac" % (n, t))
    f.update(title=t, artist=["Kites", "A Guest"], albumartist="Kites", album="Low Tide", date="1999", tracknumber=str(n), tracktotal="4", discnumber="1", genre=["Rock", "Folk"],
             musicbrainz_trackid="0000000%d-1111-4222-8333-444444444444" % n, musicbrainz_albumid="99999999-1111-4222-8333-444444444444", albumversion="Tide (English)", subtitle="Second name",
             lyrics="[00:01.00]Paper boats", initialkey="Am", my_own_tag="kept", replaygain_track_gain="-9.00 dB")
    f.add_picture(pic); f.save()
i = ID3()
for x in (TIT2(3, "Delta"), TPE1(3, ["Kites", "A Guest"]), TPE2(3, "Kites"), TALB(3, "Low Tide"), TRCK(3, "4/4"), TDRC(3, "1999"), TCON(3, ["Rock", "Folk"]), TXXX(3, "MusicBrainz Album Id", "99999999-1111-4222-8333-444444444444"),
          TXXX(3, "albumversion", "Tide (English)"), TXXX(3, "my own", "kept"), USLT(3, "eng", "", "Words"), APIC(3, "image/png", 3, "", pic.data)):
    i.add(x)
i.save(A + "04 Delta.mp3")
f = FLAC(N + "whole.flac"); f.update(title="bravo!!", artist="Someone Else", album="Best of", tracknumber="17", comment="ripped by me", replaygain_track_gain="-3.00 dB"); f.save()
i = ID3(); i.add(TIT2(3, "wrong")); i.add(TXXX(3, "junk", "x")); i.save(N + "whole.mp3")
subprocess.run(["chmod", "-R", "777", "/t/music", "/t/new"])
PY

cat > "$T/beets/config.yaml" <<CFG
directory: /t/music/library
library: /t/beets/library.db
plugins: []
import: {copy: no, move: no, write: no, autotag: no, quiet: yes}
CFG
docker run -d --name "$C" --network "$NET" -e ND_DEVAUTOCREATEADMINPASSWORD=testpass -e ND_LOGLEVEL=error -e ND_SCANNER_WATCHERWAIT=2s \
  -v "$T/music/library:/music:ro" -v "$T/data:/data" "$ND_IMAGE" >/dev/null || { echo "FAIL: Navidrome didn't start"; exit 1; }

docker run -i --rm --network "$NET" --entrypoint /bin/sh -v "$REPO/doctor:/doctor:ro" -v "$T:/t" "$DOC_IMAGE" -c '
export BEETSDIR=/t/beets DOCTOR_DATA=/t/beets/library-doctor DOCTOR_REVIEW=/t/music/review DOCTOR_INBOX_TRASH=/t/music/.inbox-trash DOCTOR_INTAKE=/t/music/intake \
  DOCTOR_QUARANTINE=/t/music/quarantine DOCTOR_SLSKD_DONE=/t/music/complete DOCTOR_PY=/venv/bin/python ND_USER=admin ND_PASS=testpass ND_URL="http://'"$C"':4533"
/venv/bin/beet import -qA /t/music/library >/dev/null 2>&1
cat > /tmp/t.py; /venv/bin/python /tmp/t.py' <<'PY'
import glob, importlib.util, json, os, shutil, sys, threading, time, urllib.request, urllib.error
sys.path.insert(0, "/doctor")
spec = importlib.util.spec_from_file_location("library_doctor", "/doctor/library_doctor.py")
ld = importlib.util.module_from_spec(spec)
sys.modules["__main__"] = ld
spec.loader.exec_module(ld)
repair, inbox, intake = ld.repair, ld.inbox, ld.intake
import mutagen
PASSED, FAILED = [], []
def check(name, cond, detail=""):
    (PASSED if cond else FAILED).append(name)
    print("  %s %s%s" % ("ok  " if cond else "FAIL", name, "" if cond else "  " + str(detail)), flush=True)

srv = ld.ThreadingHTTPServer(("127.0.0.1", 0), ld.Handler)
threading.Thread(target=srv.serve_forever, daemon=True).start()
def post(op, song):
    req = urllib.request.Request("http://127.0.0.1:%d/api/action" % srv.server_address[1], method="POST",
                                 data=json.dumps({"op": op, "song": song, "token": ld.TOKEN}).encode(), headers={"Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as x:
        return x.code, json.loads(x.read())
def state():
    with urllib.request.urlopen("http://127.0.0.1:%d/api/state" % srv.server_address[1], timeout=60) as r:
        return json.loads(r.read())

def scanned():
    time.sleep(1)
    ld.nd_scan()
def nd():
    return {s["title"]: s for s in ld.nd_api("GET", "/api/song?_start=0&_end=100") or [] if not s.get("missing")}
for _ in range(60):
    try:
        if len(nd()) == 4 and not ld.subsonic("getScanStatus")["scanStatus"]["scanning"]:
            break
    except Exception:
        pass
    time.sleep(2)
else:
    print("FAIL: Navidrome never had the four songs"); sys.exit(1)
ld.bind_beets()
items = {i.title: i.id for i in ld.LIB.items()}
B, DD = items["Bravo"], items["Delta"]
path = ld.p(ld.LIB.get_item(B).path)
for t in ("Bravo", "Delta"):                       # as after an import with MusicBrainz's lengths
    it = ld.LIB.get_item(items[t]); it.length = 90.0; it.store()
first = nd()
ids = {t: s["id"] for t, s in first.items()}
ld.subsonic("star", id=ids["Bravo"]); ld.subsonic("setRating", id=ids["Bravo"], rating="4")
for _ in range(3):
    ld.subsonic("scrobble", id=ids["Bravo"], submission="true")
ld.subsonic("star", id=ids["Delta"])
pl = ld.nd_api("POST", "/api/playlist", body={"name": "Mix"})["id"]
ld.nd_api("POST", "/api/playlist/%s/tracks" % pl, body={"ids": [ids["Alpha"], ids["Bravo"], ids["Delta"], ids["Bravo"], ids["Charlie"]]})
order = ld.nd_tracks(pl)
def held():
    s = nd()
    return {t: (s[t]["id"], bool(s[t].get("starred")), s[t].get("rating"), s[t].get("playCount")) for t in s if t in ("Bravo", "Delta")}
was = held()
check("before: a heart, stars and three plays", was["Bravo"] == (ids["Bravo"], True, 4, 3) and len(order) == 5, was)

ld.run_health()
repair.listen_to_short()
def found():
    return {i["title"]: i for a in state()["findings"] for f in a["found"] if f["kind"] == "short" for i in f["items"]}
s = found()
check("the check finds both, and hears that the sound stops in the middle", {t: (i["plays"], i["of"], i["ends"]) for t, i in s.items()} == {"Bravo": (70.0, 90.0, "breaks"), "Delta": (s["Delta"]["plays"], 90.0, "breaks")}
      and 69.9 < s["Delta"]["plays"] < 70.2, s)
check("a song that fades is quiet", repair.ends("/t/new/whole.flac", 90) == "quiet" and repair.ends("/t/new/early.flac", 71) == "breaks")

want = {}
def ask(song, name, folder="Best of", where="/t/music/intake", extra=()):
    """What Atlas and slskd do: write down which file, and leave it in the intake."""
    src = "/t/new/" + name
    ask.n = getattr(ask, "n", 0) + 1
    want[str(song)] = {"asked": "a%d" % ask.n, "size": os.path.getsize(src), "ext": os.path.splitext(name)[1], "of": 90.0}
    json.dump({"v": 1, "songs": want}, open("/t/beets/atlas/repair-want.json", "w"))
    os.makedirs("%s/%s" % (where, folder), exist_ok=True)
    to = "%s/%s/17 b.%s" % (where, folder, name.rsplit(".", 1)[1])
    shutil.copyfile(src, to)
    for e in extra:
        shutil.copyfile("/t/new/other.flac", "%s/%s/%s" % (where, folder, e))
    return to
def settle():
    time.sleep(3.2)
    repair.tick()
    return repair.songs().get(str(B))

ask(B, "early.flac")
intake.tick()
check("it isn't taken while it may still be arriving", "early" not in str(repair.songs()) and os.listdir("/t/music/intake") == ["Best of"], os.listdir("/t/music/intake"))
r = settle()
check("a copy that ends too early as well is not whole", r["state"] == "here" and r["whole"] is False and r["why"] == "It ends too early as well." and r["same"] is True, r)
check("  and can't be put in", post("repair_put", B)[0] == 400 and ld.fsize(path) == ld.fsize(path))
check("it never went to the Inbox, and its folder is gone", os.listdir("/t/music/intake") == [] and os.listdir("/t/music/review") == [])
code, j = post("repair_away", B)
batches = [b for b in inbox.api_bin()["batches"] if b["origin"] == "file"]
check("thrown away: in the trash, not deleted", code == 200 and len(batches) == 1 and repair.songs()[str(B)]["state"] == "away", (code, j, batches))
repair.tick()
check("  and not waited for again", repair.songs()[str(B)]["state"] == "away")
ask(B, "other.flac")
r = settle()
check("another song is told apart", r["whole"] is True and r["same"] is False and post("repair_put", B)[0] == 400, r)
ask(B, "faster.flac", extra=("18 c.flac",))
r = settle()
check("the same song from a record player that ran 2% faster is the same song", r["same"] is True, r)
check("other songs beside it stay for the Inbox, with their album whole", sorted(os.listdir("/t/music/intake/Best of")) == ["17 b.flac", "18 c.flac"], os.listdir("/t/music/intake/Best of"))
check("the one before went to the trash", sum(b["origin"] == "file" for b in inbox.api_bin()["batches"]) == 2)
shutil.rmtree("/t/music/intake/Best of")
to = ask(B, "whole.flac", where="/t/music/complete")
real, repair.time.time = time.time, lambda t=time.time: t() + 400      # slskd never handed it on
repair.claim()
repair.time.time = real
repair.tick()
r = repair.songs()[str(B)]
check("a whole copy, also from slskd's own folder", r["state"] == "here" and r["whole"] and r["same"] is True and r["why"] is None and r["new"]["plays"] == 90.0 and r["yours"]["plays"] == 70.0 and r["title"] == "Bravo", r)

tags, size, before_tags = repair.dressed(path), ld.fsize(path), mutagen.File(path)
code, j = post("repair_put", B)
check("put in", code == 200 and j["ok"] and j["msg"].startswith("Bravo is whole again.") and j["undo"] == {"op": "repair_undo", "song": str(B)}, (code, j))
now = mutagen.File(path)
check("under the same name it plays to the end now", now.info.length == 90.0)
check("with every tag and the picture of the old one, none of its own", repair.dressed(path) == tags and tags[0]["my_own_tag"] == ["kept"] and tags[0]["artist"] == ["Kites", "A Guest"] and len(tags[1]) == 1 and "comment" not in tags[0])
check("only how loud it is stays its own", now["replaygain_track_gain"] == ["-3.00 dB"])
it = ld.LIB.get_item(B)
check("beets knows its sound, and nothing else changed there", round(it.length) == 90 and it.title == "Bravo" and it.mtime == os.path.getmtime(path) and ld.p(it.path) == path)
check("it is off the list at once, the other stays", list(found()) == ["Delta"], found())
r = repair.songs()[str(B)]
check("it is written down until when it can be undone", r["state"] == "in" and 13.9 < (r["until"] - time.time()) / 86400 < 14.1 and os.path.getsize(r["kept"]) == size, r)
scanned()
check("NAVIDROME: the same song, with its heart, stars and plays", held()["Bravo"] == was["Bravo"], (held(), was))
check("NAVIDROME: it is the new file", round(nd()["Bravo"]["duration"]) == 90, nd()["Bravo"]["duration"])
check("NAVIDROME: at both its places in the playlist", ld.nd_tracks(pl) == order, (ld.nd_tracks(pl), order))
check("NAVIDROME: nothing is missing, and there are four songs", ld.nd_missing() == [] and len(nd()) == 4, ld.nd_missing())
ld.run_health()
check("the nightly check agrees", list(found()) == ["Delta"], found())

code, j = post("repair_undo", B)
check("Undo: the old file is back, bit for bit", code == 200 and os.path.getsize(path) == size and mutagen.File(path).info.length == 70.0 and repair.dressed(path) == tags, (code, j))
it = ld.LIB.get_item(B)
check("  beets too, and it is on the list again", it.length == 90.0 and sorted(found()) == ["Bravo", "Delta"], (it.length, found()))
check("  the new one waits again, and the trash is empty of it", repair.songs()[str(B)]["state"] == "here" and os.path.isfile(repair.songs()[str(B)]["file"]) and not any(b["origin"] == "repair" for b in inbox.api_bin()["batches"]))
scanned()
check("NAVIDROME after Undo: the old file, the same song, its place", held()["Bravo"] == was["Bravo"] and round(nd()["Bravo"]["duration"]) == 70 and ld.nd_tracks(pl) == order and ld.nd_missing() == [],
      (held(), nd()["Bravo"]["duration"], ld.nd_missing()))

code, j = post("repair_put", B)
bid = next(b["id"] for b in inbox.api_bin()["batches"] if b["origin"] == "repair")
msg = inbox.restore_batch(bid)
check("put in again, and Restore in the trash does what Undo does", code == 200 and "is back" in msg and os.path.getsize(path) == size and repair.songs()[str(B)]["state"] == "here", (code, msg))
check("Undo twice: nothing to undo", post("repair_undo", B)[0] == 400)

ask(DD, "whole.mp3")
settle()
r = repair.songs()[str(DD)]
mp3 = ld.p(ld.LIB.get_item(DD).path)
tags = repair.dressed(mp3)
code, j = post("repair_put", DD)
check("an MP3 as well, with its tags", r["same"] is True and code == 200 and repair.dressed(mp3) == tags and "TXXX:my own" in tags[0] and "TXXX:junk" not in repair.dressed(mp3)[0], (r, code, j))
scanned()
check("NAVIDROME: the MP3 stays the same song", held()["Delta"] == was["Delta"] and round(nd()["Delta"]["duration"]) == 90 and ld.nd_tracks(pl) == order, held())
shutil.rmtree(repair.songs()[str(DD)]["batch"])
repair.tick()
check("the old file left the trash: nothing is left to undo", repair.songs()[str(DD)]["state"] == "away" and post("repair_undo", DD)[0] == 400)
json.dump({"v": 1, "songs": {}}, open("/t/beets/atlas/repair-want.json", "w"))
repair.tick()
check("  and it is forgotten once Atlas has", str(DD) not in repair.songs())
json.dump({"v": 1, "songs": {str(B): {"asked": "z", "size": 5, "ext": ".flac"}}}, open("/t/beets/atlas/repair-want.json", "w"))
os.makedirs("/t/music/intake/Album"); shutil.copyfile("/t/new/other.flac", "/t/music/intake/Album/01.flac")
intake.SETTLE = 0
intake.tick()
check("an ordinary download goes to the Inbox as before", os.listdir("/t/music/review") == ["Album"] and os.listdir("/t/music/intake") == [])
check("nothing of a repair is seen as a stray file", not [x for x in ld.report(True)["stray"] + ld.report()["orphans"] + ld.report()["leftovers"] if ".doctor" in x["path"]])
print("    %d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)
PY
code=$?
exit $code

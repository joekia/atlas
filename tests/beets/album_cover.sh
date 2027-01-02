#!/bin/sh
# An album's covers (doctor/doctor_album.py, scripts/fixcover.py, cover_upgrade.py): what a look finds, using one, and Undo, with Doctor's own
# code and API, real beets, real pictures and a real moving cover made by ffmpeg, run by tools/nas-check.sh inside a throwaway copy of
# Doctor's container (no network). Apple Music and the Cover Art Archive are stood in for, and so is Navidrome (album_here.py).
# Prints one line per check and exits 1 if any failed.
set -e
T=$(mktemp -d)
export T
. /src/tests/beets/album_songs.sh
# fixcover.py, cover_upgrade.py and animated_cover.py as they are, with a made-up Apple Music behind them.
mkdir -p $T/scripts
cp /src/scripts/fixcover.py /src/scripts/cover_upgrade.py $T/scripts/
: > $T/scripts/am_hls_fix.py
ffmpeg -loglevel error -f lavfi -i testsrc2=s=600x600:r=24:d=3 -c:v libx264 -pix_fmt yuv420p $T/film.mp4
cp /src/scripts/animated_cover.py $T/scripts/animated_cover.py
cat >> $T/scripts/animated_cover.py <<'STANDIN'


# ---- the made-up Apple Music and Cover Art Archive of album_cover.sh ----
import io, types, zlib
T = os.environ["T"]
RELEASE, GROUP = "11111111-1111-4222-8333-444444444444", "22222222-1111-4222-8333-444444444444"
CATALOG = {"1": ("Low Tide", "1999-03-01", 4, 3200, False), "2": ("Low Tide (Deluxe)", "2009-05-01", 9, 5000, True), "3": ("Low Tide (Huge)", "2012-05-01", 4, 900, True)}


def drawn(name, side, kind="JPEG"):
    from PIL import Image
    f = io.BytesIO()
    c = zlib.crc32(name.encode())
    Image.new("RGB", (side, side), (c & 255, c >> 8 & 255, c >> 16 & 255)).save(f, kind)
    return f.getvalue()


def heard(what):
    with open(T + "/asked", "a") as f:
        f.write(what + "\n")


def search_albums(sf, term):
    heard("search %s %s" % (sf, term))
    if os.path.exists(T + "/apple-is-away"):
        raise RuntimeError("nobody there")
    return [{"id": i, "attributes": {"name": n, "artistName": "Kites", "releaseDate": d, "trackCount": t}} for i, (n, d, t, *_) in CATALOG.items()] if sf == "us" else []


def amp_get(path, params=None):
    out = []
    for i in (params or {}).get("ids", "").split(","):
        name, date, songs, side, moves = CATALOG[i]
        at = {"name": name, "artistName": "Kites", "releaseDate": date, "trackCount": songs, "url": "https://music.apple.com/us/album/x/" + i,
              "artwork": {"url": "https://art.example/%s/{w}x{h}.{f}" % i, "width": side, "height": side}}
        if moves:
            at["editorialVideo"] = {"motionDetailSquare": {"video": "https://video.example/%s.m3u8" % i, "previewFrame": {"url": "https://film.example/%s/{w}x{h}.{f}" % i, "width": 1080, "height": 1080}}}
        out.append({"id": i, "attributes": at})
    return {"data": out}


def http_get(url, **how):
    heard("get " + url + (" " + how["headers"]["Range"] if how.get("headers") else ""))
    host, rest = url.split("/")[2], url.split("/")[3:]
    body, code = b"", 404
    if host in ("art.example", "film.example"):
        body, code = drawn(host[:4] + rest[0], int(rest[1].split("x")[0])), 200
    elif host == "coverartarchive.org" and rest[1] == RELEASE and not os.path.exists(T + "/archive-is-empty"):
        body, code = drawn("archive", {"front": 1400, "front-1200": 1200, "front-500": 500}[rest[2]]), 200

    def ok():
        if code >= 400:
            raise RuntimeError("HTTP %d" % code)
    return types.SimpleNamespace(status_code=code, content=body, raise_for_status=ok, iter_content=lambda n: iter([body[:n]]), close=lambda: None)


session = types.SimpleNamespace(get=http_get, headers={})
get_token = lambda refresh=False: "TOKEN-FOR-TESTS"
time = types.SimpleNamespace(sleep=lambda s: None, time=lambda: 0)
STANDIN
/venv/bin/python - "$T" <<'COPY'
import sys
T = sys.argv[1]
src = open("/src/scripts/cover_upgrade.py", encoding="utf-8").read().rstrip("\n") + "\n"
guard = '\n\nif __name__ == "__main__":\n    main()\n'
assert src.endswith(guard), "cover_upgrade.py no longer ends with its __main__ guard"
open(T + "/scripts/cover_upgrade.py", "w", encoding="utf-8").write(src[:-len(guard)] + '''

T = os.environ["T"]
motion_sources = lambda album_id, token, sf: [(T + "/film.mp4", 600, 600, "avc1")]
_made = encode_fit


def encode_fit(url, w, tmp, args):
    if os.path.exists(T + "/too-large"):
        return subprocess.CompletedProcess([], 0, "", ""), True
    return _made(url, w, tmp, args)
''')
COPY
export DOCTOR_COVER_SCRIPTS=$T/scripts AM_TOKEN=TOKEN-FOR-TESTS
/venv/bin/python - <<'PY'
import glob, hashlib, io, os, time
from album_here import LIB, T, album, albums, ask, check, done, folder, ld, nd, number, over, press, until
from PIL import Image
nd.scan()
low = album("Low Tide")
low.mb_albumid, low.mb_releasegroupid = "11111111-1111-4222-8333-444444444444", "22222222-1111-4222-8333-444444444444"
low.store()
ID, D = number(low), os.path.join(LIB, folder(low))
asked = lambda: open(T + "/asked").read().splitlines() if os.path.exists(T + "/asked") else []
def pictures():
    return {n: hashlib.sha1(open(os.path.join(D, n), "rb").read()).hexdigest()[:8] for n in sorted(os.listdir(D)) if n.split(".")[0] in ("cover", "folder", "front")}
def found(**more):
    press("album_set_covers", id=ID)
    return until(lambda: (r := ask("api/album/%s/covers" % ID)[1])["looked"] and not r["looking"] and r)
def side(name):
    with Image.open(os.path.join(D, name)) as im:
        return im.size[0]
art = lambda: os.path.basename(os.fsdecode(album("Low Tide").artpath or b""))

print("-- a look")
check("nothing looked up yet, and asking asks nobody", ask("api/album/%s/covers" % ID)[1] == {"ok": True, "looking": False, "looked": None, "until": None, "why": None, "finds": []} and not asked())
Image.new("RGB", (700, 700), (1, 2, 3)).save(D + "/cover.jpg")
Image.new("RGB", (640, 640), (9, 9, 9)).save(D + "/folder.png")
low.artpath = os.fsencode(D + "/cover.jpg")
low.store()
mine = pictures()
r = found()
by = {f["key"]: f for f in r["finds"]}
check("Apple's editions and MusicBrainz's own, the closest first", list(by) == ["us-1", "us-2", "us-3", "mb-11111111-1111-4222-8333-444444444444"] or set(by) == {"us-1", "us-2", "us-3", "mb-11111111-1111-4222-8333-444444444444"}, r)
f = by["us-2"]
check("an edition: its name, year, songs, whether it moves, how large it is", (f["name"], f["source"], f["artist"], f["year"], f["songs"], f["moves"], f["side"], f["now"]) == ("Low Tide (Deluxe)", "Apple Music", "Kites", "2009", 9, True, 4000, False), f)
check("one that doesn't move", by["us-1"]["moves"] is False and by["us-1"]["film"] is None and by["us-1"]["side"] == 3200, by["us-1"])
check("MusicBrainz's: how large the one somebody put there is", by["mb-11111111-1111-4222-8333-444444444444"]["side"] == 1400 and by["mb-11111111-1111-4222-8333-444444444444"]["source"] == "MusicBrainz", by)
pics = {k: Image.open(io.BytesIO(ask(f[k])[1])).size for k in ("still", "film")}
check("its cover and the first picture of the film, small", pics == {"still": (600, 600), "film": (600, 600)}, pics)
check("it is kept for 30 days", 29.9 * 86400 < r["until"] - time.time() < 30.1 * 86400)
q = asked()
check("Apple got the artist's and the album's name and nothing of Joey's own, and nothing was fetched large", {x for x in q if x.startswith("search")} == {"search us Kites Low Tide", "search us Low Tide"} and not [x for x in q if "4000x" in x or x.endswith("/front")]
      and any("front bytes=0-" in x for x in q), q)
check("looking changed nothing", pictures() == mine)

print("-- use a still one")
code, a = press("album_set_cover", id=ID, key="us-2", moving="")
check("a job", code == 200 and a["job"]["kind"] == "cover" and not a["job"]["moving"], a)
j1 = over((code, a))
check("done: as large as there is one up to 4000 px, and beets knows it", j1["state"] == "done" and j1["words"] == "Low Tide has a new cover" and j1["undo"] and list(pictures()) == ["cover.jpg"] and side("cover.jpg") == 4000 and art() == "cover.jpg", (j1, pictures()))
check("the songs themselves weren't touched", ask("api/album/" + ID)[1]["id"] == ID and j1["album_id"] == ID)
r = ask("api/album/%s/covers" % ID)[1]
check("that one is marked as the one it has", [f["key"] for f in r["finds"] if f["now"]] == ["us-2"], r)
bins = ld.inbox.api_bin()["batches"]
check("what was there is in the trash, in one batch", [(b["origin"], b["files"]) for b in bins] == [("cover", 2)], bins)

print("-- use a moving one")
j2 = over(press("album_set_cover", id=ID, key="us-2", moving="1"))
a = ask("api/album/" + ID)[1]["cover"]
check("the moving cover and the edition's still one with it", j2["state"] == "done" and j2["words"] == "Moving cover ready: Low Tide" and list(pictures()) == ["cover.jpg", "cover.webp"] and j2["moving"], (j2, pictures()))
check("  Navidrome shows the moving one; it is as long as the film", a["shown"] == "moving" and a["moving"]["side"] == 600 and 2.8 <= a["moving"]["seconds"] <= 3.1 and a["still"]["side"] == 4000 and os.path.getsize(D + "/cover.webp") < 18 << 20, a)
check("  and has a first picture", ask(a["moving"]["picture"])[1][:2] == b"\xff\xd8")
moving = pictures()
j3 = over(press("album_set_cover", id=ID, key="mb-11111111-1111-4222-8333-444444444444", moving=""))
check("another still one: the moving cover goes to the trash with it", j3["state"] == "done" and list(pictures()) == ["cover.jpg"] and side("cover.jpg") == 1400, (j3, pictures()))
code, a = press("album_set_undo", job=j2["job"])
check("an older one can't be taken back before the newer", code == 400 and a["msg"] == "Something else was done to the album since. Undo that first.", a)
j = over(press("album_set_undo", job=j3["job"]))
check("Undo brings both files back, as they were", j["state"] == "done" and j["words"] == "The old cover of Low Tide is back" and pictures() == moving, (j, pictures(), moving))
check("  and the mark with them", [f["key"] for f in ask("api/album/%s/covers" % ID)[1]["finds"] if f["now"]] == ["us-2"])
name = over(press("album_set_name", id=ID, title="Lower Tide"))
D = os.path.join(LIB, folder(album("Lower Tide")))
check("(the album is called something else meanwhile, and its folder with it)", name["state"] == "done" and pictures() == moving, name)
b = ld.inbox.batch_id(next(j["batch"] for j in albums.jobs() if j["job"] == j2["job"]))
ld.inbox._st["work"].acquire()
said = ld.inbox.restore_batch(b)
ld.inbox._st["work"].release()
check("Restore in the trash does the same as Undo", said == "The old cover of Low Tide is on its way back.", said)
until(lambda: not ask("api/album/jobs")[1]["next"] and not ask("api/album/jobs")[1]["now"])
check("  into the folder the album has now", list(pictures()) == ["cover.jpg"] and side("cover.jpg") == 4000, pictures())
over(press("album_set_undo", job=name["job"]))
D = os.path.join(LIB, folder(album("Low Tide")))
j = over(press("album_set_undo", job=j1["job"]))
check("and the first of all: what Joey had, under the names it had", j["state"] == "done" and pictures() == mine and art() == "cover.jpg", (j, pictures(), mine))

print("-- what can go wrong")
open(T + "/too-large", "w").close()
j = over(press("album_set_cover", id=ID, key="us-3", moving="1"))
check("a film that doesn't fit: nothing changed, and it says why", j["state"] == "failed" and j["words"] == "Nothing was changed: the moving cover doesn't fit under 18 MB, and Navidrome shows none that is larger than 20." and pictures() == mine, j)
check("nothing is left where covers are made", [n for n in os.listdir(LIB + "/.doctor-album")] == [".ndignore"], os.listdir(LIB + "/.doctor-album"))
check("one that doesn't move can't be a moving cover", press("album_set_cover", id=ID, key="us-1", moving="1")[1]["msg"] == "That one doesn't move.")
open(T + "/apple-is-away", "w").close()
open(T + "/archive-is-empty", "w").close()
r = found()
check("Apple away: what was found before stays, and it says so", len(r["finds"]) == 4 and r["why"] == "Apple Music didn't answer." and ask(r["finds"][0]["still"])[0] == 200, r)
os.remove(T + "/apple-is-away")
r = found()
check("looked again: the new finds, and the old pictures are gone", len(r["finds"]) == 3 and len(glob.glob(T + "/data/album/pics/*-still.jpg")) == 3, (r, os.listdir(T + "/data/album/pics")))
solo = album("Solo")
j = over(press("album_set_cover", id=ID, key="us-1", moving=""))
none = [f for f in os.listdir(os.path.join(LIB, folder(solo))) if f.startswith("cover")]
low.load()
nothing = over(press("album_set_undo", job=j["job"]))
check("taken back once more", pictures() == mine)
for n in mine:
    os.remove(os.path.join(D, n))
low.load(); low.artpath = None; low.store()
j = over(press("album_set_cover", id=ID, key="us-1", moving=""))
j = over(press("album_set_undo", job=j["job"]))
check("an album that had no cover has none again after Undo", j["state"] == "done" and pictures() == {} and not album("Low Tide").artpath, (j, pictures(), album("Low Tide").artpath))
done()
PY

#!/bin/bash
# An album's settings (doctor/doctor_album.py, album_beets.py) with a real Navidrome, real beets and Doctor's own code and API: after another name,
# after importing the album again as another release, after another cover, and after each of their Undos, every song is the song it was,
# with its heart, stars, plays, places in a playlist and the date it was added. Also which picture Navidrome shows. Run by tools/nas-check.sh;
# needs docker. The songs are made here, short and silent; nothing of the real library is used and nothing can reach the internet.
set -u
REPO="$(cd "$(dirname "$0")/../.." && pwd)"
ND_IMAGE=${ND_IMAGE:-deluan/navidrome:latest}
DOC_IMAGE=${DOC_IMAGE:-metasauce/beets-flask:latest}
NET=ndalbum-$$
C=ndalbum-$$
T="$(mktemp -d "${TMPDIR:-/tmp}/ndalbum.XXXXXX")"
cleanup() { docker rm -f "$C" "$C-doctor" >/dev/null 2>&1; docker network rm "$NET" >/dev/null 2>&1; rm -rf "$T"; }
trap cleanup EXIT
mkdir -p "$T/lib" "$T/nd"
chmod -R 777 "$T"
docker network create --internal "$NET" >/dev/null || { echo "FAIL: no network"; exit 1; }
# Navidrome as it is set up on the NAS, as far as it matters here.
docker run -d --pull never --name "$C" --network "$NET" --cpus 2 -e ND_DEVAUTOCREATEADMINPASSWORD=testpass -e ND_LOGLEVEL=error -e ND_ENABLEEXTERNALSERVICES=false -e ND_SCANNER_WATCHERWAIT=10s \
  -e "ND_COVERARTPRIORITY=cover.webp, cover.jpg, cover.*, folder.*, front.*, embedded, external" -v "$T/lib:/music:ro" -v "$T/nd:/data" "$ND_IMAGE" >/dev/null || { echo "FAIL: Navidrome didn't start"; exit 1; }

docker run -i --rm --pull never --name "$C-doctor" --network "$NET" --cpus 2 --entrypoint /bin/sh -v "$REPO:/src:ro" -v "$REPO/doctor:/doctor:ro" -v "$REPO/plugins:/plugins:ro" -v "$T:/t" -e PYTHONPATH=/src/tests/beets "$DOC_IMAGE" -c '
set -e
export T=/t
. /src/tests/beets/album_songs.sh
. /src/tests/beets/album_apple.sh
export ND_USER=admin ND_PASS=testpass ND_URL="http://'"$C"':4533" DOCTOR_ALBUM_WAIT=60
cat > /tmp/t.py; /venv/bin/python /tmp/t.py' <<'PY'
import io, os, subprocess, sys, time, urllib.request
from album_here import LIB, album, albums, ask, check, done, everything, folder, ld, number, over, press, until, wrong
from PIL import Image
for _ in range(60):
    try:
        ld.nd_scan()
        if len(ld.nd_songs()) == 7:
            break
    except Exception:
        time.sleep(1)
else:
    print("  FAIL Navidrome never had the seven songs"); sys.exit(1)
low = album("Low Tide")
low.mb_releasegroupid = "22222222-1111-4222-8333-444444444444"
low.store()
song = {s["title"]: s["id"] for s in ld.nd_songs()}
ld.subsonic("star", id=song["Alpha"]); ld.subsonic("star", id=song["Delta"]); ld.subsonic("setRating", id=song["Bravo"], rating="4"); ld.subsonic("star", id=song["Solo"])
for _ in range(3):
    ld.subsonic("scrobble", id=song["Charlie"], submission="true")
ld.subsonic("scrobble", id=song["Solo"], submission="true")
ld.subsonic("star", albumId=number(low)); ld.subsonic("setRating", id=number(low), rating="5")
ld.subsonic("star", albumId=number(album("Solo")))                       # an album without MusicBrainz's numbers: Navidrome knows it by its name
mix = ld.nd_api("POST", "/api/playlist", body={"name": "Mix"})["id"]
order = [song[t] for t in ("Alpha", "Bravo", "Delta", "Bravo", "Charlie", "Solo", "Same1")]
ld.nd_api("POST", "/api/playlist/%s/tracks" % mix, body={"ids": order})


def held():
    """What Navidrome has of every song, and the playlist."""
    out = {s["id"]: (bool(s.get("starred")), s.get("rating") or 0, s.get("playCount") or 0, s.get("playDate"), s.get("createdAt"), s.get("birthTime"), bool(s.get("missing"))) for s in ld.nd_api("GET", "/api/song?_start=0&_end=100")}
    return out, [sid for _, sid in ld.nd_tracks(mix)]


def whole(a):
    """What it has of an album."""
    x = ld.nd_api("GET", "/api/album/" + number(a))
    return {"heart": bool(x.get("starred")), "stars": x.get("rating") or 0, "plays": x.get("playCount") or 0, "added": x.get("createdAt"), "songs": x.get("songCount")}


def picture(a):
    """Which picture Navidrome shows for an album, by the number it gives now: its kind, whether it moves, and its size."""
    x = next(y for y in ld.subsonic("getAlbumList2", type="newest", size="50")["albumList2"]["album"] if y["id"] == number(a))
    import urllib.parse
    if x["coverArt"] not in marks[-1:]:
        marks.append(x["coverArt"])
    q = urllib.parse.urlencode({"u": "admin", "p": "testpass", "v": "1.16.1", "c": "t", "id": x["coverArt"]})
    with Image.open(io.BytesIO(urllib.request.urlopen(ld.ND_URL + "/rest/getCoverArt?" + q, timeout=60).read())) as im:
        return im.format, getattr(im, "n_frames", 1) > 1, im.size[0]


marks = []
was, one, alone, took = held(), whole(low), whole(album("Solo")), {}
check("before: hearts, stars, plays and a playlist with a song twice", was[0][song["Alpha"]][0] and was[0][song["Bravo"]][1] == 4 and was[0][song["Charlie"]][2] == 3 and was[1] == order and one["heart"] and one["stars"] == 5, (was, one))
check("Navidrome gives the songs of one album, and of one folder", len(albums.nd_songs(album_id=number(low))) == 4 == len(albums.nd_songs(path="Kites/(1999) Low Tide/")), albums.nd_songs(path="Kites/(1999) Low Tide/"))
check("an album by Navidrome's number, and one that isn't there", ask("api/album/" + number(low))[1]["aid"] == low.id and ask("api/album/nobody")[1]["why"] == "gone")


def job(what, press_):
    t = time.time()
    j = over(press_)
    took.setdefault(what, []).append(time.time() - t)
    return j


def same(what, j, title):
    a = album(title)
    now = held()
    check("%s: every song is the song it was, with its heart, stars, plays, place in the playlist and date" % what, j["state"] == "done" and now == was, (j, wrong(was[0], now[0]), now[1], order))
    check("  nothing is missing, and the job leads to the album", ld.nd_missing() == [] and j["album_id"] == number(a) and ask("api/album/" + j["album_id"])[1]["folder"] == folder(a), (j, ld.nd_missing()))
    w = whole(a)
    check("  the album keeps its heart, stars, plays and date", w == (alone if title == "Duet" else one), (w, one, alone))


before = everything(low)
j1 = job("name", press("album_set_name", id=number(low), title="High Tide", disambig="other words"))
same("another name", j1, "High Tide")
check("  its folder moved", folder(album("High Tide")) == "Kites/(1999) High Tide", folder(album("High Tide")))
same("its Undo", job("name", press("album_set_undo", job=j1["job"])), "Low Tide")
check("  every tag and file name is as it was", not wrong(before, everything(album("Low Tide"))), wrong(before, everything(album("Low Tide"))))

press("album_set_releases", id=number(low))
until(lambda: ask("api/album/%s/releases" % number(album("Low Tide")))[1]["looked"])
j2 = job("release", press("album_set_release", id=number(low), key="fake-new"))
same("imported again as another release, with other titles and places", j2, "Low Tide (Remastered)")
s = {x["id"]: (x["title"], x["trackNumber"]) for x in ld.nd_songs()}
check("  Navidrome shows the new titles and places", s[song["Alpha"]] == ("Alpha (2009)", 1) and s[song["Bravo"]] == ("Bravo (2009)", 3), s)
j3 = job("name", press("album_set_name", id=j2["album_id"], title="Low Tide (Remastered) II"))
same("a name on top of it", j3, "Low Tide (Remastered) II")
same("its Undo", job("name", press("album_set_undo", job=j3["job"])), "Low Tide (Remastered)")
same("and the Undo of the import", job("release", press("album_set_undo", job=j2["job"])), "Low Tide")
check("  every tag and file name is as it was", not wrong(before, everything(album("Low Tide"))), wrong(before, everything(album("Low Tide"))))

solo = album("Solo")
j4 = job("name", press("album_set_name", id=number(solo), title="Duet"))
same("an album without MusicBrainz's numbers, another name", j4, "Duet")
j = job("name", press("album_set_undo", job=j4["job"]))
check("  and its Undo", j["state"] == "done" and held() == was and ld.nd_missing() == [] and whole(album("Solo")) == alone and alone["heart"] and alone["plays"] == 1, (j, held(), was, whole(album("Solo")), alone))
ld.album_english(album("Solo").id, "Alone")
ld.nd_scan()
check("  and an English name on it, which Navidrome knows it by as well", held() == was and whole(album("Solo")) == alone, (held(), was, whole(album("Solo")), alone))
t = time.time()
msg, after = ld.album_rename(next(a.id for a in ld.LIB.albums() if a.album == "Same" and a.year == 2001), None, "blue album")
took["web"] = [time.time() - t]
check("Atlas's Rename on the web: the same", msg == "Renamed." + (" beets moved the folder to match." if "folder" in msg else "") and after == {"title": "Same", "disambig": "blue album"} and held() == was and ld.nd_missing() == [], (msg, after))

low = album("Low Tide")
check("the picture in the files is shown when the folder has none", picture(low) == ("PNG", False, 90), picture(low))
press("album_set_covers", id=number(low))
until(lambda: ask("api/album/%s/covers" % number(low))[1]["looked"])
j = job("still cover", press("album_set_cover", id=number(low), key="us-1", moving=""))
check("another still cover: Navidrome shows it, and the songs stay", j["state"] == "done" and picture(low) == ("JPEG", False, 3200) and held() == was and whole(low) == one, (j, picture(low), whole(low), one))
j = job("moving cover (a made-up film of 3 seconds)", press("album_set_cover", id=number(low), key="us-2", moving="1"))
check("a moving one: Navidrome shows that and not the still one beside it", j["state"] == "done" and picture(low) == ("WEBP", True, 600), (j, picture(low)))
over(press("album_set_undo", job=j["job"]))
check("its Undo: the still one again", picture(low) == ("JPEG", False, 3200), picture(low))
over(press("album_set_undo", job=next(x["job"] for x in ask("api/album/jobs")[1]["done"] if x["undo"] and x["kind"] == "cover")))
check("and the first: the picture in the files", picture(low) == ("PNG", False, 90) and held() == was and whole(low) == one, picture(low))
check("each time under another number of the cover, so no app keeps the old one", len(set(marks)) == 3 and marks == [*marks[:3], marks[1], marks[0]], marks)
print("  took " + ", ".join("%s %.1f s" % (k, max(v)) for k, v in took.items()))
done()
PY
code=$?
exit $code

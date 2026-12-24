"""Fills Joey's music videos: asks Vidarr for the songs they own, one at a time, and puts what comes into /videos.

Joey, Dec 23, 2026: "The goal is to autopopulate all music videos of the songs, download them from Vidarr", and "yes youtube".

- /want/want.json says what is wanted: {"songs": [{"mb": the artist's MusicBrainz id, "artist", "title"}, ...]}, the most
  wanted first. Songs that have a video aren't in it.
- Vidarr finds and downloads a video (its own checks: "official video" in the title, a picture that moves). It works by
  artist and would fetch everything by one, so nothing in it is "monitored" and its own searches are off: only what is
  asked for here is looked for.
- Vidarr keeps its files in /media, its own folder. The music folder refuses chmod, which Vidarr always does after a copy,
  so the finished file is moved to /videos here, by name first and whole at once: "Artist/Artist - Title.mp4".
- One song at a time with a pause. When YouTube refuses, the downloader is brought up to date once, and after three
  refusals in a row nothing is asked for half a day.

Runs beside Vidarr in the same app and image (docs/music-videos.md in the Atlas repo). What was asked is in
/config/fill.json. Vidarr's key is read from its own database and never printed. Standard library only.

  fill.py            for good
  fill.py once N     N songs, then stop
"""
import json
import os
import re
import shutil
import sqlite3
import subprocess
import sys
import time
import unicodedata
import urllib.error
import urllib.request

VIDARR = os.environ.get("VIDARR_URL", "http://vidarr:3434") + "/api/v1"
DB, WANT, LEDGER = "/config/vidarr.db", os.environ.get("WANT", "/want/want.json"), "/config/fill.json"
MEDIA, VIDEOS = "/media", "/videos"
YTDLP = os.environ.get("YTDLP_PATH", "/config/bin/yt-dlp")
PAUSE = int(os.environ.get("FILL_PAUSE", "20"))          # seconds between two songs
NONE_AGAIN = 90 * 86400        # a song without an official video is looked for again after this long
FAIL_AGAIN = 86400             # and one that failed after this long, at most FAILS times
FAILS = 4
DULL = 15                      # so many songs of one artist without one video: the rest of theirs wait NONE_AGAIN too
REST = 12 * 3600               # when YouTube keeps refusing
ROOM = 200 * 1024 ** 3         # stop when the disk has less left than this
KEEP = {"Download Queue Monitor", "Pending Video Deletions", "Log Cleanup", "Root Folder Health Check"}      # Vidarr's own jobs that stay on
REFUSED = re.compile(r"403|429|not a bot|sign in to confirm|too many requests|rate.?limit", re.I)


def log(*a):
    print(time.strftime("%F %T"), *a, flush=True)


def rows(q, *a):
    c = sqlite3.connect("file:%s?mode=ro" % DB, uri=True, timeout=30)
    c.row_factory = sqlite3.Row
    try:
        return [dict(r) for r in c.execute(q, a)]
    finally:
        c.close()


def api(method, path, body=None, timeout=900):
    key = rows("select apiKey from Settings where id=1")[0]["apiKey"]
    req = urllib.request.Request(VIDARR + path, method=method, data=None if body is None else json.dumps(body).encode(),
                                 headers={"x-api-key": key, **({"content-type": "application/json"} if body is not None else {})})
    with urllib.request.urlopen(req, timeout=timeout) as r:
        data = r.read()
    return json.loads(data) if data else None


def ready():
    """Vidarr's settings as this needs them. Done at every start; changes nothing that is already so."""
    while True:
        try:
            urllib.request.urlopen(VIDARR + "/health", timeout=5).read()
            break
        except OSError:
            time.sleep(5)
    api("PUT", "/config", {"liveEnabled": False, "maxConcurrentDownloads": 1, "transferMode": "move", "namingFormat": "{Artist Name}/{Artist Name} - {Video Title}"})
    if not any(f["path"] == MEDIA for f in api("GET", "/rootfolder")):
        api("POST", "/rootfolder", {"path": MEDIA})
    for t in api("GET", "/system/task"):
        if t["enabled"] and t["name"] not in KEEP:
            api("PUT", "/system/task/" + urllib.request.quote(t["name"], safe=""), {**{k: t.get(k) for k in (
                "scheduleType", "timeZone", "windowStart", "windowEnd", "continuePending", "timeOfDay" if t["scheduleType"] == "daily" else "intervalMs")},
                "enabled": False})
            log("switched off in Vidarr:", t["name"])
    return next(f["id"] for f in api("GET", "/rootfolder") if f["path"] == MEDIA), api("GET", "/qualityprofile")[0]["id"]


def read(path, other):
    try:
        with open(path, encoding="utf-8") as f:
            return json.load(f)
    except FileNotFoundError:
        return other


def keep(ledger):
    with open(LEDGER + ".tmp", "w", encoding="utf-8") as f:
        json.dump(ledger, f, ensure_ascii=False, indent=0)
    os.replace(LEDGER + ".tmp", LEDGER)


def safe(name):
    """A name a file can have, here and over the network share."""
    s = re.sub(r'[<>:"/\\|?*\x00-\x1f]', "_", unicodedata.normalize("NFC", name)).strip().rstrip(".")
    return s.encode("utf-8")[:120].decode("utf-8", "ignore").strip() or "_"


def place(path, artist, title):
    """The finished file into /videos. Copied beside its place first, so nobody ever sees half of it. Never a chmod."""
    folder = os.path.join(VIDEOS, safe(artist))
    to = os.path.join(folder, "%s - %s%s" % (safe(artist), safe(title), os.path.splitext(path)[1].lower()))
    os.makedirs(folder, exist_ok=True)
    if os.path.exists(to):
        raise OSError("there is already a file called " + os.path.basename(to))
    shutil.copyfile(path, to + ".part")
    if os.path.getsize(to + ".part") != os.path.getsize(path):
        os.remove(to + ".part")
        raise OSError("the copy is not whole")
    os.rename(to + ".part", to)
    here, stem = os.path.dirname(path), os.path.splitext(os.path.basename(path))[0]
    for n in os.listdir(here):                   # the file and what Vidarr laid beside it (.nfo, a picture)
        if n.startswith((stem + ".", stem + "-")) and here.startswith(MEDIA + os.sep):
            os.remove(os.path.join(here, n))
    return to


def artist_id(song, setup):
    got = rows("select id from Artist where musicbrainzArtistId=? and musicbrainzMatchStatus='confirmed'", song["mb"])
    return got[0]["id"] if got else api("POST", "/artist/musicbrainz/add", {"musicbrainzArtistId": song["mb"], "rootFolderId": setup[0], "qualityProfileId": setup[1]})["id"]


def video_id(aid, title):
    for v in rows("select id,title from MusicVideo where artistId=?", aid):
        if v["title"].lower() == title.lower():
            return v["id"]
    return api("POST", "/musicvideo", {"artistId": aid, "title": title, "monitored": False})["id"]


def ask(song, setup):
    """(what came of it: got, none or fail; a line about it)."""
    vid = video_id(artist_id(song, setup), song["title"])
    before = rows("select max(id) m from DownloadQueueItem")[0]["m"] or 0        # what failed earlier stays in its list
    since = (rows("select max(id) m from History")[0]["m"] or 0)
    if not rows("select 1 from MusicVideoFile where musicVideoId=?", vid):
        got = api("POST", "/musicvideo/bulk-search", {"ids": [vid]})
        if not got["grabbed"]:
            why = rows("select data from History where musicVideoId=? and id>? order by id desc limit 1", vid, since)
            d = json.loads(why[0]["data"] or "{}") if why else {}
            return "none", "%s (%s)" % (d.get("reason", "nothing on YouTube that fits"), d.get("title", "-"))
    end = time.time() + 1800
    while time.time() < end:
        f = rows("select path from MusicVideoFile where musicVideoId=?", vid)
        if f and os.path.exists(f[0]["path"]):
            return "got", place(f[0]["path"], song["artist"], song["title"])
        q = rows("select id,status,error from DownloadQueueItem where musicVideoId=? and id>? order by id desc limit 1", vid, before)
        if q and q[0]["status"] == "failed":
            shutil.rmtree("/staging/queue-%d" % q[0]["id"], ignore_errors=True)      # it is downloaded again next time
            return "fail", (q[0]["error"] or "failed")[-300:]
        if f and not q:
            return "fail", "Vidarr says it has the file, but it isn't there"
        time.sleep(3)
    return "fail", "it took too long"


def dull(ledger, now):
    """The artists none of whose songs turned out to have a video, after DULL of them."""
    none, got = {}, set()
    for k, v in ledger.items():
        mb = k.split("|", 1)[0]
        if v["what"] == "got":
            got.add(mb)
        elif v["what"] == "none" and now - v["at"] <= NONE_AGAIN:
            none[mb] = none.get(mb, 0) + 1
    return {mb for mb, n in none.items() if n >= DULL and mb not in got}


def due(song, ledger, now):
    was = ledger.get(song["mb"] + "|" + song["title"].lower())
    if not was:
        return True
    if was["what"] == "fail":
        return was.get("fails", 1) < FAILS and now - was["at"] > FAIL_AGAIN
    return now - was["at"] > NONE_AGAIN           # "got" as well: it is only wanted again when the file went


def update():
    r = subprocess.run([YTDLP, "-U"], capture_output=True, text=True, timeout=300)
    log("downloader:", (r.stdout + r.stderr).strip().splitlines()[-1][:200] if (r.stdout + r.stderr).strip() else r.returncode)


def main(most=None):
    setup, refused, done, fresh = ready(), 0, 0, 0
    while most is None or done < most:
        now, ledger = time.time(), read(LEDGER, {})
        if now - fresh > 7 * 86400:
            fresh = now
            update()
        if shutil.disk_usage(VIDEOS).free < ROOM:
            log("less than %d GB free, waiting" % (ROOM // 1024 ** 3))
            time.sleep(3600)
            continue
        skip = dull(ledger, now)
        song = next((s for s in read(WANT, {}).get("songs") or [] if s["mb"] not in skip and due(s, ledger, now)), None)
        if not song:
            if most is not None:
                break
            time.sleep(600)
            continue
        try:
            what, line = ask(song, setup)
        except urllib.error.HTTPError as e:
            what, line = "fail", "Vidarr said %d: %s" % (e.code, e.read().decode("utf-8", "replace")[:200])
        except (OSError, sqlite3.Error, KeyError, ValueError) as e:
            what, line = "fail", "%s: %s" % (type(e).__name__, e)
        k = song["mb"] + "|" + song["title"].lower()
        ledger[k] = {"what": what, "at": int(time.time()), "line": line[:300], **({"fails": ledger.get(k, {}).get("fails", 0) + 1} if what == "fail" else {})}
        keep(ledger)
        log("%-4s %s - %s: %s" % (what, song["artist"], song["title"], line))
        done += 1
        refused = refused + 1 if what == "fail" and REFUSED.search(line) else 0
        if refused == 1:
            update()
        elif refused >= 3:
            log("YouTube keeps refusing: a rest")
            refused = 0
            if most is not None:
                break
            time.sleep(REST)
        time.sleep(PAUSE)
    log("done:", done)


if __name__ == "__main__":
    main(int(sys.argv[2]) if sys.argv[1:2] == ["once"] else None)

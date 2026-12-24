"""Fills Joey's music videos: asks Vidarr for the songs they own, one at a time, and puts what comes into /videos.

Joey, Dec 23, 2026: "The goal is to autopopulate all music videos of the songs, download them from Vidarr", and "yes youtube".

- /want/want.json says what is wanted: {"songs": [{"mb": the artist's MusicBrainz id, "artist", "title"}, ...]}, the most
  wanted first. Songs that have a video aren't in it.
- Which video is a song's is decided here (fitting): one called its official video, from a verified channel or one with the
  artist's name, or one on the artist's own verified channel called just "Artist - Title". Vidarr's own search takes only the first kind, so it passes over Radiohead's Creep,
  and it reads no letters but Latin ones.
- Vidarr downloads it and turns away what doesn't move (an album cover with sound). It works by artist and would fetch
  everything by one, so nothing in it is "monitored" and its own searches are off.
- Vidarr keeps its files in /media, its own folder. The music folder refuses chmod, which Vidarr always does after a copy,
  so the finished file is moved to /videos here, by name first and whole at once: "Artist/Artist - Title.mp4".
- One song at a time with a pause. When YouTube refuses, the downloader is brought up to date once, and after three
  refusals in a row nothing is asked for half a day.

Runs beside Vidarr in the same app and image (docs/music-videos.md in the Atlas repo). What was asked is in
/config/fill.json, and where it is right now in /want/progress.json, for Atlas's Videos page. Vidarr's key is read from its own database and never printed. Standard library only.

  fill.py            for good
  fill.py once N     N songs, then stop
"""
import hashlib
import json
import os
import re
import shutil
import sqlite3
import struct
import subprocess
import sys
import time
import unicodedata
import urllib.error
import urllib.request

VIDARR = os.environ.get("VIDARR_URL", "http://vidarr:3434") + "/api/v1"
DB, WANT, LEDGER = "/config/vidarr.db", os.environ.get("WANT", "/want/want.json"), "/config/fill.json"
PROGRESS = os.path.join(os.path.dirname(WANT), "progress.json")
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
OFFICIAL = re.compile(r"official\s+(?:music\s+)?video|официальн\w*\s+(?:клип|видео)|官方|公式|공식|\bM/?V\b", re.I)
OTHER = re.compile(r"\blive\b|lyric|\bcover\b|visuali[sz]er|\baudio\b|karaoke|remix|teaser|trailer|reaction|making of|slowed|sped up|instrumental|"
                   r"концерт|кавер|текст|караоке|ライブ|歌詞|カラオケ|现场|現場|歌词|伴奏|翻唱|라이브|가사", re.I)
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


def write(path, what):
    with open(path + ".tmp", "w", encoding="utf-8") as f:
        json.dump(what, f, ensure_ascii=False, indent=0)
    os.replace(path + ".tmp", path)


def keep(ledger):
    write(LEDGER, ledger)


def again(row):
    """When a song is looked for once more, or 0 for never."""
    if row["what"] == "fail":
        return row["at"] + FAIL_AGAIN if row.get("fails", 1) < FAILS else 0
    return row["at"] + NONE_AGAIN if row["what"] == "none" else 0


def tell(state, ledger, waiting, song=None, until=0):
    """Where this is, for Atlas's Videos page: state is "work", "idle" (everything has been tried), "rest" (YouTube keeps
    refusing, until then) or "full" (the disk). It must never stop the work itself."""
    try:
        write(PROGRESS, {"v": 1, "at": int(time.time()), "state": state, "now": song, "until": int(until), "left": len(waiting), "next": waiting[:12],
                         "songs": [{"key": k, "what": r["what"], "at": r["at"], "again": again(r), "line": r["line"] if r["what"] != "got" else ""}
                                   for k, r in ledger.items()]})
    except OSError as e:
        log("couldn't write the progress:", e)


def safe(name):
    """A name a file can have, here and over the network share."""
    s = re.sub(r'[<>:"/\\|?*\x00-\x1f]', "_", unicodedata.normalize("NFC", name)).strip().rstrip(".")
    return s.encode("utf-8")[:120].decode("utf-8", "ignore").strip() or "_"


def boxes(b, at, end):
    """The boxes of an MP4 between two places: (kind, where it starts, where its content starts, where it ends)."""
    while at + 8 <= end:
        size, kind, head = *struct.unpack(">I4s", b[at:at + 8]), 8
        if size == 1:
            size, head = struct.unpack(">Q", b[at + 8:at + 16])[0], 16
        elif size == 0:
            size = end - at
        if size < head or at + size > end:
            return
        yield kind, at, at + head, at + size
        at += size


def true_starts(path):
    """YouTube's H.264 marks pictures as places to jump to that lean on the pictures before them (open GOPs: of 90 marked, 46
    can stand alone). A strict decoder, WebKit's for one, gives up when it lands there. This takes those out of the file's
    list of places (stss); picture and sound stay as they are, and so does the file's size. Returns (marked, left)."""
    with open(path, "r+b") as f:
        at, size, moov = 0, os.path.getsize(path), None
        while at + 8 <= size and moov is None:
            f.seek(at)
            n, kind = struct.unpack(">I4s", f.read(8))
            head = 8
            if n == 1:
                n, head = struct.unpack(">Q", f.read(8))[0], 16
            n = n or size - at
            if kind == b"moov":
                f.seek(at + head)
                moov, base = f.read(n - head), at + head
            at += n
        if moov is None:
            return 0, 0
        for kind, _, a, z in boxes(moov, 0, len(moov)):
            if kind != b"trak":
                continue
            inner, todo = {}, [(a, z)]
            while todo:
                for k, s, x, y in boxes(moov, *todo.pop()):
                    inner[k] = (s, x, y)
                    if k in (b"mdia", b"minf", b"stbl"):
                        todo.append((x, y))
            if b"stss" not in inner or b"stsd" not in inner:
                continue
            t = inner[b"stsd"][1]
            if moov[t + 12:t + 16] not in (b"avc1", b"avc3"):
                return 0, 0
            avcc = moov.find(b"avcC", t, inner[b"stsd"][2])
            length = (moov[avcc + 8] & 3) + 1
            starts, x, end = [], inner[b"stss"][1], inner[b"stss"][2]
            count = struct.unpack(">I", moov[x + 4:x + 8])[0]
            starts = struct.unpack(">%dI" % count, moov[x + 8:x + 8 + 4 * count])
            x = inner[b"stsz"][1]
            same, n = struct.unpack(">II", moov[x + 4:x + 12])
            sizes = [same] * n if same else struct.unpack(">%dI" % n, moov[x + 12:x + 12 + 4 * n])
            wide = b"co64" in inner
            x = inner[b"co64" if wide else b"stco"][1]
            n = struct.unpack(">I", moov[x + 4:x + 8])[0]
            chunks = struct.unpack(">%d%s" % (n, "Q" if wide else "I"), moov[x + 8:x + 8 + (8 if wide else 4) * n])
            x = inner[b"stsc"][1]
            n = struct.unpack(">I", moov[x + 4:x + 8])[0]
            runs = [struct.unpack(">III", moov[x + 8 + 12 * i:x + 20 + 12 * i]) for i in range(n)]
            where, sample = [], 0
            for i, (first, per, _) in enumerate(runs):
                for c in range(first - 1, runs[i + 1][0] - 1 if i + 1 < len(runs) else len(chunks)):
                    p = chunks[c]
                    for _ in range(per):
                        if sample < len(sizes):
                            where.append(p)
                            p += sizes[sample]
                            sample += 1
            good = []
            for s in starts:
                f.seek(where[s - 1])
                data, p = f.read(min(sizes[s - 1], 65536)), 0
                while p + length < len(data):
                    kind2 = data[p + length] & 31
                    if kind2 in (1, 2, 5):                  # the first piece of picture: 5 stands alone
                        if kind2 == 5:
                            good.append(s)
                        break
                    p += length + int.from_bytes(data[p:p + length], "big")
            if not good or len(good) == count:
                return count, count
            if len(good) == count - 1:                      # the space left over must hold a box of its own (8 bytes)
                if len(good) < 2:
                    return count, count
                good.pop()
            start = inner[b"stss"][0]
            new = struct.pack(">I4sII", 16 + 4 * len(good), b"stss", 0, len(good)) + struct.pack(">%dI" % len(good), *good)
            rest = end - start - len(new)
            f.seek(base + start)
            f.write(new + struct.pack(">I4s", rest, b"free") + bytes(rest - 8))
            return count, len(good)
    return 0, 0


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
    try:
        true_starts(to + ".part")
    except (struct.error, IndexError, KeyError) as e:       # it plays all the same
        log("couldn't read the places to jump to in", os.path.basename(to), type(e).__name__)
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


CYRILLIC = dict(zip("абвгдеёжзийклмнопрстуфхцчшщъыьэюяіїєґ", ("a b v g d e e zh z i y k l m n o p r s t u f kh ts ch sh shch - y - e yu ya i yi ye g").split()))
OWN = ("", "vevo", "official", "music", "band", "tv", "officialvevo", "channel")      # what an artist's own channel may add to the name


def fold(s):
    s = "".join(c for c in unicodedata.normalize("NFKD", s.replace("&", "and")) if not unicodedata.combining(c)).lower()
    return re.sub(r"[\W_]+", "", s)


def spelled(name):
    """A name folded, and in Latin letters where it is Cyrillic: "Судно" is "Sudno" on the band's own channel."""
    latin = "".join(CYRILLIC.get(c, c).replace("-", "") if c in CYRILLIC else c for c in unicodedata.normalize("NFC", name).lower())
    return [x for x in dict.fromkeys((fold(name), fold(latin))) if x]


def fitting(song, found):
    """Of YouTube's answers the video of a song, or None. The artist's own channel first, then one called official, then the
    most watched."""
    good = []
    for v in found:
        name, channel = v.get("title") or "", fold(v.get("channel") or v.get("uploader") or "")
        if OTHER.search(name) or not 60 <= (v.get("duration") or 0) <= 900:
            continue
        sure, theirs = bool(v.get("channel_is_verified")), any(channel == a + x for a in spelled(song["artist"]) for x in OWN)
        if not (sure or theirs):                 # anybody can call an upload the official video
            continue
        own = sure and theirs
        whole, bare = fold(name), fold(re.sub(r"[(\[][^()\[\]]*[)\]]", " ", name))
        for a in spelled(song["artist"]):
            for t in spelled(re.sub(r"[(\[][^()\[\]]*[)\]]", " ", song["title"]).strip() or song["title"]):
                official = bool(OFFICIAL.search(name)) and t in whole.replace(a, "", 1) and (a in whole or a in channel)
                if official or own and bare in (a + t, t + a):
                    good.append((own, official, v.get("view_count") or 0, v["id"], name))
    return max(good)[3:] if good else None


def look(song):
    """YouTube's first answers to artist and title, and the one that fits."""
    r = subprocess.run([YTDLP, "--js-runtimes", "node:/usr/local/bin/node", "--flat-playlist", "--dump-json",
                        "ytsearch8:%s %s official video" % (song["artist"], song["title"])], capture_output=True, text=True, timeout=180)
    if r.returncode:
        raise OSError("the search failed: " + (r.stderr.strip().splitlines() or ["?"])[-1][:200])
    return fitting(song, [json.loads(x) for x in r.stdout.splitlines() if x.startswith("{")])


def ask(song, setup):
    """(what came of it: got, none or fail; a line about it)."""
    found = look(song)
    if not found:
        return "none", "nothing on YouTube that is surely its video"
    aid = artist_id(song, setup)
    known = rows("select id from MusicVideo where youtubeVideoId=?", found[0])       # Vidarr reads the artist's channel and may list it already
    # else Vidarr's name for it is only its own: two titles without Latin letters would be the same one to it
    vid = known[0]["id"] if known else video_id(aid, song["title"] if song["title"].isascii() else "song " + hashlib.sha1(song["title"].encode()).hexdigest()[:12])
    before = rows("select max(id) m from DownloadQueueItem")[0]["m"] or 0        # what failed earlier stays in its list
    if not any(os.path.exists(r["path"]) for r in rows("select path from MusicVideoFile where musicVideoId=?", vid)):
        if not known:
            api("PUT", "/musicvideo/%d" % vid, {"youtubeVideoId": found[0]})
        if not rows("select 1 from DownloadQueueItem where musicVideoId=? and status in ('queued', 'downloading', 'importing')", vid):
            api("POST", "/musicvideo/%d/grab" % vid)
        else:
            before = 0                                      # it was under way when this was started again: wait for that one
    end = time.time() + 1800
    while time.time() < end:
        f = rows("select path from MusicVideoFile where musicVideoId=?", vid)
        if f and os.path.exists(f[0]["path"]):
            return "got", place(f[0]["path"], song["artist"], song["title"])
        q = rows("select id,status,error from DownloadQueueItem where musicVideoId=? and id>? order by id desc limit 1", vid, before)
        if q and q[0]["status"] == "failed":
            shutil.rmtree("/staging/queue-%d" % q[0]["id"], ignore_errors=True)      # it is downloaded again next time
            why = (q[0]["error"] or "failed")[-300:]
            return ("none" if re.search(r"static|no video stream", why) else "fail"), "%s: %s" % (found[1], why)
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
    setup, refused, done, fresh, busy = ready(), 0, 0, 0, 0
    while most is None or done < most:
        now, ledger = time.time(), read(LEDGER, {})
        if now - fresh > 7 * 86400:
            fresh = now
            update()
        skip = dull(ledger, now)
        waiting = [s for s in read(WANT, {}).get("songs") or [] if s["mb"] not in skip and due(s, ledger, now)]
        if shutil.disk_usage(VIDEOS).free < ROOM:
            log("less than %d GB free, waiting" % (ROOM // 1024 ** 3))
            tell("full", ledger, waiting)
            time.sleep(1800)
            continue
        if not waiting:
            tell("idle", ledger, waiting)
            if most is not None:
                break
            time.sleep(600)
            continue
        song = waiting.pop(0)
        tell("work", ledger, waiting, song)
        try:
            what, line = ask(song, setup)
        except urllib.error.HTTPError as e:
            what, line = "fail", "Vidarr said %d: %s" % (e.code, e.read().decode("utf-8", "replace")[:200])
            if "MusicBrainz" in line and busy < 20:         # it is only busy: the same song again in a moment, not a try of its own
                busy += 1
                time.sleep(90)
                continue
        except (OSError, sqlite3.Error, KeyError, ValueError) as e:
            what, line = "fail", "%s: %s" % (type(e).__name__, e)
        k = song["mb"] + "|" + song["title"].lower()
        ledger[k] = {"what": what, "at": int(time.time()), "line": line[:300], **({"fails": ledger.get(k, {}).get("fails", 0) + 1} if what == "fail" else {})}
        keep(ledger)
        log("%-4s %s - %s: %s" % (what, song["artist"], song["title"], line))
        done, busy = done + 1, 0
        refused = refused + 1 if what == "fail" and REFUSED.search(line) else 0
        if refused == 1:
            update()
        elif refused >= 3:
            log("YouTube keeps refusing: a rest")
            refused = 0
            if most is not None:
                break
            tell("rest", ledger, waiting, until=time.time() + REST)
            time.sleep(REST)
        time.sleep(PAUSE)
    log("done:", done)


if __name__ == "__main__":
    main(int(sys.argv[2]) if sys.argv[1:2] == ["once"] else None)

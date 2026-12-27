"""Music videos: which song has one, and the file itself (musicvid1).

Joey, Dec 23, 2026: "also add Apple Music like music video integration that will be supplied through ATLAS web". The plan
and what was found out before it are in docs/music-videos.md.

- The videos are files in one plain folder, /music/videos (on the NAS /mnt/Main/media/Music/videos). Atlas only reads it
  and does not care who filled it. No folder, or an empty one, means no videos, never an error.
- A file belongs to a song when its name says the artist and the title: "Artist - Title.mp4", or "Title.mp4" in a folder
  named after the artist, with whatever a download adds ("(Official Video) [1080p]", a YouTube id, a track number).
- A wrong video is worse than none. What says live, remix, lyric, visualizer, cover, making of... only fits a song that
  says the same, and "(Madlib remix)" is not "(Jake One remix)". Songs on a live album count as live.
- Only what Safari and the desktop app can play is offered: MP4 with H.264 or HEVC and AAC. That is read out of the file's
  own header. Every file that is not used says why, in "left" of GET api/videos.

  GET api/videos          {mark, songs: {"<Navidrome song id>": "file"}, left: [{name, why}]}; ?by=t: Atlas's own song keys
  GET api/videos/progress how far the helper beside Vidarr is, every video there is, and the songs without one (Videos.progress)
  GET api/video/<id>      {file: {name, called, seconds, width, height, at} or null, tube: null}; either kind of id. at: where
                          the song is in it, [[second of the song, second of the video]]; [] when it has another cut, null
                          while the two were not compared yet
  GET videos/<name>       the file, or a part of it (Range). The name changes when the file does, so it can be kept.
  GET videos/<name>.jpg   a still picture of it (the name without .mp4), at most 960 px wide; 404 while there is none
  POST api/video          {action: "wrong", song, which: "file", name}: not offered for this song again, on any album it is on;
                          "right" with the same fields takes that back. Both answer like GET api/video/<id>.

"tube" was meant for YouTube's player and is always null: Joey wants none (Dec 23). The files come from Vidarr, an app of
its own, which a small helper (vidarr/fill.py) asks for the songs in video-want/want.json, one after another. That list is
all Atlas does for it, and nothing here goes to the internet. Standard library only.
"""
import array
import hashlib
import json
import math
import os
import re
import struct
import subprocess
import sys
import threading
import time
import traceback
from operator import mul

EVERY = 600                       # look at the folder this often, and after each build
VIDEOS_V = 1                      # raise it when what is read out of a file changes: every file is then read again
NAME = re.compile(r"[0-9a-f]{20}\.mp4")
STILL = re.compile(r"[0-9a-f]{20}\.jpg")
STILL_AT = (0.2, 0.28, 0.37, 0.45, 0.52, 0.6)     # where in the video to look for one: a fixed place can be all white, or black
STILL_WIDE = 960
SYNC_V = 1                        # raise it when places() finds other places: every pair is then compared again
SYNC_RATE, SYNC_BANDS, SYNC_GOOD = 20, ((60, 250), (250, 1000), (1000, 3500)), 0.55
PLAYS = (".mp4", ".m4v", ".mov")
OTHERS = (".mkv", ".webm", ".avi", ".wmv", ".flv", ".ts", ".m2ts", ".mpg", ".mpeg", ".vob", ".ogv", ".3gp")
PICTURE = {"avc1": "H.264", "avc3": "H.264", "hvc1": "HEVC"}
KNOWN = {"hev1": "HEVC in the form Safari refuses (hev1)", "av01": "AV1", "vp09": "VP9", "vp08": "VP8", "mp4v": "old MPEG-4"}
MOST_INDEX = 64 * 1024 * 1024     # no file's index (moov) is bigger

# ---------------------------------------------------------------- what a name says

# Words that make it another recording, or not the music video. The same one has to be on both sides.
MARKS = (("live", r"live|unplugged|in concert|concert|sessions?|performance|performs"), ("remix", r"remix(?:ed)?|rmx|mix|bootleg|mashup|flip"),
         ("lyric", r"lyrics?|letra"), ("visualizer", r"visuali[sz]ers?|visuals?"), ("cover", r"cover(?:ed)?|tribute"),
         ("acoustic", r"acoustic|stripped|piano version"), ("instrumental", r"instrumental|karaoke"), ("demo", r"demo"),
         ("making of", r"making of|behind the scenes|bts|b-roll|interview|reaction|teaser|trailer|preview|tutorial|commentary|outtakes?"),
         ("audio", r"audio"), ("speed", r"slowed|sped up|speed up|nightcore|reverb|8d"))
MARKS = tuple((name, re.compile(r"\b(?:%s)\b" % words, re.I)) for name, words in MARKS)
# Words that say nothing about which recording it is.
PLAIN = re.compile(r"\b(?:the|official(?:ly)?|music|video(?:clip)?|clip|mv|m/v|hd|hq|uhd|4k|8k|\d{3,4}[pi]|\d{2,3}\s?fps|hdr|(?:4k\s)?upgrade|restored|"
                   r"remaster(?:ed)?|explicit|clean|uncensored|censored|dirty|mono|stereo|bonus|track|deluxe|edition|expanded|anniversary|"
                   r"single|album|radio|edit|version|original|full|film|short film|vevo|h\.?26[45]|x26[45]|hevc|avc|aac|web-?(?:dl|rip)?|us|uk|(?:19|20)\d\d)\b", re.I)
GUEST = re.compile(r"^\s*(?:feat|ft|featuring|with|prod|dir|directed)\b", re.I)
GUEST_TAIL = re.compile(r"\s+(?:feat|ft|featuring)\b\.?\s.*$", re.I)
SMALL = {"at", "in", "on", "from", "the", "a", "an", "of", "for", "by", "and", "to", "de", "la", "el",
         "theatre", "theater", "hall", "arena", "stadium", "festival", "fest", "studio", "studios", "tour", "show", "tv", "club", "park", "street"}
PART = re.compile(r"\b(?:intro|outro|interlude|reprise|skit|part|pt|movement|vol)\b", re.I)
GROUP = re.compile(r"[(\[{]([^()\[\]{}]*)[)\]}]")
DASH = re.compile(r"\s+[-–—]\s+")
TUBE_ID = re.compile(r"\s*\[([A-Za-z0-9_-]{11})\]\s*$")
KIND_TAIL = re.compile(r"-(video|live|lyrics|concert|interview|behindthescenes|scene|short|trailer)$", re.I)   # Plex's and Lidarr's endings
ALBUM_LIVE = re.compile(r"\blive\s+(?:at|in|from|on)\b|[(\[]live\b|\blive$|\bunplugged\b|\bin concert\b", re.I)
MB_ID = re.compile(r"[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}")
QUIET = 45 * 60                   # a helper that wrote nothing for this long isn't running (a song takes it half an hour at most)
SHORTEST = 60                     # a song under a minute has no video worth looking for
NOBODY = {"variousartists", "various", "va", "unknown", "unknownartist"}


def dressing(s):
    """What a piece of a title in brackets or after a dash says: None when it belongs to the title itself, else (marks,
    the words that tell one live take or remix from another)."""
    if GUEST.match(s) and not re.search(r"\blyrics?\b", s, re.I):        # "(with lyrics)" is no guest
        return set(), set()
    marks, rest = set(), PLAIN.sub(" ", s)
    for name, words in MARKS:
        if words.search(s):
            marks.add(name)
            rest = words.sub(" ", rest)
    words = {w for w in re.findall(r"[^\W_]+", rest.lower()) if w not in SMALL and not w.isdigit()}
    return None if words and not marks else (marks, words)


def read_title(title, fold):
    """(the title itself, folded; its marks; the words beside them)."""
    marks, words = set(), set()

    def take(got):
        marks.update(got[0])
        words.update(got[1])

    def group(m):
        got = dressing(m.group(1))
        if got is None:
            return m.group(0)
        take(got)
        return " "
    s, before = title, None
    while s != before:                       # the innermost brackets first
        before, s = s, GROUP.sub(group, s)
    s = GUEST_TAIL.sub("", s)
    bits = DASH.split(s)
    while len(bits) > 1:
        got = dressing(bits[-1])
        if got is None:
            break
        take(got)
        bits.pop()
    s = " - ".join(bits).strip()
    # "Title Official Music Video", without brackets
    s = re.sub(r"\s+(?:official\s+)?(?:music\s+)?video(?:\s+(?:hd|hq|4k))*\s*$|\s+(?:hd|hq|4k|\d{3,4}p)\s*$", "", s, flags=re.I) or s
    return (fold(s) if re.search(r"\w", s) else ""), marks, words


def fits(video, song):
    """Whether two readings are the same recording: the same marks, and for a live take or a remix the same one."""
    return video[0] == song[0] and video[1] == song[1] and (not video[1] or not (video[2] or song[2]) or bool(video[2] & song[2]))


def read_name(rel, fold):
    """The (artist, title reading) pairs a file's place can mean, the likeliest first."""
    parts = rel.split("/")
    stem = os.path.splitext(parts[-1])[0]
    if " " not in stem:
        stem = stem.replace("_", " ")
    m = TUBE_ID.search(stem)
    if m and dressing(m.group(1)) is None:
        stem = stem[:m.start()]
    stem = KIND_TAIL.sub(lambda k: " (%s)" % re.sub("behindthescenes", "behind the scenes", k.group(1), flags=re.I), stem)
    folders = [re.sub(r"\s*[(\[][^()\[\]]*[)\]]\s*$", "", p) or p for p in reversed(parts[:-1])]
    bare = re.sub(r"^\d{1,3}(?:-\d{1,3})?\s*[-._ ]\s*(?=\S)", "", stem)          # a track number in front
    out, seen = [], set()

    def add(artist, title):
        a, t = fold(artist) if re.search(r"\w", artist) else "", read_title(title, fold)
        key = (a, t[0], tuple(sorted(t[1])))
        if a and a not in NOBODY and t[0] and key not in seen:
            seen.add(key)
            out.append((a, t))
    for s in dict.fromkeys((stem, bare)):
        cuts = list(DASH.finditer(s))
        for c in cuts:
            who, title = s[:c.start()].strip(), s[c.end():].strip()
            for a in dict.fromkeys((who, first_name(who))):
                add(a, title)
        for f in folders:
            add(f, s)
    return out


def first_name(who):
    """The artist in front: "LCD Soundsystem feat. Somebody", "Gorillaz, De La Soul"."""
    who = re.split(r"\s+(?:feat|ft|featuring|with|x|vs)\b\.?\s+", who, maxsplit=1, flags=re.I)[0]
    return re.split(r"\s*(?:,|;|&|•)\s+", who, maxsplit=1)[0].strip() or who


# ---------------------------------------------------------------- what is in a file

class Unfit(Exception):
    """This file is not offered, and the reason in words."""


def boxes(buf, at, end):
    """The boxes of an MP4 between two places: (kind, where its content starts, where it ends)."""
    while at + 8 <= end:
        size, kind = struct.unpack(">I4s", buf[at:at + 8])
        head = 8
        if size == 1 and at + 16 <= end:
            size, head = struct.unpack(">Q", buf[at + 8:at + 16])[0], 16
        elif size == 0:
            size = end - at
        if size < head or at + size > end:
            return
        yield kind.decode("latin-1"), at + head, at + size
        at += size


def probe(path):
    """{seconds, width, height} of an MP4 that will play, out of its own index. Unfit otherwise."""
    size, moov, data = os.path.getsize(path), None, False
    with open(path, "rb") as f:
        at = 0
        while at < size:
            f.seek(at)
            head = f.read(16)
            if len(head) < 8:
                raise Unfit("it isn't all there yet")
            n, kind = struct.unpack(">I4s", head[:8])
            skip = 8
            if n == 1 and len(head) == 16:
                n, skip = struct.unpack(">Q", head[8:])[0], 16
            elif n == 0:
                n = size - at
            if not at and kind not in (b"ftyp", b"moov", b"mdat", b"free", b"skip", b"wide", b"pnot", b"styp"):
                raise Unfit("it isn't an MP4 inside")
            if n < skip or at + n > size:
                raise Unfit("it isn't all there yet")
            data = data or kind == b"mdat"
            if kind == b"moov" and moov is None:
                if n > MOST_INDEX:
                    raise Unfit("its index is too big to be right")
                f.seek(at + skip)
                moov = f.read(n - skip)
            at += n
    if moov is None or not data:
        raise Unfit("it isn't all there yet")
    out, picture, sound = {"seconds": 0, "width": 0, "height": 0}, None, None
    for kind, a, z in boxes(moov, 0, len(moov)):
        if kind == "mvhd":
            out["seconds"] = clock(moov, a)
        elif kind == "mvex":
            for k, x, _ in boxes(moov, a, z):
                if k == "mehd" and not out["seconds"]:
                    out["fragments"] = struct.unpack(">Q", moov[x + 4:x + 12])[0] if moov[x] else struct.unpack(">I", moov[x + 4:x + 8])[0]
        elif kind == "trak":
            what, codec, wide, high = track(moov, a, z)
            if what == "vide" and picture is None:
                picture, out["width"], out["height"] = codec, wide, high
            elif what == "soun" and sound is None:
                sound = codec
    if out.pop("fragments", None) and not out["seconds"]:
        raise Unfit("it is in fragments and has to be repacked")
    if picture is None:
        raise Unfit("there is no picture in it")
    if picture not in PICTURE:
        raise Unfit("its picture is %s, which doesn't play everywhere" % KNOWN.get(picture, picture))
    if sound is None:
        raise Unfit("there is no sound in it")
    if sound != "mp4a":
        raise Unfit("its sound is %s, which doesn't play everywhere" % sound.strip())
    if out["seconds"] <= 0:
        raise Unfit("it doesn't say how long it is")
    return out


def clock(b, a):
    """The length a movie's header (mvhd) gives, in seconds."""
    scale, length = struct.unpack(">IQ", b[a + 20:a + 32]) if b[a] else struct.unpack(">II", b[a + 12:a + 20])
    return round(length / scale, 1) if scale and length not in (0xffffffff, 0xffffffffffffffff) else 0


def track(b, a, z):
    """(vide or soun, its codec, width, height) of one track."""
    what = codec = ""
    wide = high = 0
    for kind, x, y in boxes(b, a, z):
        if kind == "tkhd":
            wide, high = (v >> 16 for v in struct.unpack(">II", b[y - 8:y]))
        elif kind == "mdia":
            for k, p, q in boxes(b, x, y):
                if k == "hdlr":
                    what = b[p + 8:p + 12].decode("latin-1")
                elif k == "minf":
                    for k2, r, s in boxes(b, p, q):
                        if k2 == "stbl":
                            for k3, t, _ in boxes(b, r, s):
                                if k3 == "stsd":
                                    codec = b[t + 12:t + 16].decode("latin-1")
    return what, codec, wide, high


# ---------------------------------------------------------------- the folder and the songs

def read_json(path):
    try:
        with open(path, encoding="utf-8") as f:
            got = json.load(f)
        return got if isinstance(got, dict) else {}
    except FileNotFoundError:
        return {}


def write_json(path, what):
    with open(path + ".tmp", "w", encoding="utf-8") as f:
        json.dump(what, f, ensure_ascii=False, separators=(",", ":"))
    os.replace(path + ".tmp", path)


def when(path):
    try:
        s = os.stat(path)
        return s.st_mtime_ns, s.st_size
    except OSError:
        return None


# ---- where the song is in its video (videosync1; Joey, Dec 26, 2026: "Can we have the music video play at the same (match
# waveform/audio comparison?) time as the song?"). A video has a beginning of its own, a scene in the middle, or another cut
# of the song. Both are heard as how loud three bands are, SYNC_RATE times a second. Each stretch of the song is then looked
# for in the video, first where the one before it was.

def loudness(ffmpeg, path):
    """How the loudness of each band rises and falls: a list for each, SYNC_RATE to the second."""
    size, many = 8000 // SYNC_RATE, len(SYNC_BANDS)
    graph = "[0:a:0]aformat=channel_layouts=mono,aresample=8000,asplit=%d%s;" % (many, "".join("[b%d]" % i for i in range(many)))
    for i, (low, high) in enumerate(SYNC_BANDS):
        graph += "[b%d]highpass=f=%d,lowpass=f=%d,aeval=val(0)*val(0):c=same,aformat=sample_fmts=flt[c%d];" % (i, low, high, i)
    graph += "%sjoin=inputs=%d:channel_layout=3.0[out]" % ("".join("[c%d]" % i for i in range(many)), many)
    run = subprocess.run([ffmpeg, "-nostdin", "-loglevel", "error", "-i", path, "-filter_complex", graph, "-map", "[out]", "-f", "f32le", "-"],
                         stdin=subprocess.DEVNULL, capture_output=True, timeout=300)
    if run.returncode:
        raise RuntimeError(run.stderr.decode("utf-8", "replace").strip()[-200:])
    held, out = array.array("f"), []
    held.frombytes(run.stdout[:len(run.stdout) // (4 * many) * 4 * many])
    for band in range(many):
        one = held[band::many]
        loud = [math.log10(1e-7 + sum(one[i:i + size]) / size) for i in range(0, len(one) - size + 1, size)]
        out.append([max(-1.0, min(1.0, b - a)) for a, b in zip(loud[:1] + loud, loud)])
    return out


def alike(song, video, at, lag, long):
    """How alike a stretch of the song is to the video `lag` steps further on: -1 to 1."""
    both = one = other = 0.0
    for a, b in zip(song, video):
        a, b = a[at:at + long], b[at + lag:at + lag + long]
        both += sum(map(mul, a, b))
        one += sum(map(mul, a, a))
        other += sum(map(mul, b, b))
    return both / math.sqrt(one * other) if one > 0 and other > 0 else 0.0


def places(song, video):
    """[[second of the song, second of the video]]: from each on, the two run along together. [] when the video has
    another recording, or too little of this one."""
    long, step, ends, runs, lag = 12 * SYNC_RATE, 6 * SYNC_RATE, len(video[0]), [], None
    for at in range(0, len(song[0]) - long + 1, step):
        fit = lambda lags: max(((alike(song, video, at, n, long), n) for n in lags if 0 <= at + n <= ends - long), default=(0.0, 0))
        best = fit((lag - 1, lag, lag + 1)) if lag is not None else (0.0, 0)
        if best[0] < SYNC_GOOD:
            best = fit(range(-at, ends - long - at + 1))
        if best[0] < SYNC_GOOD:
            continue
        if not runs or abs(best[1] - runs[-1][-1][1]) > 2:
            runs.append([])
        runs[-1].append((at, best[1]))
        lag = best[1]
    # A beat that repeats fits in more than one place: a run that fits where a longer one is belongs there.
    for i, run in enumerate(runs):
        for beside in sorted((r for r in runs if len(r) > len(run)), key=len, reverse=True):
            n = beside[0][1] if beside[0][0] > run[0][0] else beside[-1][1]
            if all(0 <= at + n <= ends - long and alike(song, video, at, n, long) >= SYNC_GOOD for at, _ in run):
                runs[i] = [(at, n) for at, _ in run]
                break
    # One stretch by itself is a chorus that sounds like another one. And neither of the two ever goes back.
    kept, on = [], lambda run: not kept or sum(run[0]) >= sum(kept[-1][-1]) + step / 2
    for run in (r for r in runs if len(r) > 1):
        while not on(run) and len(kept[-1]) < len(run):
            kept.pop()
        if on(run):
            kept.append(run)
    if sum(map(len, kept)) * step < 0.4 * min(len(song[0]), ends):
        return []
    out, lag = [], None
    for run in kept:
        for at, n in run:
            if lag is None or abs(n - lag) > 1:
                back = min(at, at + n) if lag is None else 0         # what comes before the first stretch goes along with it
                out.append([round((at - back) / SYNC_RATE, 2), round((at + n - back) / SYNC_RATE, 2)])
                lag = n
    return out


class Videos:
    def __init__(self, home, folder, fold, log=print, ffmpeg="", music=""):
        self.music, self.at_file, self.at = music, os.path.join(home, "videos-at.json"), None
        self.ffmpeg, self.stills, self.no_still = ffmpeg, os.path.join(home, "video-stills"), set()
        self.home, self.folder, self.fold, self.log = home, folder, fold, log
        self.kept, self.no = os.path.join(home, "videos.json"), os.path.join(home, "videos-wrong.json")
        self.lib, self.match = os.path.join(home, "lib.json"), os.path.join(home, "match.json")
        self.lock, self.bell = threading.RLock(), threading.Event()
        self.files = None              # {place in the folder: {size, at, name, seconds, width, height} or {size, at, why}}
        self.songs_at, self.songs, self.ids = None, {}, {}
        self.seen, self.told, self.last_wrong, self.wanted, self.by_song = None, "", {}, None, None
        self.want_file, self.told_file = (os.path.join(home, "video-want", n) for n in ("want.json", "progress.json"))

    # ---- the files

    def scan(self):
        """Look at the folder. Only a file that is new or changed is opened."""
        with self.lock:
            if self.files is None:
                try:
                    old = read_json(self.kept)
                except (OSError, ValueError):
                    old = {}
                self.files = old.get("files") or {} if old.get("v") == VIDEOS_V else {}
            now, root = {}, os.path.realpath(self.folder)
            for at, dirs, names in os.walk(root):
                dirs[:] = sorted(d for d in dirs if d[0] not in ".@#")
                for n in sorted(names):
                    ext, path = os.path.splitext(n)[1].lower(), os.path.join(at, n)
                    if n[0] == "." or ext not in PLAYS + OTHERS or os.path.islink(path):
                        continue
                    st = when(path)
                    if st is None:
                        continue
                    rel = os.path.relpath(path, root)
                    was = self.files.get(rel)
                    if was and (was["at"], was["size"]) == st and was.get("why") != "it can't be read":
                        now[rel] = was
                        continue
                    row = {"at": st[0], "size": st[1]}
                    if ext in OTHERS:
                        row["why"] = "it is %s, which has to be repacked as MP4" % ext[1:].upper()
                    else:
                        try:
                            row.update(probe(path))
                            row["name"] = hashlib.sha1(("%s|%d|%d" % (rel, st[0], st[1])).encode("utf-8", "replace")).hexdigest()[:20] + ".mp4"
                        except Unfit as e:
                            row["why"] = str(e)
                        except (OSError, struct.error, IndexError):
                            row["why"] = "it can't be read"
                    now[rel] = row
            if now != self.files:
                self.files, self.seen = now, None
                if now or os.path.exists(self.kept):
                    write_json(self.kept, {"v": VIDEOS_V, "files": now})
                self.log("videos: %d files, %d of them play" % (len(now), sum("name" in r for r in now.values())))

    def loop(self):
        while True:
            more = False
            try:
                self.scan()
                self.state()
                self.want()
                self.make_stills()
                more = self.make_places()
            except Exception:
                self.log("videos stopped\n" + traceback.format_exc())
            self.bell.wait(5 if more else EVERY)
            self.bell.clear()

    def kick(self):
        """A build is done: the songs may be others now."""
        self.bell.set()

    def make_stills(self):
        """A picture of every video that plays, for the desktop app's rows of them. Of a few places the one with the most in
        it, which is the biggest JPEG. Pictures of files that went are taken away."""
        if not os.access(self.ffmpeg, os.X_OK):
            return
        with self.lock:
            rows = {r["name"][:20] + ".jpg": (rel, r["seconds"]) for rel, r in (self.files or {}).items() if "name" in r}
        have = set(os.listdir(self.stills)) if os.path.isdir(self.stills) else set()
        for n in have - set(rows):
            os.remove(os.path.join(self.stills, n))
        for n in sorted(set(rows) - have - self.no_still):
            os.makedirs(self.stills, exist_ok=True)
            rel, seconds = rows[n]
            best, tmp = b"", os.path.join(self.stills, n + ".tmp")
            for part in STILL_AT:
                run = subprocess.run(["nice", "-n", "15", self.ffmpeg, "-nostdin", "-loglevel", "error", "-ss", "%.2f" % (seconds * part),
                                      "-i", os.path.join(self.folder, rel), "-frames:v", "1", "-vf", "scale='min(%d,iw)':-2:flags=lanczos" % STILL_WIDE,
                                      "-q:v", "3", "-f", "image2pipe", "-c:v", "mjpeg", "-"], stdin=subprocess.DEVNULL, capture_output=True, timeout=120)
                if not run.returncode and len(run.stdout) > len(best):
                    best = run.stdout
            if not best:
                self.no_still.add(n)
                self.log("videos: no picture could be made of", rel)
                continue
            with open(tmp, "wb") as f:
                f.write(best)
            os.replace(tmp, os.path.join(self.stills, n))

    def read_places(self):
        if self.at is None:
            try:
                old = read_json(self.at_file)
            except (OSError, ValueError):
                old = {}
            self.at = old.get("at") or {} if old.get("v") == SYNC_V else {}
        return self.at

    def pairs(self):
        """{what a comparison is kept under: (the song's file, the video's)}, for every song with a video that plays."""
        try:
            rows = read_json(os.path.join(self.home, "songkeys.json")).get("songs") or {}
        except (OSError, ValueError):
            return {}
        with self.lock:
            both = [(key, rels[0], self.files[rels[0]]["name"]) for key, rels in self.state()["songs"].items() if rels]
        out = {}
        for key, rel, name in both:
            path = os.path.join(self.music, (rows.get(key) or {}).get("path") or "")
            st = when(path) if os.path.isfile(path) else None
            if st:
                out["%s|%s|%d|%d" % ((key, name) + st)] = (path, os.path.join(self.folder, rel))
        return out

    def compare(self, song, video):
        """places() in a process of its own, so that it holds nobody up."""
        run = subprocess.run(["nice", "-n", "15", sys.executable, os.path.abspath(__file__), self.ffmpeg, song, video], stdin=subprocess.DEVNULL, capture_output=True, timeout=600)
        if run.returncode:
            raise RuntimeError(run.stderr.decode("utf-8", "replace").strip()[-200:])
        return json.loads(run.stdout)

    def make_places(self, most=300):
        """Compares the songs and videos that were not compared yet, for `most` seconds. True when some are left. What can't
        be compared counts as not found, until one of the two files is another one."""
        if not self.music or not os.access(self.ffmpeg, os.X_OK):
            return False
        pairs, at, began, new = self.pairs(), dict(self.read_places()), time.time(), 0
        if not pairs:
            return False
        left = [k for k in sorted(pairs) if k not in at]
        while left and time.time() - began < most:
            key = left.pop(0)
            try:
                at[key] = self.compare(*pairs[key])
            except (OSError, ValueError, RuntimeError, subprocess.SubprocessError) as e:
                self.log("videos: not compared with its song:", os.path.basename(pairs[key][1]), e)
                at[key] = []
            new += 1
        at = {k: v for k, v in at.items() if k in pairs}
        if at != self.at:
            write_json(self.at_file, {"v": SYNC_V, "at": at})
            with self.lock:
                self.at, self.by_song = at, None
        if new:
            self.log("videos: %d compared with their songs, %d left; %d of %d are found" % (new, len(left), sum(map(bool, at.values())), len(at)))
        return bool(left)

    def where(self, key, name):
        """places() of a song and its video, None when they were not compared yet."""
        if self.by_song is None:
            self.by_song = {tuple(k.split("|")[:2]): v for k, v in self.read_places().items()}
        return self.by_song.get((key, name))

    def still(self, name):
        """Where the picture behind videos/<name>.jpg is, or None."""
        path = os.path.join(self.stills, name)
        return path if STILL.fullmatch(name) and os.path.isfile(path) else None

    # ---- the songs

    def read_songs(self):
        """{artist, folded: {title, folded: [song]}} of the last build, read again when there is a new one."""
        at = (when(self.lib), when(self.match))
        if at == self.songs_at:
            return
        try:
            lib, nd = read_json(self.lib), read_json(self.match).get("nd") or {}
        except (OSError, ValueError):
            return                                      # half written: what is known stays
        fold, names = self.fold, {r[0]: [r[1], r[7] if len(r) > 7 else ""] for r in lib.get("artists") or []}
        albums = {r[0]: r for r in lib.get("albums") or []}
        songs, ids = {}, {}
        for r in lib.get("tracks") or []:
            key, title, album, aid, artist, seconds = r[0], r[1], albums.get(r[2]) or ["", "", "", None], r[3], r[4], r[6]
            artist = artist or album[2]
            who = {fold(n) for n in [artist, first_name(artist), *(names.get(aid or album[3]) or [])] if n and re.search(r"\w", n)}
            if fold(album[2] or "") not in NOBODY and not aid:
                who.add(fold(album[2]))
            who -= NOBODY | {""}
            live = ALBUM_LIVE.search(album[1] or "")
            readings = []
            for t in dict.fromkeys(x for x in (title, r[11] if len(r) > 11 else "") if x):
                core, marks, words = read_title(t, fold)
                short = ""
                m = re.fullmatch(r"(.*\S)\s+\(([^()]*)\)\s*", t)
                if m and not marks and dressing(m.group(2)) is None and not PART.search(m.group(2)):
                    short = read_title(m.group(1), fold)[0]
                if live:
                    marks = marks | {"live"}
                    words = words | dressing(album[1])[1] if dressing(album[1]) else words
                if core:
                    readings.append((core, marks, words, short))
            if not readings or not who:
                continue
            mb = str(aid or album[3] or "")
            song = {"key": key, "nd": nd.get(key) or "", "title": title, "album": r[2], "mb": mb if MB_ID.fullmatch(mb) else "", "main": (names.get(mb) or [artist])[0], "plays": r[7] or 0, "artist": artist, "seconds": seconds or 0, "readings": readings, "who": who,
                    "same": "|".join((min(who), readings[0][0], ",".join(sorted(readings[0][1])), ",".join(sorted(readings[0][2]))))}
            ids[key] = song
            if song["nd"]:
                ids[song["nd"]] = song
            for w in who:
                for core, _, _, short in readings:
                    for t in {core, short} - {""}:
                        songs.setdefault(w, {}).setdefault(t, []).append(song)
        self.songs, self.ids, self.songs_at, self.seen = songs, ids, at, None

    def find(self, rel):
        """The songs a file is the video of: every copy of the one recording."""
        for artist, t in read_name(rel, self.fold):
            rows = self.songs.get(artist, {}).get(t[0]) or []
            got = [s for s in rows if any(fits(t, r[:3]) for r in s["readings"])]
            # "There There" for "There There. (The Boney King of Nowhere.)", when no song is called just that
            if not got and not t[1] and not any(r[0] == t[0] for s in rows for r in s["readings"]):
                got = [s for s in rows if any(r[3] == t[0] and not r[1] for r in s["readings"])]
            if got:
                return got
        return []

    # ---- the two together

    def state(self):
        """{songs: {song key: [files, the best first]}, left, mark, names}: worked out again when something changed."""
        with self.lock:
            if self.files is None:
                self.scan()
            self.read_songs()
            if self.seen:
                return self.seen
            try:
                self.last_wrong = self.wrong()
            except (OSError, ValueError):
                self.log("videos: videos-wrong.json can't be read; going by what was known")
            wrong, songs, left, names = self.last_wrong, {}, [], {}
            for rel, row in self.files.items():
                if row.get("why"):
                    left.append({"name": rel, "why": row["why"]})
                    continue
                names[row["name"]] = rel
                found = self.find(rel)
                if not found:
                    left.append({"name": rel, "why": "no song in the library goes by that artist and title"})
                    continue
                fit = [s for s in found if long_enough(row["seconds"], s["seconds"])]
                if not fit:
                    left.append({"name": rel, "why": "its length doesn't fit the song's"})
                for s in fit:
                    if self.mark_of(rel, row) not in (wrong.get(s["same"]) or {}):
                        songs.setdefault(s["key"], []).append(rel)
            for rows in songs.values():
                rows.sort(key=lambda rel: (-self.files[rel]["height"], -self.files[rel]["size"], rel))
            told = sorted((k, self.files[v[0]]["name"]) for k, v in songs.items())
            self.seen = {"songs": songs, "left": left, "names": names,
                         "mark": hashlib.sha1(json.dumps(told).encode()).hexdigest()[:12] if told else ""}
            line = "videos: %d songs have one, %d files are left over" % (len(songs), len(left))
            if line != self.told and self.files:
                self.told = line
                self.log(line)
            return self.seen

    @staticmethod
    def mark_of(rel, row):
        return "%s|%d" % (rel, row["size"])

    def wrong(self):
        """{song: {file: when}}: what Joey said is the wrong video. A file that can't be read is an error, not "none"."""
        return read_json(self.no).get("wrong") or {}

    def want(self):
        """Writes down the songs without a video, the most played first, for the helper beside Vidarr: the artist's
        MusicBrainz id, the artist and a plain title, one row for all copies of a song. Not the live takes, remixes and
        interludes, nor a song whose video Joey said is wrong: it would only bring the same one back."""
        with self.lock:
            st, rows = self.state(), {}
            for key, s in self.ids.items():
                core, marks = s["readings"][0][:2]
                if key != s["key"] or marks or not s["mb"] or 0 < s["seconds"] < SHORTEST or PART.search(s["title"]):
                    continue
                row = rows.setdefault((s["mb"], core), {"mb": s["mb"], "artist": s["main"], "title": plain(s["title"]), "plays": 0, "has": False})
                row["plays"] += s["plays"]
                row["has"] = row["has"] or key in st["songs"] or bool(self.last_wrong.get(s["same"]))
        left = [r for r in rows.values() if not r["has"]]
        left.sort(key=lambda r: (-r["plays"], r["artist"], r["title"]))
        out = [{k: r[k] for k in ("mb", "artist", "title")} for r in left]
        if out != self.wanted and (out or os.path.exists(self.want_file)):
            os.makedirs(os.path.dirname(self.want_file), exist_ok=True)
            write_json(self.want_file, {"v": 1, "songs": out})
            self.wanted = out

    def progress(self):
        """For the Videos page. {state: work, idle, rest, full, or off when the helper says nothing; now: the song it is at;
        until; tried, left, pace: seconds to a song; next; videos: the newest first; bytes; missed: the songs without one}.
        A song is {key, title, artist, album}, as this library has it, or {title, artist} when it went."""
        try:
            told = read_json(self.told_file)
        except (OSError, ValueError):
            told = {}
        with self.lock:
            st, names = self.state(), {}
            for key, s in self.ids.items():
                if key == s["key"] and s["mb"] and not s["readings"][0][1]:
                    names.setdefault(s["mb"] + "|" + plain(s["title"]).lower(), s)
            shown, videos = set(), []
            for key, rels in st["songs"].items():
                rel, s = rels[0], self.ids[key]
                if rel not in shown:                             # one song is on several albums, its video is one
                    shown.add(rel)
                    row = self.files[rel]
                    videos.append({**brief(s), "name": row["name"], "seconds": row["seconds"], "height": row["height"], "size": row["size"], "at": row["at"] // 10 ** 9})

        def song(mb, title, artist=""):
            s = names.get(mb + "|" + title.lower())
            return brief(s) if s else {"title": title, "artist": artist}

        def wanted(row):
            return song(str(row.get("mb") or ""), str(row.get("title") or ""), str(row.get("artist") or ""))
        rows = [r for r in told.get("songs") or [] if isinstance(r, dict) and "|" in str(r.get("key"))]
        rows.sort(key=lambda r: -r["at"])
        gaps = sorted(a["at"] - b["at"] for a, b in zip(rows[:60], rows[1:61]) if 0 < a["at"] - b["at"] < 600)
        off = time.time() - (told.get("at") or 0) > QUIET and not (told.get("state") == "rest" and (told.get("until") or 0) > time.time())
        return {"state": "off" if off else told.get("state") or "off", "at": told.get("at") or 0, "until": told.get("until") or 0,
                "now": wanted(told["now"]) if told.get("now") and not off else None, "next": [wanted(r) for r in told.get("next") or []],
                "tried": len(rows), "left": told.get("left") or 0, "pace": gaps[len(gaps) // 2] if len(gaps) > 4 else 0,
                "bytes": sum(r["size"] for r in self.files.values()), "videos": sorted(videos, key=lambda v: -v["at"]),
                "missed": [{**song(*r["key"].split("|", 1)), "what": r["what"], "at": r["at"], "again": r.get("again") or 0,
                            **({"line": r["line"]} if r["what"] == "fail" else {})} for r in rows if r["what"] in ("none", "fail")]}

    # ---- what the server answers

    def view(self, by_nd=True):
        st = self.state()
        ids = ((self.ids[k]["nd"] if by_nd else k) for k in st["songs"])
        return {"mark": st["mark"], "songs": {i: "file" for i in ids if i}, "left": st["left"]}

    def one(self, sid):
        """(status, answer) for one song, by Navidrome's id or Atlas's key."""
        with self.lock:
            st, song = self.state(), self.ids.get(sid)
            if not song:
                return 404, {"error": "That song isn't in the library."}
            rel = (st["songs"].get(song["key"]) or [None])[0]
            row = rel and self.files[rel]
            return 200, {"file": row and {"name": row["name"], "called": os.path.basename(rel), "seconds": row["seconds"],
                                          "width": row["width"], "height": row["height"], "at": self.where(song["key"], row["name"])} or None, "tube": None}

    def path(self, name):
        """Where the file behind videos/<name> is, or None. Only a file the last look found has a name."""
        if not NAME.fullmatch(name):
            return None
        with self.lock:
            rel = self.state()["names"].get(name)
            row = rel and self.files.get(rel)
        if not row:
            return None
        root = os.path.realpath(self.folder)
        path = os.path.realpath(os.path.join(root, rel))
        return path if path.startswith(root + os.sep) and when(path) == (row["at"], row["size"]) else None

    def post(self, body):
        """(status, answer) to {action: "wrong" or "right", song, which: "file", name}."""
        if not isinstance(body, dict) or body.get("action") not in ("wrong", "right") or body.get("which") != "file":
            return 400, {"error": "bad request"}
        with self.lock:
            st = self.state()
            song, rel = self.ids.get(str(body.get("song") or "")), st["names"].get(str(body.get("name") or ""))
            if not song:
                return 404, {"error": "That song isn't in the library."}
            if not rel:
                return 404, {"error": "That video isn't there any more."}
            try:
                wrong = self.wrong()
            except (OSError, ValueError):
                return 503, {"error": "Atlas couldn't read which videos are wrong, so it changed nothing."}
            mark = self.mark_of(rel, self.files[rel])
            if body["action"] == "wrong":
                wrong.setdefault(song["same"], {})[mark] = int(time.time())
            else:
                wrong.get(song["same"], {}).pop(mark, None)
                if not wrong.get(song["same"], True):
                    del wrong[song["same"]]
            write_json(self.no, {"v": 1, "wrong": wrong})
            self.seen = None
            return self.one(song["key"])


def brief(s):
    """A song as the Videos page lists it."""
    return {"key": s["key"], "title": s["title"], "artist": s["artist"], "album": s["album"]}


def plain(title):
    """A title as somebody would type it: no "(feat. ...)" or subtitle in brackets, plain dashes and apostrophes."""
    s = re.sub(r"\s+[(\[].*$", "", title).strip() or title
    return re.sub(r"[\u2010-\u2014]", "-", re.sub(r"[\u2018\u2019\u02bc]", "'", s))


def long_enough(video, song):
    """A half-minute preview is no music video, and neither is an hour with the song somewhere in it."""
    if not song:
        return True
    return not (video < 60 and song > 90) and video < song * 3 + 300


if __name__ == "__main__":        # compare(): ffmpeg, the song's file, the video's
    print(json.dumps(places(*(loudness(sys.argv[1], path) for path in sys.argv[2:4]))))

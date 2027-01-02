"""The Opus copies (copies1): every song of the library once more, ready made as Opus 320, for an iPhone that takes all of it with it.

Joey, Jan 1, 2027, asked whether the NAS may keep them, about 42 GB: yes. Navidrome makes such a copy while it sends it, so it can't say
how long it gets and nothing can go on where it broke off. These can. Atlas makes them ahead, one after the other, at the lowest
priority: one at a time by day, two at night. It reads the music and Navidrome's database and writes only in its own folder,
atlas/copies/. That folder can be deleted: the copies are made again, in a few hours.

GET api/copies: {"turn", "songs", "ready": how many have their copy, "making": whether there are more to come, "why": in words why no more
  are made right now, or "", "whole": bytes of all songs as they are, "opus": bytes of them all as Opus, "exact": whether that is no
  estimate any more, "made": bytes of the copies there are, "list": [[id, bytes, mark, bytes as Opus, mark as Opus or null], ...],
  "lost": [[id, why], ...]}. The ids are Navidrome's. Without a mark the copy isn't made yet, and its bytes are an estimate. A song
  whose copy can't be made is in "lost" and has 0 bytes as Opus; the song as it is can still be had.
  ?turn=T: {"turn", "same": true} when nothing has changed since that answer. ?list=no: without "list" and "lost".
  503 with {"error"} while Atlas doesn't know the library: that must never look like an empty one.
GET api/copies/<id>.opus: the copy. GET api/copies/<id>: the song's own file. Both with their length, in parts when asked (Range,
  If-Range: with another mark than the file has now all of it comes, and not the rest), and the mark as their ETag. A phone asks for them
  by itself over days, so the numbers have a meaning: 404 the song is gone, 410 its copy can't be made, 409 not now but later (not made
  yet, or the file was changed or moved just now), each with {"error"}.
POST api/copies {"on": bool}: whether copies are made (copies_off in settings.json). Those that are there stay and are handed out.

A mark is two words with a dot between them. The first goes by the sound: it stays when an album gets another name or other tags, and it
is the same for a song and its copy. The second goes by the bytes: half a download may only go on with the same one.
"""
import gzip
import hashlib
import json
import os
import re
import shutil
import struct
import subprocess
import threading
import time
import traceback
import zlib
from datetime import datetime, timedelta, timezone

from atlas_memory import Unsure, reading
from atlas_videos import read_json, write_json

KNOWN_V = 1                       # raise it when sound_of() changes: every song is then looked into again
EVERY, DAY = 3600, 86400          # look for new songs this often, and after each build
NIGHT = (1, 8)                    # from one to eight nobody listens, by the clock where Joey is. This container knows only UTC
AWAY = 5 * DAY                    # a copy stays this long after the last song with its sound went
FEWER, BELIEVED = 0.8, 3 * DAY    # a library that lost a fifth of its songs at once is a folder that is away, until it has been so for days
ROOM = 200 * 10 ** 9              # what stays free on the NAS, whatever happens
RATE, RATE_MONO = 321600 / 8, 257300 / 8    # bytes to a second, for the estimate: what 110 of the songs came out at (Opus stops at 256 for one channel)
NEAR = 1.5                        # seconds a copy may be longer or shorter than its song
SLOWEST = 3600                    # seconds for one copy; it takes a few
COPY = re.compile(r"([0-9a-f]{16})\.opus")
try:
    from zoneinfo import ZoneInfo
    HERE = ZoneInfo("America/New_York")
except Exception:                 # no list of time zones on this machine: an hour off in summer does no harm
    HERE = timezone(timedelta(hours=-5))


# ---------------------------------------------------------------- what a file says

def when(path):
    """[changed, bytes], as it is kept in known.json."""
    s = os.stat(path)
    return [s.st_mtime_ns, s.st_size]


def word(what):
    return hashlib.sha1(what).hexdigest()[:16]


def by_time(id_, at):
    """The sound of a file that doesn't say anything about it: with new tags it counts as another one. The id keeps two
    files of the same size and second apart."""
    return word(("%s|%d|%d" % (id_, *at)).encode())


def start_of(f):
    """Where the sound of a FLAC begins: behind its tags and pictures, one block after the other. None when there is no end to them."""
    at = 4
    for _ in range(1000):
        f.seek(at)
        block = f.read(4)
        if len(block) < 4:
            return None
        at += 4 + int.from_bytes(block[1:], "big")
        if block[0] & 128:
            return at
    return None


def sound_of(path, id_, at):
    """What tells this sound from any other, whatever is in the tags. A FLAC has the MD5 of its sound in its first lines
    (rate, channels, bits, how many samples, MD5). One in five of Joey's has none there: then it is how many bytes the sound has and a
    piece out of the middle of it, which new tags don't touch either."""
    if path.lower().endswith(".flac"):
        with open(path, "rb") as f:
            head = f.read(42)
            if head[:4] == b"fLaC" and len(head) == 42:
                if any(head[26:]):
                    return word(head[18:])
                start = start_of(f)
                if start:
                    f.seek((start + at[1]) // 2)
                    return word(head[18:] + b"%d|" % (at[1] - start) + f.read(16384))
    return by_time(id_, at)


def mark(sound, size, changed=0):
    return "%s.%08x" % (sound, zlib.crc32(b"%d|%d" % (size, changed)))


def opus_seconds(path):
    """How long an Opus file is: what its last page counts up to, less what a player skips at the start."""
    with open(path, "rb") as f:
        head = f.read(64)
        f.seek(max(0, os.path.getsize(path) - 66000))      # no page is longer
        tail = f.read()
    last = tail.rfind(b"OggS")
    if head[:4] != b"OggS" or head[28:36] != b"OpusHead" or last < 0 or len(tail) < last + 14:
        raise ValueError("what came out isn't Opus")
    return (struct.unpack("<q", tail[last + 6:last + 14])[0] - struct.unpack("<H", head[38:40])[0]) / 48000


def hands(now=None):
    """How many copies are made at once."""
    return 2 if NIGHT[0] <= (now or datetime.now(HERE)).hour < NIGHT[1] else 1


def clock(seconds):
    return "%d:%02d" % divmod(round(seconds), 60)


# ---------------------------------------------------------------- the copies

class Copies:
    def __init__(self, home, db, music, ffmpeg, on=lambda: True, log=print):
        self.db, self.music, self.ffmpeg, self.on, self.log = db, music, ffmpeg, on, log
        self.folder, self.known = os.path.join(home, "copies"), os.path.join(home, "copies", "known.json")
        self.lock, self.bell, self.looked = threading.Lock(), threading.Event(), 0
        self.songs = None                   # {id: (file, seconds, one channel, whether Navidrome has read it as it is now)}
        self.files = {}                     # {file: [changed, bytes, sound, why it has no copy or ""]}
        self.made = {}                      # {sound: bytes of its copy}
        self.doing, self.away = set(), {}   # the sounds that are being made; {id: when it went} of the songs that are away
        self.unsure = "Atlas has just started and is looking at the library's songs."
        self.stuck = self.told = ""         # what stopped the work when it wasn't the song, and the last thing that was said about it
        self.kept = ("", b"", b"")          # the last whole answer: its turn, and its words plain and packed
        self.saved = None
        try:
            old = read_json(self.known)
        except (OSError, ValueError):
            old = {}
        old = old if old.get("v") == KNOWN_V else {}
        self.files, self.gone = old.get("files") or {}, old.get("gone") or {}
        self.count, self.fewer = old.get("count") or 0, old.get("fewer") or 0

    def loop(self):
        while True:
            self.bell.clear()
            try:
                self.look()
                self.work()
            except Unsure as e:
                if str(e) != self.unsure:
                    self.log("copies:", e)
                self.unsure, self.looked = str(e), time.time() - EVERY + 300        # in five minutes it may be well again
            except Exception:
                self.log("copies stopped\n" + traceback.format_exc())
                self.looked = time.time()
            self.bell.wait(max(0, self.looked + EVERY - time.time()))

    def kick(self):
        """A build is done, or something isn't as it was at the last look."""
        self.bell.set()

    # ---- what there is

    def look(self):
        """Which songs Navidrome shows now, and which have their copy. Only a file that is new or changed is opened: to open them all
        took minutes. Raises Unsure when what Navidrome shows can't be right; then everything stays as it was."""
        with reading(self.db) as con:
            rows = con.execute("select id, path, size, duration, channels from media_file where missing = 0 order by path").fetchall()
        songs, files = {}, {}
        for id_, rel, size, seconds, channels in rows:
            path = os.path.join(self.music, rel)
            try:
                at = when(path)
                was = self.files.get(rel)
                files[rel] = was if was and was[:2] == at else at + [sound_of(path, id_, at), ""]
            except OSError:
                continue                    # it went, or can't be read: there is nothing to hand out
            songs[id_] = (rel, seconds or 0, channels == 1, size == at[1])
        self.enough(len(songs))
        # While an album gets another name Navidrome doesn't show its songs, for seconds or minutes. A phone takes a 404 for a song that is
        # gone, so one that went stays on the list for a day, unless another song has its file now.
        self.away = {i: self.away.get(i) or time.time() for i, row in (self.songs or {}).items() if i not in songs and row[0] not in files}
        for i, since in self.away.items():
            if time.time() - since < DAY:
                rel, seconds, mono, _ = self.songs[i]
                songs[i], files[rel] = (rel, seconds, mono, False), self.files[rel]
        os.makedirs(self.folder, exist_ok=True)
        made = {}
        for one in os.scandir(self.folder):
            if one.name.endswith(".part"):  # Atlas was stopped while it made this one
                os.remove(one.path)
            elif COPY.fullmatch(one.name):
                made[one.name[:16]] = one.stat().st_size
        with self.lock:
            self.songs, self.files, self.made, self.unsure, self.looked = songs, files, made, "", time.time()
        self.tidy()
        self.keep()

    def enough(self, count):
        """A folder that is away for a moment must cost no copy, and no phone its songs."""
        if count and (count >= self.count * FEWER or self.fewer and time.time() - self.fewer > BELIEVED):
            self.count, self.fewer = count, 0
            return
        if not self.fewer:
            self.fewer = int(time.time())
            self.keep()
        raise Unsure("Navidrome shows %d songs where there were %d, so Atlas leaves the copies as they are." % (count, self.count)
                     if count else "Navidrome shows no songs at all, so Atlas leaves the copies as they are.")

    def tidy(self):
        """Takes away the copies whose song went days ago."""
        now, needed = time.time(), {f[2] for f in self.files.values()}
        self.gone = {s: self.gone.get(s) or int(now) for s in self.made if s not in needed}
        for sound in [s for s, since in self.gone.items() if now - since > AWAY]:
            os.remove(self.copy(sound))
            with self.lock:
                del self.gone[sound], self.made[sound]

    def keep(self):
        """What took long to find out, for the next start."""
        os.makedirs(self.folder, exist_ok=True)
        with self.lock:
            what = {"v": KNOWN_V, "count": self.count, "fewer": self.fewer, "gone": self.gone, "files": self.files}
            now = word(json.dumps(what).encode())
            if now != self.saved:
                write_json(self.known, what)
                self.saved = now

    def copy(self, sound):
        return os.path.join(self.folder, sound + ".opus")

    # ---- making them

    def held(self):
        """Why no copies are made right now, or nothing."""
        if not self.on():
            return "Making Opus copies is switched off."
        if not os.access(self.ffmpeg, os.X_OK):
            return "Atlas has no ffmpeg to make Opus copies with."
        try:
            if shutil.disk_usage(self.folder).free < ROOM:
                return "The NAS has less than %d GB free, so no more Opus copies are made." % (ROOM // 10 ** 9)
        except OSError:
            return "Atlas can't get at its folder of Opus copies."
        return self.stuck

    def work(self):
        self.stuck, before = "", len(self.made)
        both = [threading.Thread(target=self.hand, args=(n,), daemon=True) for n in range(2)]
        for one in both:
            one.start()
        for one in both:
            one.join()
        self.keep()
        if len(self.made) != before:
            self.log("copies: %d more, %d sounds have one now" % (len(self.made) - before, len(self.made)))
        why = self.held() if self.next(False) else ""
        if why and why != self.told:
            self.log("copies:", why)
        self.told = why

    def hand(self, n):
        """Makes one after the other, until there are none left or it is time for another look. The second hand works at night."""
        while n < hands() and not self.bell.is_set() and time.time() - self.looked < EVERY and not self.held():
            song = self.next()
            if not song:
                return
            try:
                self.make(*song)
            except Exception as e:          # the folder, or ffmpeg itself: the next song would fare no better
                self.stuck = "Atlas couldn't make Opus copies: %s. It tries again within the hour." % (e.strerror if isinstance(e, OSError) and e.strerror else e)
            finally:
                with self.lock:
                    self.doing.discard(song[-1])

    def next(self, take=True):
        """(id, file, seconds, one channel, sound) of a song without a copy, or None. Two songs can have one sound."""
        with self.lock:
            for id_, (rel, seconds, mono, read) in self.songs.items():
                _, _, sound, why = self.files[rel]
                if read and not why and sound not in self.made and sound not in self.doing:
                    if take:
                        self.doing.add(sound)
                    return id_, rel, seconds, mono, sound
        return None

    def make(self, id_, rel, seconds, mono, sound):
        """One copy, with what Navidrome itself makes one with, but without tags, and the same bytes each time it is made (bitexact): so half a
        download can go on after the folder was deleted. It gets its name once it is whole and as long as its song."""
        path, part, row, why = os.path.join(self.music, rel), os.path.join(self.folder, sound + ".part"), self.files[rel], ""
        try:
            try:
                open(part, "wb").close()    # a folder that can't be written in is not the song's fault
                run = subprocess.run(["nice", "-n", "19", self.ffmpeg, "-nostdin", "-y", "-loglevel", "error", "-threads", "1", "-i", path, "-map", "0:a:0",
                                      "-map_metadata", "-1", "-map_chapters", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact", "-threads", "1",
                                      "-b:a", "256k" if mono else "320k", "-c:a", "libopus", "-f", "opus", part],
                                     stdin=subprocess.DEVNULL, capture_output=True, timeout=SLOWEST)
                said = run.stderr.decode("utf-8", "replace").strip()
                if run.returncode < 0 or run.returncode in (126, 127):
                    raise RuntimeError("ffmpeg was stopped or couldn't start")
                if run.returncode:
                    why = "ffmpeg can't read it (%s)" % (said.splitlines() or ["it didn't say why"])[-1][-200:]
                else:
                    long = opus_seconds(part)
                    if abs(long - seconds) > NEAR:
                        why = "its sound is %s long where Navidrome says %s" % (clock(long), clock(seconds))
            except subprocess.TimeoutExpired:
                why = "it took ffmpeg longer than an hour"
            except ValueError as e:
                why = str(e)
            try:
                same = when(path) == row[:2]
            except OSError:
                same = False
            if not same:                    # it was changed meanwhile, or went: what was made is of no use
                self.bell.set()
                return
            if why:
                self.log("copies: none of %s: %s" % (rel, why))
                with self.lock:
                    row[3] = why
                return
            # A file ffmpeg found something wrong with doesn't sound like its MD5 says. A whole one in its place may have the same MD5,
            # and has to get a copy of its own.
            if said:
                sound = by_time(id_, row[:2])
            size = os.path.getsize(part)
            os.replace(part, self.copy(sound))
            with self.lock:
                row[2], self.made[sound] = sound, size
        finally:
            if os.path.exists(part):
                os.remove(part)

    # ---- what the server answers

    def view(self, turn="", whole=True):
        """(status, answer) for GET api/copies. The whole list comes as (turn, its words, the same packed), all else as a dict."""
        with self.lock:
            if self.songs is None:
                return 503, {"error": self.unsure}
            rows, lost, ready = [], [], 0
            for id_, (rel, seconds, mono, _) in self.songs.items():
                changed, size, sound, why = self.files[rel]
                copy = self.made.get(sound)
                if copy is not None:
                    ready += 1
                    as_opus = [copy, mark(sound, copy)]
                elif why:
                    lost.append([id_, why])
                    as_opus = [0, None]
                else:
                    as_opus = [round(seconds * (RATE_MONO if mono else RATE)), None]
                rows.append([id_, size, mark(sound, size, changed)] + as_opus)
            made = sum(self.made.values())
        left = len(rows) - ready - len(lost)
        why = self.unsure or (self.held() if left else "")
        said = {"songs": len(rows), "ready": ready, "making": bool(left and not why), "why": why, "whole": sum(r[1] for r in rows),
                "opus": sum(r[3] for r in rows), "exact": not left, "made": made}
        raw = json.dumps({**said, "list": rows, "lost": lost}, ensure_ascii=False, separators=(",", ":"))
        now = word(raw.encode())
        if turn == now:
            return 200, {"turn": now, "same": True}
        if not whole:
            return 200, {"turn": now, **said}
        kept = self.kept
        if kept[0] != now:
            raw = ('{"turn":"%s",%s' % (now, raw[1:])).encode()
            kept = self.kept = (now, raw, gzip.compress(raw, 6))
        return 200, kept

    def file(self, id_, opus):
        """(200, (path, mark)) of a song's copy or of its own file, or (status, {"error"}). The id only ever finds a row: no path is made of it."""
        with self.lock:
            if self.songs is None:
                return 503, {"error": self.unsure}
            if id_ not in self.songs:
                return 404, {"error": "That song isn't in the library."}
            rel = self.songs[id_][0]
            changed, size, sound, why = self.files[rel]
            path = os.path.join(self.music, rel)
            if opus:
                path, size = self.copy(sound), self.made.get(sound)
        if size is None:
            return (410, {"error": "That song can't be had as Opus: %s." % why}) if why else (409, {"error": "The Opus copy of that song isn't made yet."})
        try:
            there = when(path)
        except OSError:
            there = [0, -1]
        if there[1] != size or not opus and there[0] != changed:
            self.kick()
            return 409, {"error": "The file of that song was changed or moved just now. Ask again in a minute."}
        return 200, (path, mark(sound, size, 0 if opus else changed))

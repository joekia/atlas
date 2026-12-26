"""Repairing one song (repair1): the new file is kept out of the Inbox, checked, put in place of the old one, and back.

Joey, Dec 25, 2026: "You can do yes to adding the draft for the fixes." (fixes-draft/REPAIR.md). A file that breaks off used
to mean a clean copy of the whole album. Now one file is searched for and got on Soulseek, by Joey's presses in the desktop
app (server/atlas_repair.py), and Doctor does what is done with files:

  1. Atlas says in atlas/repair-want.json which file it asked for, and for which song. Doctor takes exactly that file, by its
     size, out of the intake (or slskd's complete folder, when slskd never handed it on) before the download check can
     pass it on to the Inbox.
  2. It plays it to the end, listens whether it breaks off, and compares its sound with the song in the library.
  3. "Put it in" (repair_put): the new file gets every tag and the pictures of the old one, takes its place under the same
     name, and the old one goes to the 14-day trash. Navidrome tells a song by its tags, so it stays the same song there,
     with its heart, plays and playlists (tests/navidrome/repair.sh does it with a real Navidrome).
  4. "Undo" (repair_undo) puts the old file back. So does Restore on its trash batch. "Throw it away" (repair_away) puts the
     new one in the trash.

At no moment is there no file in the song's place: the trash gets a second name for the old file (a hard link), then the new one
is renamed over it.

What was done is in library-doctor/repairs.json, which Atlas reads: {"songs": {item id: {"asked", "state": "checking" | "here" |
"in", "yours", "new", "same", "whole", "why", "until", ...}}}.

Only for a file of the same kind (FLAC for FLAC): another kind would have another name, and other tags.

Loaded by library_doctor.py (as __main__); Doctor's helpers are reached through D() at call time. Run by itself with
"same A B" it compares two files (numpy, in a process of its own so that Doctor doesn't keep it in memory).
Tests: tests/test_repair.py, tests/navidrome/repair.sh.
"""
import array
import json
import math
import os
import re
import shutil
import subprocess
import sys
import threading
import time
import traceback

WANT = os.environ.get("DOCTOR_REPAIR_WANT") or os.path.join(os.environ.get("BEETSDIR", "/config/beets"), "atlas", "repair-want.json")
PY = os.environ.get("DOCTOR_PY", sys.executable or "/venv/bin/python")
KINDS = (".flac", ".mp3", ".m4a", ".ogg", ".opus")
NEAR = 3.0              # seconds a whole song may differ from the length it should have
SAME, OTHER = 0.87, 0.72
FORGOTTEN = 30 * 86400  # a file that came and was never put in goes to the trash after this
_st = {"lock": threading.Lock(), "data": None, "kick": threading.Event(), "claim": threading.Lock()}


def D():
    import __main__
    return __main__


def file():
    return os.path.join(D().DATA_DIR, "repairs.json")


def room():
    """Where a file waits. Beside the library, so that putting it in is a rename. Navidrome, beets and slskd pass over it."""
    path = os.path.join(D().LIB_DIR, ".doctor-repair")
    os.makedirs(path, exist_ok=True)
    marker = os.path.join(path, ".ndignore")
    if not os.path.exists(marker):
        open(marker, "w").close()
    return path


def songs():
    with _st["lock"]:
        if _st["data"] is None:
            try:
                with open(file(), encoding="utf-8") as f:
                    _st["data"] = json.load(f)["songs"]
            except FileNotFoundError:
                _st["data"] = {}
        return _st["data"]


def keep(song, **what):
    """Change a song's record (None takes it away) and write the file."""
    data = songs()
    with _st["lock"]:
        if what.get("gone"):
            data.pop(str(song), None)
        else:
            data[str(song)] = dict(data.get(str(song)) or {}, **what)
        os.makedirs(D().DATA_DIR, exist_ok=True)
        with open(file() + ".tmp", "w", encoding="utf-8") as f:
            json.dump({"v": 1, "songs": data}, f, ensure_ascii=False)
        os.replace(file() + ".tmp", file())


def wanted():
    """{song: {"asked", "size", "ext", "of"}}: what Atlas asked for and what hasn't come yet."""
    try:
        with open(WANT, encoding="utf-8") as f:
            all_ = json.load(f).get("songs") or {}
    except (OSError, ValueError, AttributeError):
        return {}
    have = songs()
    return {song: w for song, w in all_.items()
            if isinstance(w, dict) and w.get("asked") and w.get("size") and (have.get(song) or {}).get("asked") != w["asked"]}


# ---------------------------------------------------------------- taking the file

def found(root, settle, want):
    """[(song, path)] of the wanted files under a folder, unchanged for `settle` seconds."""
    by_size, out = {}, []
    for song, w in want.items():
        by_size.setdefault((int(w["size"]), w.get("ext", "")), []).append(song)
    if not by_size or not os.path.isdir(root):
        return out
    for at, dirs, files in os.walk(root):
        dirs[:] = [d for d in dirs if not d.startswith(".")]
        for name in files:
            path = os.path.join(at, name)
            try:
                st = os.lstat(path)
            except OSError:
                continue
            key = (st.st_size, os.path.splitext(name)[1].lower())
            if key in by_size and time.time() - max(st.st_mtime, st.st_ctime) >= settle:
                out.append((by_size[key][0], path))
    return out


def take(song, path, asked, root):
    """Bring a file to where it waits. Its folder goes when nothing is left in it. With other songs in the folder the file
    is an album's too, and only a copy is taken."""
    ext, where = os.path.splitext(path)[1].lower(), os.path.dirname(path)
    dest = os.path.join(room(), "%s-%s%s" % (song, re.sub(r"\W", "", str(asked))[:12], ext))
    others = [f for f in os.listdir(where) if f != os.path.basename(path) and os.path.splitext(f)[1].lower() in D().AUDIO]
    if others:
        D().intake.copy_plain(path, dest + ".tmp")
        os.replace(dest + ".tmp", dest)
    else:
        D().intake.move_any(path, dest)
        while where != root and where.startswith(root + os.sep) and not os.listdir(where):
            os.rmdir(where)
            where = os.path.dirname(where)
    old = songs().get(str(song)) or {}
    if old.get("state") == "in":                       # repaired once more: the first repair stays as it is, its Undo is the trash
        old = {}
    elif old.get("file") and old["file"] != dest and os.path.exists(old["file"]):
        throw(old)
    keep(song, gone=True)
    keep(song, asked=asked, state="checking", file=dest, came=int(time.time()))


def claim():
    """Every wanted file that is there. True when there was one. Also called by the intake before it checks a folder."""
    with _st["claim"]:
        return claim_now()


def claim_now():
    want, got = wanted(), False
    if not want:
        return False
    for root, settle in ((D().intake.INTAKE, 3), (D().intake.SLSKD_DONE, 300)):
        for song, path in found(root, settle, want):
            if song in want:
                w = want.pop(song)
                with D().intake._st["move"]:
                    take(song, path, w["asked"], root)
                got = True
                print(time.strftime("%F %T"), "repair: took the file for song", song, flush=True)
    if got:
        _st["kick"].set()
    return got


# ---------------------------------------------------------------- listening

def info(path):
    """{"plays", "quality", "size"} of a file."""
    import mutagen
    f = mutagen.File(path)
    i, ext = f.info, os.path.splitext(path)[1][1:].upper()
    bits, rate = getattr(i, "bits_per_sample", 0) or 0, getattr(i, "sample_rate", 0) or 0
    lossless = ext == "FLAC" or "alac" in str(getattr(i, "codec", "")).lower()
    if lossless:
        quality = "%s %d/%g" % ("FLAC" if ext == "FLAC" else "ALAC", bits, rate / 1000)
    else:
        kbps = round((getattr(i, "bitrate", 0) or 0) / 1000)
        quality = {"M4A": "AAC"}.get(ext, ext) + (" %d" % kbps if kbps else "")
    return {"plays": round(float(i.length), 1), "quality": quality, "size": os.path.getsize(path)}


def ends(path, plays):
    """"breaks" when the sound stops in the middle, "quiet" when it dies away, None when it can't be heard: the last
    quarter of a second, after the nothing that an encoder adds."""
    try:
        r = subprocess.run([D().FFMPEG, "-nostdin", "-v", "error", "-ss", "%.3f" % max(0.0, plays - 4), "-i", path, "-map", "0:a:0",
                            "-ac", "1", "-ar", "22050", "-f", "s16le", "-"], capture_output=True, timeout=120, preexec_fn=D()._lower_priority)
    except (OSError, subprocess.TimeoutExpired):
        return None
    x = array.array("h")
    x.frombytes(r.stdout[:len(r.stdout) // 2 * 2])
    if sys.byteorder == "big":
        x.byteswap()
    if len(x) < 22050:
        return None
    end = len(x)
    while end > len(x) - 4410 and abs(x[end - 1]) <= 1:
        end -= 1
    last = x[max(0, end - 5512):end]
    loud = math.sqrt(sum(v * v for v in last) / len(last)) / 32768
    return "breaks" if loud > 0.008 else "quiet"       # -42 dB


def same(a, b):
    """How alike two files sound, 0 to 1, or None. Measured on this library (Dec 25, 2026): the same recording in two
    editions 0.96 to 1.0, and 0.88 to 0.96 played 1.5 to 3% faster or slower; another take or a live one up to 0.84; two songs of
    one album up to 0.69."""
    try:
        r = subprocess.run([PY, os.path.abspath(__file__), "same", a, b], capture_output=True, text=True, timeout=600,
                           env=dict(os.environ, OPENBLAS_NUM_THREADS="2", OMP_NUM_THREADS="2"), preexec_fn=D()._lower_priority)
        return float(r.stdout.strip().splitlines()[-1])
    except (OSError, subprocess.TimeoutExpired, ValueError, IndexError):
        return None


def item_of(song):
    it = D().LIB.get_item(int(song))
    path = D().p(it.path) if it else ""
    return (it, path) if it and os.path.isfile(path) and D().inside_library(path) else (None, "")


def check(song):
    """Play the new file to the end and compare it with the one in the library."""
    rec = songs()[str(song)]
    path = rec["file"]
    it, old = item_of(song)
    if not it:
        keep(song, state="here", whole=False, same=None, yours=None, new=None, why="The song isn't in the library any more.")
        return
    keep(song, title=it.title, artist=it.artist)
    want = (load_want().get(str(song)) or {}).get("of") or rec.get("of") or float(it.length or 0)
    status, detail = D().intake.check_file(path)
    out = {"whole": False, "same": None, "why": None, "of": round(float(want), 1), "yours": info(old), "new": None}
    if status != "ok":
        out["why"] = detail.rstrip(".") + "."
    if status != "ok" and not D().intake.audio_info(path):
        return keep(song, state="here", **out)
    out["new"] = info(path)
    plays = out["new"]["plays"]
    alike = same(old, path)
    out["alike"] = alike
    out["same"] = None if alike is None or OTHER <= alike < SAME else alike >= SAME
    if status == "ok":
        if plays < want - NEAR:
            out["why"] = "It ends too early as well."
        elif ends(path, plays) == "breaks" and plays < want - 1:
            out["why"] = "It breaks off as well."
        else:
            out["whole"] = True
    if out["same"] is False and out["whole"]:
        out["why"] = "It sounds like another song."
    keep(song, state="here", **out)
    print(time.strftime("%F %T"), "repair: song", song, "whole" if out["whole"] else "not whole", "same", out["same"], alike, flush=True)


def load_want():
    try:
        with open(WANT, encoding="utf-8") as f:
            return json.load(f).get("songs") or {}
    except (OSError, ValueError, AttributeError):
        return {}


# ---------------------------------------------------------------- the tags

GAIN = re.compile(r"replaygain|^r128_|^txxx:replaygain|^rva2", re.I)


def dress(new, old):
    """Give the new file every tag and picture of the old one, and take its own away. Only how loud it is stays its own:
    that was measured on its sound."""
    import mutagen
    from mutagen.flac import FLAC
    from mutagen.id3 import ID3, ID3NoHeaderError
    from mutagen.mp4 import MP4
    ext = os.path.splitext(new)[1].lower()
    gain = lambda tags: [k for k in tags.keys() if GAIN.search(str(k))]
    if ext == ".mp3":
        import mutagen.apev2
        a = ID3(old)
        a.delall("RVA2")
        for k in gain(a):
            del a[k]
        try:
            mine = ID3(new)
            for k in gain(mine):
                a[k] = mine[k]
            mine.delete(new)
        except ID3NoHeaderError:
            pass
        try:
            mutagen.apev2.delete(new)
        except mutagen.MutagenError:
            pass
        if a.version[:2] == (2, 3):
            a.update_to_v23()
            a.save(new, v2_version=3, v23_sep=None)
        else:
            a.save(new)
        return
    if ext == ".m4a":
        a, b = MP4(old), MP4(new)
        mine = {k: b.tags[k] for k in gain(b.tags or {})}
        if b.tags is None:
            b.add_tags()
        b.tags.clear()
        for k, v in (a.tags or {}).items():
            if not GAIN.search(k):
                b.tags[k] = v
        b.tags.update(mine)
        b.save()
        return
    a, b = mutagen.File(old), mutagen.File(new)
    if type(a) is not type(b):
        raise ValueError("they are not the same kind of file")
    if b.tags is None:
        b.add_tags()
    mine = [(k, v) for k, v in b.tags if GAIN.search(k) and "album" not in k.lower()]
    b.tags[:] = [(k, v) for k, v in a.tags or [] if not GAIN.search(k)] + mine
    if isinstance(b, FLAC):
        b.clear_pictures()
        for picture in a.pictures:
            b.add_picture(picture)
        b.save(deleteid3=True)
    else:
        b.save()


def dressed(path):
    """What a file says about itself, to compare: {name: values} without how loud it is, and the pictures."""
    import mutagen
    f = mutagen.File(path)
    tags = {}
    if hasattr(f.tags, "getall"):
        tags = {k: repr(v) for k, v in f.tags.items() if not GAIN.search(k)}
    else:
        for k in (f.tags or {}).keys():
            if not GAIN.search(k):
                tags[k.lower()] = [bytes(v) if isinstance(v, bytes) else v for v in f.tags[k]] if isinstance(f.tags[k], list) else f.tags[k]
    return tags, [p.data for p in getattr(f, "pictures", None) or []]


# ---------------------------------------------------------------- the swap

SOUND = ("length", "bitrate", "bitrate_mode", "encoder_info", "encoder_settings", "format", "samplerate", "bitdepth", "channels")


def tell_beets(it, path, fields=None):
    """Only what the sound of the file is, never its tags: beets has those already."""
    from mediafile import MediaFile
    m = MediaFile(path)
    for name in SOUND:
        value = (fields or {}).get(name) if fields else getattr(m, name, None)
        if value is not None:
            it[name] = value
    it.mtime = os.path.getmtime(path)
    it.store()


def second_name(src, dest):
    os.makedirs(os.path.dirname(dest), exist_ok=True)
    try:
        os.link(src, dest)
    except OSError:
        D().intake.copy_plain(src, dest)


def forget_check(it, path, length):
    """The song is off the list of what's wrong, and the nightly check has its answer for the new file."""
    d, st = D(), os.stat(path)
    data = d.health()
    with d._health["lock"]:
        old = data["files"].get(d.rel(path))
        data["files"][d.rel(path)] = [st.st_size, int(st.st_mtime), int(time.time()), "ok", "", round(length, 2)]
        found = data["albums"].get(str(it.album_id)) or []
        out = []
        for f in found:
            if f[0] in ("decode", "short"):
                left = [x for x in f[2] if int(x) != it.id]
                if left:
                    out.append(d.file_finding(f[0], left))
            else:
                out.append(f)
        if out:
            data["albums"][str(it.album_id)] = out
        else:
            data["albums"].pop(str(it.album_id), None)
    d.health_save()
    return old


def back_on_the_list(it, path, was):
    """After an Undo: what the check said about the old file is true again."""
    if not was:
        return
    d, st = D(), os.stat(path)
    data = d.health()
    with d._health["lock"]:
        data["files"][d.rel(path)] = [st.st_size, int(st.st_mtime)] + list(was[2:])
        kind = {"bad": "decode", "short": "short"}.get(was[3])
        if kind:
            found = data["albums"].setdefault(str(it.album_id), [])
            ids = {it.id}.union(*[map(int, f[2]) for f in found if f[0] == kind])
            found[:] = [d.file_finding(kind, sorted(ids))] + [f for f in found if f[0] != kind]
    d.health_save()


def put(song):
    """(message, undo or None)."""
    d, rec = D(), songs().get(str(song)) or {}
    if rec.get("state") != "here" or not os.path.isfile(rec.get("file") or ""):
        return "That file isn't there any more.", None
    if not rec.get("whole") or rec.get("same") is False:
        return "Refused: " + (rec.get("why") or "the new file isn't whole."), None
    it, path = item_of(song)
    if not it:
        return "That song isn't in the library any more.", None
    new = rec["file"]
    if os.path.splitext(new)[1].lower() != os.path.splitext(path)[1].lower():
        return "Refused: it is another kind of file.", None
    if path in d.shared_paths({it.id}):
        return "Refused: two songs in beets share this file.", None
    if os.stat(path).st_dev != os.stat(new).st_dev:
        return "Refused: the new file isn't beside the library.", None
    dress(new, path)
    if dressed(new) != dressed(path):
        raise OSError("the new file didn't take the old one's tags; nothing was changed")
    os.utime(new)
    fields = {k: it.get(k) for k in SOUND if it.get(k) is not None}
    batch = d.new_batch("%s - %s" % (it.artist, it.title))
    d.inbox.stamp(batch, "%s - %s" % (it.artist, it.title), "repair", song=str(song))
    kept = os.path.join(batch, d.rel(path))
    second_name(path, kept)
    keep(song, batch=batch, kept=kept, path=path, fields=fields)      # before the swap: a stop in between leaves the way back
    os.replace(new, path)
    tell_beets(it, path)
    was = forget_check(it, path, rec["new"]["plays"])
    until = int(time.time() + d.inbox.TRASH_DAYS * 86400)
    keep(song, state="in", was=was, until=until)
    d.nd_rescan_async()
    return "%s is whole again. The old file is in the trash for %g days." % (it.title, d.inbox.TRASH_DAYS), {"op": "repair_undo", "song": str(song)}


def undo(song):
    d, rec = D(), songs().get(str(song)) or {}
    if rec.get("state") != "in":
        return "Nothing to undo there."
    kept, path = rec.get("kept") or "", rec.get("path") or ""
    if not os.path.isfile(kept):
        return "The old file isn't in the trash any more."
    it, now = item_of(song)
    if not it or now != path:
        return "Refused: the song was moved or renamed since. The old file is in the trash."
    new = rec["file"]
    second_name(path, new)
    try:
        beside = path + ".doctor-back"
        if os.path.exists(beside):
            os.remove(beside)
        second_name(kept, beside)
        os.replace(beside, path)
    except BaseException:
        os.remove(new)
        raise
    os.utime(path)                                    # a file with an old time is one that Navidrome has read already
    shutil.rmtree(rec["batch"], ignore_errors=True)
    tell_beets(it, path, rec.get("fields"))
    back_on_the_list(it, path, rec.get("was"))
    keep(song, state="here", batch=None, kept=None, until=None, was=None)
    d.nd_rescan_async()
    return "The old file of %s is back." % it.title


def throw(rec):
    """The new file into the Inbox's trash, where Restore gives it a folder in the Inbox."""
    box, path = D().inbox, rec["file"]
    os.makedirs(box.INBOX_TRASH, exist_ok=True)
    name = "Repair " + os.path.basename(path)
    batch = box.free_name(os.path.join(box.INBOX_TRASH, time.strftime("%Y-%m-%d_%H%M%S") + " " + name))
    box.stamp(batch, name, "file", **{"from": path, "folder": name, "rel": os.path.basename(path)})
    dest = os.path.join(batch, name, os.path.basename(path))
    os.makedirs(os.path.dirname(dest), exist_ok=True)
    D().intake.move_any(path, dest)


def away(song):
    rec = songs().get(str(song)) or {}
    if rec.get("state") != "here":
        return "That file isn't there any more."
    if os.path.isfile(rec.get("file") or ""):
        throw(rec)
    keep(song, state="away", file=None, new=None)     # the record stays, or the same file would be waited for again
    return "Threw the new file away. Yours is as it was."


def restore(batch):
    """Restore on a repair's trash batch: the same as Undo."""
    for song, rec in list(songs().items()):
        if rec.get("state") == "in" and rec.get("batch") and os.path.realpath(rec["batch"]) == os.path.realpath(batch):
            return undo(song)
    return None


def tidy():
    now = time.time()
    for song, rec in list(songs().items()):
        if rec.get("state") == "in" and not os.path.isfile(rec.get("kept") or ""):
            keep(song, gone=True)                      # the old file left the trash: nothing to undo
            keep(song, asked=rec.get("asked"), state="away")
        elif rec.get("state") == "here" and now - rec.get("came", now) > FORGOTTEN:
            away(song)
        elif rec.get("state") == "away" and song not in load_want():
            keep(song, gone=True)


# ---------------------------------------------------------------- the worker

def listen_to_short():
    """How the files end that the nightly check found too short. Kept with the time and size of each."""
    d = D()
    r, data = d.report(), d.health()
    with d._health["lock"]:
        short = {k: list(v) for k, v in data["files"].items() if v[3] == "short"}
        known = dict(data.get("ends") or {})
    told = {}
    for i in r["items"].values():
        key = d.rel(i["path"])
        st = short.get(key)
        if st:
            old = known.get(key)
            told[key] = old if old and old[:2] == st[:2] and old[2] else [st[0], st[1], ends(i["path"], st[5]) if d.FFMPEG and i["exists"] else None]
    if told != known:
        with d._health["lock"]:
            data["ends"] = told
        d.health_save()


def tell(item, st, of):
    """What api/state says more about a song that is too short."""
    known = (D().health().get("ends") or {}).get(item["path"])
    item["plays"], item["of"] = st[5] if len(st) > 5 else None, of
    item["ends"] = known[2] if known and known[:2] == list(st[:2]) else None


def tick():
    claim()
    for song, rec in list(songs().items()):
        if rec.get("state") == "checking":
            try:
                check(song)
            except Exception as e:
                traceback.print_exc()
                keep(song, state="here", whole=False, same=None, why="Doctor couldn't check this file: %s" % e)
    tidy()


def worker():
    D().bind_beets()
    looked = 0
    while True:
        try:
            tick()
            if time.time() - looked > 3600 or not D()._health["running"] and looked < (D().health().get("run") or {}).get("finished", 0):
                looked = time.time()
                listen_to_short()
        except Exception:
            traceback.print_exc()
        _st["kick"].wait(5 if wanted() else 20)
        _st["kick"].clear()


def start():
    threading.Thread(target=worker, daemon=True).start()


# ---------------------------------------------------------------- by itself: how alike two files sound

RATE, N, HOP, BINS, SEG = 11025, 4096, 1024, 36, 215


def heard(path):
    """(how strong each pitch is, ten times a second; which pitches those are)."""
    import numpy as np
    r = subprocess.run([os.environ.get("FFMPEG") or shutil.which("ffmpeg") or "ffmpeg", "-nostdin", "-v", "quiet", "-i", path, "-map", "0:a:0",
                        "-ac", "1", "-ar", str(RATE), "-t", "1200", "-f", "s16le", "-"], capture_output=True)
    x = np.frombuffer(r.stdout[:len(r.stdout) // 2 * 2], dtype="<i2").astype(np.float32) / 32768
    count = (len(x) - N) // HOP + 1
    if count < 100:
        return None
    freq = np.fft.rfftfreq(N, 1 / RATE)
    use = (freq > 130) & (freq < 2500)
    window, out = np.hanning(N).astype(np.float32), []
    for a in range(0, count, 512):
        rows = np.lib.stride_tricks.sliding_window_view(x[a * HOP:a * HOP + (min(512, count - a) - 1) * HOP + N], N)[::HOP] * window
        out.append(np.sqrt(np.abs(np.fft.rfft(rows, axis=1))[:, use]).astype(np.float32))
    return np.concatenate(out), freq[use]


def chroma(song, speed=1.0):
    """The strength of each third of a semitone, whatever the octave and the loudness, as if it had been played so much slower."""
    import numpy as np
    strong, freq = song
    at = BINS * np.log2(freq * speed / 440)
    low = np.floor(at).astype(int)
    to, row = np.zeros((len(freq), BINS), np.float32), np.arange(len(freq))
    to[row, low % BINS] = 1 - (at - low)
    to[row, (low + 1) % BINS] = at - low
    c = strong @ to
    c = c - c.mean(1, keepdims=True)
    return c / (np.linalg.norm(c, axis=1, keepdims=True) + 1e-3)


def likeness(one, other):
    """Six pieces of 20 s of the one, each looked for in the other, at every speed a record player may have had."""
    import numpy as np
    if one is None or other is None:
        return None
    a = chroma(one)
    count = len(other[0])
    seg = min(SEG, len(a) // 2, count // 2)
    size, best = 1, 0.0
    while size < count * 1.1 + seg:
        size *= 2
    starts = np.linspace(len(a) * 0.08, max(len(a) * 0.08, len(a) * 0.92 - seg), 6).astype(int)
    parts = [np.conj(np.fft.rfft(a[s:s + seg], size, axis=0)) for s in starts]
    for speed in np.arange(0.94, 1.0601, 0.005):
        b = chroma(other, speed)
        t = np.arange(0, count - 1, speed)
        low = t.astype(int)
        part = (t - low)[:, None]
        c = b[low] * (1 - part) + b[low + 1] * part
        whole = np.fft.rfft(c, size, axis=0)
        best = max(best, float(np.median([np.fft.irfft((whole * p).sum(1), size)[:max(1, len(c) - seg)].max() / seg for p in parts])))
    return best


if __name__ == "__main__" and sys.argv[1:2] == ["same"]:
    told = likeness(heard(sys.argv[2]), heard(sys.argv[3]))
    print("none" if told is None else "%.3f" % told)

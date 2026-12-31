#!/usr/bin/env python3
"""Atlas's beets engine: the work behind Atlas's Inbox, done with the same beets, config, plugins and library as
beets-flask. Library Doctor runs it inside its container (BEETSDIR=/config/beets), one command per process, so a plugin
or a MusicBrainz hiccup can never take Doctor down:

  atlas_beets.py lookup DIR [--id ID_OR_LINK] [--artist A] [--album T] [--limit 6]
      Every album beets finds in DIR, each with its candidate matches: percent, release details, track-by-track
      comparison (which file went to which track, missing tracks, files left over). Which albums are already in the
      library is Doctor's to say (doctor_inbox.have_already), asked each time the Inbox is read. --id takes a
      MusicBrainz release or a Spotify album, as an id or a link.
  atlas_beets.py import DIR [--choice N=ID|N=asis|N=skip ...] [--dup keep|remove|skip] [--set FIELD=VALUE ...]
                        [--same-titles] [--same TRACK_ID=FILE ...]
      Imports DIR the way beets would, but with the choices made in Atlas instead of at a prompt. An album
      without a --choice stays where it is.
  atlas_beets.py unimport ALBUM_ID DEST_DIR
      Undo for an import: moves the album's files (and its cover) into DEST_DIR and removes the album from the beets
      library, keeping the files.
  atlas_beets.py check
      Which beets, which plugins loaded (and which configured ones didn't), where the library is.
  atlas_beets.py backfill [--no-key] [--key-limit N] [--no-bpm] [--no-lyrics] [--gap 3]
      Fills in the musical key (from Atlas's songkeys.json, which has AudioMuse's), BPM (autobpm) and lyrics (lyrics
      plugin) for tracks that don't have them yet; a track where no BPM or lyrics are found is tried again after 30
      days. The key goes into the file's own key tag and no other tag changes; a file that has a key under any name
      is left alone. The key step waits until it is switched on (songkeys-on), except when --key-limit is given: that
      is a trial by hand, and stops once N songs got their key. Doctor runs the fill-in nightly.
  atlas_beets.py songkeys-on
      Switches the nightly key step on (the file keys-on in Doctor's data folder).
  atlas_beets.py songkeys-undo [--dry]
      Takes the keys the fill-in wrote back out, and switches the key step off so they stay out: only songs whose
      file and beets both still have the key that was written. --dry counts and changes nothing.
  atlas_beets.py readd PATH [PATH ...]
      Adds files that are back in the library folder (a restore from the trash) to the beets library as one album,
      from the tags already in them.
  atlas_beets.py rename ALBUM_ID [--album=TITLE] [--disambig=TEXT]
      Atlas's Rename: a new title and/or disambiguation (albumdisambig) for an album. beets rewrites the tags and moves
      the folder to match, as `beet modify -a` would; the album's other files follow it.
  atlas_beets.py english ALBUM_ID [--english=TEXT] [--track=ITEM_ID=TEXT ...]
      Atlas's English names: the album's (albumversion) and its songs' (subtitle), which Navidrome shows in brackets
      after the title. The title, the folder and the files' names stay as they are; only those two tags change. An
      empty TEXT takes the name off. Needs plugins/engtitles.py in beets' pluginpath (switched on or not).
  atlas_beets.py english-find [ALBUM_ID ...]
      English names to suggest, for Doctor's nightly look. No album: the albums that still lack one. With albums: what
      MusicBrainz, Apple's catalogue and a reading in Latin letters offer for each. Writes nothing.
  atlas_beets.py artist NAME [--mbid=MBID] --english=TEXT
      Atlas's English name for an artist: their sort name on every album and song that credits them, which Navidrome
      searches. The artist's name and the folders stay as they are. An empty TEXT takes it off.

The last line of stdout is one JSON object. Exit code 0 when it has "ok": true, 1 otherwise.
"""
import argparse
import json
import os
import re
import sqlite3
import sys
import time
import traceback
import unicodedata

from doctor_intake import BY_LOOK, move_any, spelled, unique      # beside this file; it only needs the standard library

OUT = sys.stdout
sys.stdout = sys.stderr          # anything beets or a plugin prints goes to stderr; stdout carries only our JSON

# Packages some beets plugins need (librosa for autobpm, bs4 for lyrics) live in Doctor's data folder, so they survive
# app updates. Appended to the path, so the container's own packages always win (the install pins any package both
# have to the container's version). Kept per Python version: a new Python in the image just reports them missing.
DATA = os.environ.get("DOCTOR_DATA") or os.path.join(os.environ.get("BEETSDIR", "/config/beets"), "library-doctor")
EXTRAS = os.path.join(DATA, "pylib-%d.%d" % sys.version_info[:2])
if os.path.isdir(EXTRAS):
    sys.path.append(EXTRAS)
os.environ.setdefault("NUMBA_CACHE_DIR", "/tmp/numba-cache")
RETRY_DAYS = 30

MBID = re.compile(r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}", re.I)
# A Spotify album (spotlink1): its 22-letter ID, its open.spotify.com/album/ link (a country part such as intl-de/ and
# the ?si= on the end are fine) or a spotify:album: URI. beets' Spotify plugin looks it up. Spotify's IDs are
# case-sensitive, so unlike a MusicBrainz ID it is never lowercased. doctor_inbox.SPOTIFY_ALBUM is the same pattern.
SPOTIFY = re.compile(r"(?:^|open\.spotify\.com/(?:intl-[A-Za-z-]+/)?album/|spotify:album:)([0-9A-Za-z]{22})(?![0-9A-Za-z])")
DUP ={"keep": "KEEP", "remove": "REMOVE", "skip": "SKIP"}
SET_FIELDS = {"album", "albumartist", "artist", "year", "original_year", "genre", "label", "catalognum", "comments",
              "albumtype", "albumdisambig", "country", "media", "composer", "grouping"}


def done(obj, code=0):
    OUT.write(json.dumps(obj, ensure_ascii=False, default=str) + "\n")
    OUT.flush()
    sys.exit(code)


def fail(msg, **extra):
    done(dict(ok=False, error=msg, **extra), 1)


def text(v):
    if isinstance(v, bytes):
        return v.decode("utf-8", "replace")
    return v


def release_id(s):
    """The release a pasted link or id names: a MusicBrainz release ID (lowercased) or a Spotify album ID (as it is).
    None for anything else."""
    s = (s or "").strip()
    m = SPOTIFY.search(s)
    if m:
        return m.group(1)
    m = MBID.search(s)
    return m.group(0).lower() if m else None


def same_release(a, b):
    """MusicBrainz IDs compare in any case, Spotify's only exactly."""
    a, b = a or "", b or ""
    return a == b or bool(MBID.fullmatch(b)) and a.lower() == b.lower()


PLUGINS = {}


def setup(wait=None):
    """beets, its plugins and the library. wait: seconds to wait for a library another program is writing to (beets'
    own setting is 5)."""
    from beets import config, plugins, ui
    config.resolve()
    if wait:
        config["timeout"] = max(float(wait), config["timeout"].as_number())
    plugins.load_plugins()
    want = list(plugins.get_plugin_names())
    have = sorted({getattr(p, "name", p.__class__.__name__.lower()) for p in plugins.find_plugins()})
    PLUGINS.update(configured=want, loaded=have, missing=sorted(n for n in want if n not in have))
    lib = ui._open_library(config)
    plugins.send("library_opened", lib=lib)
    if os.environ.get("ATLAS_LRCLIB_URL") and "lyrics" in have:   # tests only: a stand-in for lrclib.net
        from beetsplug import lyrics as _ly
        base = os.environ["ATLAS_LRCLIB_URL"].rstrip("/")
        _ly.LRCLib.BASE_URL, _ly.LRCLib.GET_URL, _ly.LRCLib.SEARCH_URL = base, base + "/get", base + "/search"
    return config, lib


def cmd_check(a):
    config, lib = setup()
    import beets
    done({"ok": True, "beets": beets.__version__, "plugins": PLUGINS, "library": text(lib.path),
          "directory": text(lib.directory), "albums": len(lib.albums()),
          "mode": "move" if config["import"]["move"].get() else "copy" if config["import"]["copy"].get() else "in place",
          "write": bool(config["import"]["write"].get()),
          "extras": EXTRAS if os.path.isdir(EXTRAS) else None,
          "lyricsSources": config["lyrics"]["sources"].get() if "lyrics" in PLUGINS.get("loaded", []) else None})


def _alive(pid):
    try:
        os.kill(pid, 0)
        return True
    except (OSError, ValueError):
        return False


# ---------------------------------------------------------------- the musical key (songkey1)
#
# Joey, Dec 16: "What would be best for longevity and redundancy, do." Every song gets the key it is in written
# into its own key tag, so the key is still there when AudioMuse and Atlas are not. Atlas hands the keys over in
# atlas/songkeys.json (server/atlas.py, songkeys_merge): rows under "t<beets item id>", each with the song's path and
# the key's short name ("Em", "F#"). The rules, each of them learnt from this library:
#   - One tag only. The file is opened with MediaFile, the key is set and it is saved, so every other tag stays as
#     it was. A whole-item write (item.write, try_write) would push every beets field into the file and take out
#     tags beets holds no value for.
#   - Never beside or over another key. A file with a key under any name (INITIALKEY, KEY, TKEY, the M4A atom) is
#     left alone, and so is a song beets has a key for. KEY is one beets can't see, and Navidrome reads both.
#   - The short name only. beets reads "A# minor" as "Am"; "A#m" goes through as it is. It is checked after setting.
#   - The file first, then beets, with the file's new time. A key in beets alone would be wiped by the weekly
#     `beet update`, which copies the file's tags over beets'.
#   - The row must be this file's: beets hands a removed song's number to the next import, so the row's path has to
#     be the item's path.
#   - Nothing is written that isn't noted first. A line goes into the list before the file is saved, so a run that is
#     cut off can't leave a worked-out key that looks like the file's own.
#   - A library another program holds for a minute ends the run (sqlite3.OperationalError goes all the way out).
#     Trying the same store again in the same process does not work: beets has by then forgotten what had changed, or
#     still holds its own lock. The next night reads the list and tells beets.
# What was written is marked twice: on the item in beets (atlas_key_source = audiomuse, and atlas_key_written, the key
# itself, so a key corrected by hand later is known for one), and in DATA/backfill-keys.jsonl, two lines per file: path
# and key before the save, then again with the file's size and time before ("old") and after ("new"). An empty key
# means it was taken out. Doctor reads that list to carry "It's fine" marks over to the file's new time
# (doctor_inbox.carried_fine).

KEY_TAGS = frozenset(r + m for r in ("C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B") for m in ("", "m"))
KEY_NAMES = ("key", "initialkey", "initial key", "initial_key", "tkey")
KEY_SOURCE = "atlas_key_source"
KEY_WRITTEN = "atlas_key_written"
KEY_WAIT = 60                    # seconds to wait for a library that is being written to


def songkeys_file():
    return os.environ.get("DOCTOR_SONGKEYS") or os.path.join(os.environ.get("BEETSDIR", "/config/beets"), "atlas", "songkeys.json")


def keys_journal():
    return os.path.join(DATA, "backfill-keys.jsonl")


def keys_switch():
    return os.path.join(DATA, "keys-on")


def read_songkeys(path):
    """Atlas's rows, {song: row}. {} when the file is missing, unreadable or of a kind this helper doesn't know:
    then there is nothing to do tonight, and that is never an error."""
    try:
        with open(path, encoding="utf-8") as fh:
            d = json.load(fh)
        songs = d.get("songs") if d.get("v") == 1 else None
        return songs if isinstance(songs, dict) else {}
    except (OSError, ValueError, AttributeError):
        return {}


def key_tag_names(names):
    """Which of a file's tag names hold a musical key, whatever the format calls it: Vorbis KEY and INITIALKEY, ID3's
    TKEY and TXXX:INITIALKEY, the M4A atom ----:com.apple.iTunes:initialkey."""
    return [n for n in names if str(n).rsplit(":", 1)[-1].strip().lower() in KEY_NAMES]


def file_key(f):
    """The key a file's own tags carry, under any name, or "". f is an open MediaFile. beets knows one name per
    format; players and Navidrome read more, so the raw tags are looked at too."""
    try:
        if f.initial_key:
            return str(f.initial_key)
    except Exception:
        pass
    tags = getattr(f.mgfile, "tags", None)
    try:
        names = key_tag_names(list(tags.keys())) if tags is not None else []
    except Exception:
        return ""
    for n in names:
        try:
            v = tags[n]
            v = getattr(v, "text", v)                 # an ID3 frame
            vals = [str(text(bytes(x) if isinstance(x, bytes) else x)).strip() for x in (v if isinstance(v, (list, tuple)) else [v])]
        except Exception:
            vals = ["?"]
        for x in vals:                                # every value: the first can be empty and the second not
            if x:
                return x
    return ""


def file_stat(path):
    st = os.stat(path)
    return [st.st_size, int(st.st_mtime)]


def written_keys():
    """{path under the library: key} of every file the fill-in has written a key into, from its list; "" for a file
    the key was taken out of again."""
    out = {}
    try:
        with open(keys_journal(), encoding="utf-8") as fh:
            for line in fh:
                try:
                    e = json.loads(line)
                    out[e["path"]] = e["tag"]
                except (ValueError, KeyError, TypeError):
                    pass
    except OSError:
        pass
    return out


def note_key(relp, tag, old=None, new=None):
    """One line in the list of written files. Raises when it can't be written: then the file must not be either."""
    e = {"path": relp, "tag": tag, "at": int(time.time())}
    if new:
        e.update(old=old, new=new)
    with open(keys_journal(), "a", encoding="utf-8") as fh:
        fh.write(json.dumps(e) + "\n")


def open_tags(path, v23):
    """A file's tags, to be saved as the kind they are: an MP3 with ID3v2.3 tags stays that."""
    from mediafile import MediaFile
    f = MediaFile(path, id3v23=v23)
    if f.type == "mp3" and tuple(getattr(f.mgfile.tags, "version", (2, 4, 0)))[:2] == (2, 3):
        f.id3v23 = True
    return f


def fill_key(lib, iid, rows, libdir, ours):
    """One song's key into its file and into beets. Returns "written", or why not. A library that can't be written to
    raises sqlite3.OperationalError."""
    from beets import config
    v23 = config["id3v23"].get(bool)
    it = lib.get_item(iid)
    if it is None:
        return "gone"
    if it.initial_key:
        return "has a key"
    row = rows.get("t%d" % iid) or {}
    tag = row.get("tag")
    if tag not in KEY_TAGS:
        return "no key known"
    path = os.fsdecode(it.path)
    relp = os.path.relpath(path, libdir)              # as Doctor names a file (library_doctor.rel)
    if unicodedata.normalize("NFC", relp) != row.get("path"):
        return "another file"                         # the number was handed on, or the file moved: Atlas's next build
    try:
        before = file_stat(path)
        f = open_tags(it.path, v23)
        behind = it.current_mtime() > (it.mtime or 0)     # beets hasn't read this file since it last changed
    except Exception as ex:
        print("key: can't read", path, ex)
        return "unreadable"
    have = file_key(f)
    it.initial_key = tag
    if it.initial_key != tag:
        return "spelling"
    if have:
        if ours.get(relp) != have or have != tag or not f.initial_key:
            return "file has a key"
        # Ours: written in an earlier run that was cut off before beets was told. Tell it now.
    else:
        try:
            note_key(relp, tag)                       # before the file, never after it
        except OSError as ex:
            print("key: can't write the list of written files, so not the file either:", ex)
            return "unwritten"
        try:
            f.initial_key = tag
            f.save()
            if open_tags(it.path, v23).initial_key != tag:
                raise ValueError("the key doesn't read back")
        except Exception as ex:
            print("key: couldn't write", path, ex)
            try:
                note_key(relp, "")
            except OSError:
                pass
            return "unwritten"
        try:
            note_key(relp, tag, before, file_stat(path))
        except OSError as ex:
            print("key: written, but its time isn't in the list:", path, ex)
    it[KEY_SOURCE], it[KEY_WRITTEN] = "audiomuse", tag
    if not behind:
        it.mtime = it.current_mtime()                 # beets is level with the file again; else the weekly update reads it
    it.store()
    return "written"


def fill_keys(lib, st, save, write, limit=0):
    """The fill-in's key step: every song beets has no key for and Atlas has one for."""
    k = {"todo": 0, "done": 0, "written": 0, "left": {}}
    st["key"] = k
    if not write:
        k["off"] = "beets is set not to write tags"
        return
    if limit <= 0 and not os.path.exists(keys_switch()):
        k["off"] = "not switched on yet (atlas_beets.py songkeys-on)"
        return
    rows = read_songkeys(songkeys_file())
    k["known"] = len(rows)
    libdir = os.path.realpath(os.fsdecode(lib.directory))
    todo = [it.id for it in lib.items()
            if not it.initial_key and (rows.get("t%d" % it.id) or {}).get("tag") in KEY_TAGS]
    k["todo"] = len(todo)
    st.update(step="key")
    save()
    ours = written_keys() if todo else {}
    for n, iid in enumerate(todo, 1):
        try:
            how = fill_key(lib, iid, rows, libdir, ours)
        except sqlite3.OperationalError:
            raise
        except Exception as ex:
            print("key failed on item", iid, ex)
            how = "failed"
        if how == "written":
            k["written"] += 1
        else:
            k["left"][how] = k["left"].get(how, 0) + 1
        k["done"] = n
        if n % 25 == 0 or n == len(todo):
            save()
        if 0 < limit <= k["written"]:
            break


def cmd_songkeys_on(a):
    os.makedirs(DATA, exist_ok=True)
    with open(keys_switch(), "a"):
        pass
    done({"ok": True, "on": True})


def cmd_songkeys_undo(a):
    """Take the written keys back out of every song whose file and beets still have the key that was written."""
    config, lib = setup(wait=KEY_WAIT)
    from beets import ui
    v23 = config["id3v23"].get(bool)
    libdir = os.path.realpath(os.fsdecode(lib.directory))
    out = {"ok": True, "dry": bool(a.dry), "marked": 0, "removed": 0, "left": {}}

    def left(why):
        out["left"][why] = out["left"].get(why, 0) + 1

    if not a.dry:
        if not ui.should_write():
            fail("beets is set not to write tags.")
        if os.path.exists(keys_switch()):             # first, or tonight's fill-in puts them all back
            os.remove(keys_switch())
    ours = written_keys()
    for it0 in list(lib.items()):
        if it0.get(KEY_SOURCE) != "audiomuse":
            continue
        out["marked"] += 1
        it = lib.get_item(it0.id)
        if it is None:
            left("gone")
            continue
        wrote = it.get(KEY_WRITTEN)
        relp = os.path.relpath(os.fsdecode(it.path), libdir)
        try:
            f = open_tags(it.path, v23)
            out_already = not f.initial_key and ours.get(relp) == ""      # an undo that was cut off: only beets is left
            if not wrote or it.initial_key != wrote or (f.initial_key != wrote and not out_already):
                left("changed since")
                continue
            if a.dry:
                out["removed"] += 1
                continue
            behind = it.current_mtime() > (it.mtime or 0)
            if not out_already:
                before = file_stat(it.path)
                note_key(relp, "")
                del f.initial_key
                f.save()
                note_key(relp, "", before, file_stat(it.path))
        except Exception as ex:
            print("key: couldn't take it out of", os.fsdecode(it.path), ex)
            left("unwritten")
            continue
        it.initial_key = None
        del it[KEY_SOURCE]
        del it[KEY_WRITTEN]
        if not behind:
            it.mtime = it.current_mtime()
        it.store()
        out["removed"] += 1
    done(out)


def cmd_backfill(a):
    """Fill in what imports missed: the musical key from Atlas's list (fill_keys), BPM (autobpm) for tracks without
    one, then lyrics for tracks without them. A track where no BPM or lyrics were found is tried again after
    RETRY_DAYS. One run at a time; progress in DATA/backfill.json."""
    os.makedirs(DATA, exist_ok=True)
    lock, status = os.path.join(DATA, "backfill.lock"), os.path.join(DATA, "backfill.json")
    for _ in range(2):
        try:
            fd = os.open(lock, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o644)
            os.write(fd, str(os.getpid()).encode())
            os.close(fd)
            break
        except FileExistsError:
            try:
                pid = int(open(lock).read().strip() or 0)
            except (OSError, ValueError):
                pid = 0
            if pid and _alive(pid):
                done({"ok": True, "running": True, "pid": pid})
            os.remove(lock)
    else:
        fail("Couldn't take the backfill lock.")
    st = {"started": time.time(), "finished": None, "step": "starting", "key": None, "bpm": None, "lyrics": None, "error": None}

    def save():
        tmp = status + ".tmp"
        with open(tmp, "w") as fh:
            json.dump(st, fh)
        os.replace(tmp, status)

    save()
    try:
        config, lib = setup(wait=KEY_WAIT)
        from beets import plugins, ui
        by = {getattr(p, "name", ""): p for p in plugins.find_plugins()}
        write = ui.should_write()
        cutoff = time.time() - RETRY_DAYS * 86400

        def due(item, key):
            try:
                return float(item.get(key) or 0) < cutoff
            except (TypeError, ValueError):
                return True

        if not a.no_key:          # first, and on its own: it needs no plugin and no network, and must not wait
            try:                  # behind the others or stop them
                fill_keys(lib, st, save, write, a.key_limit)
            except sqlite3.OperationalError:
                raise             # the library is held: nothing more can be stored in this run
            except Exception as ex:
                traceback.print_exc()
                st["key"] = dict(st.get("key") or {}, error=str(ex) or ex.__class__.__name__)
            save()
        if "autobpm" in by and not a.no_bpm:
            items = [i for i in lib.items("bpm:0") if due(i, "atlas_bpm_tried")]
            st.update(step="bpm", bpm={"todo": len(items), "done": 0, "found": 0})
            save()
            for n, it in enumerate(items, 1):
                try:
                    by["autobpm"].calculate_bpm([it], write=write, force=False, quiet=True)
                except Exception as ex:
                    print("autobpm failed on", it.path, ex)
                it.load()
                if it.bpm:
                    st["bpm"]["found"] += 1
                else:
                    it["atlas_bpm_tried"] = str(time.time())
                    it.store()
                st["bpm"]["done"] = n
                if n % 5 == 0 or n == len(items):
                    save()
        if "lyrics" in by and not a.no_lyrics:
            items = [i for i in lib.items("lyrics::^$") if due(i, "atlas_lyrics_tried")]
            st.update(step="lyrics", lyrics={"todo": len(items), "done": 0, "found": 0})
            save()
            for n, it in enumerate(items, 1):
                t0 = time.time()
                try:
                    by["lyrics"].add_item_lyrics(it, write)
                except Exception as ex:
                    print("lyrics failed on", it.path, ex)
                it.load()
                if it.lyrics:
                    st["lyrics"]["found"] += 1
                else:
                    it["atlas_lyrics_tried"] = str(time.time())
                    it.store()
                st["lyrics"]["done"] = n
                if n % 5 == 0 or n == len(items):
                    save()
                time.sleep(max(0.0, a.gap - (time.time() - t0)))
        st.update(step="done", finished=time.time())
    except Exception as ex:
        st.update(step="stopped", error=str(ex) or ex.__class__.__name__)
        raise
    finally:
        save()
        try:
            os.remove(lock)
        except OSError:
            pass
    done(dict(st, ok=True))


def pct(dist):
    try:
        return max(0, min(100, round((1 - float(dist)) * 100)))
    except Exception:
        return 0


def fit(dist):
    """The same without the songs of the release that aren't there: how well one song by itself matches the album it is on."""
    try:
        gone = dist._penalties.get("missing_tracks") or []
        each = dist._weights["missing_tracks"]
        most = dist.max_distance - each * len(gone)
        return max(0, min(100, round((1 - (dist.raw_distance - each * sum(gone)) / most) * 100))) if most > 0 else None
    except Exception:
        return None


def penalties(dist):
    try:
        return sorted({k.replace("_", " ") for k in dist.keys()})
    except Exception:
        return []


def album_summary(info, n_files):
    g = lambda k: getattr(info, k, None)
    tracks = list(g("tracks") or [])
    return {
        "id": g("album_id"), "source": g("data_source") or "MusicBrainz", "album": g("album"), "artist": g("artist"),
        "year": g("year"), "original_year": g("original_year"), "label": g("label"), "catalognum": g("catalognum"),
        "country": g("country"), "media": g("media"), "mediums": g("mediums"), "albumtype": g("albumtype"),
        "albumtypes": list(g("albumtypes") or []),
        "albumdisambig": g("albumdisambig"), "releasegroup_id": g("releasegroup_id"), "barcode": g("barcode"),
        "va": bool(g("va")), "tracks": len(tracks), "files": n_files,
    }


def item_row(item):
    return {
        "file": os.path.basename(text(item.path) or ""), "path": text(item.path), "title": item.get("title"),
        "artist": item.get("artist"), "track": item.get("track"), "disc": item.get("disc"),
        "length": round(item.get("length") or 0, 1), "format": item.get("format"), "bitdepth": item.get("bitdepth"),
        "samplerate": item.get("samplerate"), "bitrate": item.get("bitrate"),
    }


def track_row(t):
    return {"title": getattr(t, "title", None), "artist": getattr(t, "artist", None), "index": getattr(t, "index", None),
            "medium": getattr(t, "medium", None), "medium_index": getattr(t, "medium_index", None),
            "length": round(getattr(t, "length", None) or 0, 1), "id": getattr(t, "track_id", None), "disambig": getattr(t, "trackdisambig", None)}


def compare(match, items):
    """Track by track: every candidate track in order with the file beets put on it, then the files it didn't use."""
    mapping = dict(match.mapping)                     # item -> TrackInfo
    by_track = {id(t): it for it, t in mapping.items()}
    rows = []
    for t in match.info.tracks:
        it = by_track.get(id(t))
        row = {"track": track_row(t), "file": item_row(it) if it is not None else None}
        if it is not None:
            row["lengthDiff"] = round((it.get("length") or 0) - (getattr(t, "length", None) or 0), 1)
            row["titleSame"] = (it.get("title") or "").strip().lower() == (getattr(t, "title", None) or "").strip().lower()
        rows.append(row)
    extra = [item_row(it) for it in getattr(match, "extra_items", []) or []]
    used = set(id(i) for i in mapping)
    for it in items:
        if id(it) not in used and not any(e["path"] == text(it.path) for e in extra):
            extra.append(item_row(it))
    return rows, extra


def same_title(a, b, apart=None):
    """Two titles that name the same song: case, punctuation and a bracketed note (Remastered, feat. X) aside. Songs that are
    as long as each other (apart: by how many seconds not) may also be the same by the look of their titles: "DEEP SPACE" and
    "D ☰ ☰ P $ P Λ C E" (Dec 30: Blank Banshee's could not be added, and nobody could say it was the same song)."""
    n = lambda s: re.sub(r"[\W_]+", "", re.sub(r"[\(\[][^\)\]]*[\)\]]", "", s))
    plain = lambda s: n(unicodedata.normalize("NFKC", s or "").casefold())
    if plain(a) and plain(a) == plain(b):
        return True
    return apart is not None and apart <= BY_LOOK and bool(n(spelled(a))) and n(spelled(a)) == n(spelled(b))


def seconds_apart(item, track):
    """How much longer or shorter a file is than a track, or None when that isn't known."""
    a, b = item.get("length") or 0, getattr(track, "length", None) or 0
    return abs(a - b) if a and b else None


def make_session_class():
    """Made when it is needed, so that `import beets` comes after the arguments are read."""
    from beets import importer

    class AtlasSession(importer.ImportSession):
        """Answers every question beets would ask with what was chosen in Atlas."""

        def __init__(self, lib, paths, choices=None, dup="skip", same_titles=False, same=()):
            super().__init__(lib, None, paths, None)
            self.choices = choices or {}
            self.dup = dup
            self.same_titles = same_titles
            self.same = set(same)       # (track id, file): Joey said that this file is that song
            self.root = os.path.dirname(paths[0]) if os.path.isfile(paths[0]) else paths[0]
            self.tasks = []
            self.n = 0

        def should_resume(self, path):
            return False

        def _index(self, task):
            if getattr(task, "_atlas_n", None) is None:
                task._atlas_n = self.n
                self.n += 1
                self.tasks.append(task)
            return task._atlas_n

        def choose_match(self, task):
            n = self._index(task)
            want = self.choices.get(n)
            if want == "skip":
                return importer.Action.SKIP
            if want == "asis":
                return importer.Action.ASIS
            if want:
                for m in task.candidates:
                    if same_release(getattr(m.info, "album_id", ""), want):
                        return self.checked(task, m)
                # The chosen release wasn't among the candidates found from the tags: look it up by id.
                task.lookup_candidates([want])
                for m in task.candidates:
                    if same_release(getattr(m.info, "album_id", ""), want):
                        return self.checked(task, m)
                task._atlas_error = (f"MusicBrainz didn't return release {want}" if MBID.fullmatch(want)
                                     else f"Spotify didn't return album {want}")
                return importer.Action.SKIP
            task._atlas_error = "no choice was made for it"
            return importer.Action.SKIP

        def checked(self, task, m):
            """--same-titles (a merge into an album you have, matched to that album's release whatever the files
            looked like): a file only goes onto a track that has its title. Otherwise beets would rename any file to
            fit the release, and the merge would then take it for a song you already have. The files that don't are left
            where they are and the rest go in (Dec 24: ten songs downloaded one by one are one folder now, and one odd
            one shouldn't keep the other nine out); with none that fits, nothing goes in. A file that is as long as the
            track beets puts it on may still be that song under another name: _atlas_ask holds those, for the page to ask
            about, and a yes comes back as --same."""
            if self.same_titles:
                file = lambda it: os.path.relpath(text(it.path), self.root)
                odd = {it: t for it, t in m.mapping.items() if (str(t.track_id), file(it)) not in self.same and not same_title(it.title, t.title, seconds_apart(it, t))}
                near = lambda it, t: seconds_apart(it, t) is not None and seconds_apart(it, t) <= BY_LOOK
                task._atlas_ask = [{"id": str(t.track_id), "rel": file(it), "title": it.title or os.path.basename(text(it.path) or ""),
                                    "length": round(it.length or 0, 1), "is": track_row(t)} for it, t in odd.items() if t.track_id and near(it, t)]
                extra = [it for it in getattr(m, "extra_items", None) or []]
                if odd and len(odd) == len(m.mapping):
                    it, t = next(iter(odd.items()))
                    task._atlas_error = "“%s” isn’t on the release you have under that name (the nearest track is “%s”)" % (it.title, t.title)
                    return importer.Action.SKIP
                for it in odd:
                    m.mapping.pop(it)
                task._atlas_odd = [it.title or os.path.basename(text(it.path) or "") for it in list(odd) + extra]
            return m

        def choose_item(self, task):
            return importer.Action.ASIS

        def get_duplicate_action(self, task, found_duplicates):
            task._atlas_dups = [getattr(d, "id", None) for d in found_duplicates]
            return getattr(importer.DuplicateAction, DUP.get(self.dup, "SKIP"))

    return AtlasSession


def read_tasks(session):
    from beets.importer import stages, SentinelImportTask
    out = []
    for t in stages.read_tasks(session):
        if isinstance(t, SentinelImportTask) or not getattr(t, "items", None):
            continue
        out.append(t)
    return out


def cmd_lookup(a):
    config, lib = setup()
    from beets import plugins
    from beets.autotag import match as amatch
    path = os.path.abspath(a.dir)
    if not os.path.exists(path):
        fail("That folder isn't there any more.")
    config["import"]["resume"] = False
    config["import"]["incremental"] = False       # a lookup must never be refused because beets saw the folder before
    S = make_session_class()
    session = S(lib, [path])
    session.set_config(config["import"])
    ids = []
    if a.id:
        rid = release_id(a.id)
        if not rid:
            fail("That doesn't look like a MusicBrainz release or a Spotify album (link or id).")
        ids = [rid]
    albums = []
    for task in read_tasks(session):
        items = list(task.items)
        plugins.send("import_task_start", session=session, task=task)
        try:
            if ids:
                cands, rec = amatch.tag_album(task.source, search_ids=ids)
            elif a.artist or a.album:
                cands, rec = amatch.tag_album(task.source, search_artist=a.artist or None, search_name=a.album or None)
            else:
                cands, rec = amatch.tag_album(task.source)
        except Exception as ex:
            fail(f"beets couldn't look this up: {ex}", trace=traceback.format_exc()[-1500:])
        cur_artist = getattr(task, "cur_artist", None) or (items[0].get("albumartist") or items[0].get("artist") if items else None)
        cur_album = getattr(task, "cur_album", None) or (items[0].get("album") if items else None)
        cands = list(cands)[: a.limit]
        out_c = []
        for m in cands:
            rows, extra = compare(m, items)
            out_c.append({
                "pct": pct(m.distance), "fit": fit(m.distance), "distance": round(float(m.distance), 4), "penalties": penalties(m.distance),
                "info": album_summary(m.info, len(items)), "rows": rows, "extra": extra,
                "missing": sum(1 for r in rows if r["file"] is None),
            })
        first_dir = os.path.dirname(text(items[0].path)) if items else path
        albums.append({
            "n": len(albums), "dir": os.path.relpath(first_dir, path) if first_dir != path else ".",
            "files": [item_row(i) for i in items], "tags": {"artist": cur_artist, "album": cur_album},
            "rec": getattr(rec, "name", str(rec)).lower(), "candidates": out_c,
        })
    if not albums:
        fail("beets found no music it can import in this folder.")
    done({"ok": True, "plugins": PLUGINS, "albums": albums, "searched": {"id": ids[0] if ids else None, "artist": a.artist, "album": a.album}})


def parse_set(pairs):
    out = {}
    for p in pairs or []:
        if "=" not in p:
            fail(f"--set needs FIELD=VALUE, got {p!r}")
        k, v = p.split("=", 1)
        k = k.strip()
        if k not in SET_FIELDS:
            fail(f"Atlas can't set {k!r} on import (allowed: {', '.join(sorted(SET_FIELDS))}).")
        out[real_field(k)] = v.replace("$", "$$").replace("%", "$%")
    return out


def real_field(k):
    """beets 2.14 keeps genre and composer as the list fields genres and
    composers; setting the old name would only make a database note that is
    never written to the files."""
    from beets import library
    fixed = library.Item._fields
    if k not in fixed and k + "s" in fixed:
        return k + "s"
    return k


def cmd_import(a):
    config, lib = setup()
    path = os.path.abspath(a.dir)
    if not os.path.exists(path):
        fail("That folder isn't there any more.")
    choices = {}
    for c in a.choice or []:
        n, _, v = c.partition("=")
        if not n.isdigit() or not v:
            fail(f"--choice needs N=ID, N=asis or N=skip, got {c!r}")
        if v not in ("asis", "skip"):
            v = release_id(v)
            if not v:
                fail(f"{c.partition('=')[2]!r} isn't a MusicBrainz release id or a Spotify album id.")
        choices[int(n)] = v
    sets = parse_set(a.set)
    config["import"]["resume"] = False
    config["import"]["incremental"] = False
    config["import"]["quiet"] = False
    config["import"]["timid"] = False
    config["import"]["search_ids"] = []
    # The Inbox is a holding folder: an import always takes the files out of it, whatever beets-flask is set to.
    for k in ("copy", "link", "hardlink", "reflink"):
        config["import"][k] = False
    config["import"]["move"] = True
    if sets:
        config["import"]["set_fields"] = sets
    S = make_session_class()
    same = [tuple(s.split("=", 1)) for s in a.same or [] if "=" in s]
    session = S(lib, [path], choices=choices, dup=a.dup, same_titles=a.same_titles, same=same)
    try:
        session.run()
    except Exception as ex:
        fail(f"beets stopped: {ex}", trace=traceback.format_exc()[-2000:])
    result, problems = [], []
    for task in session.tasks:
        n = task._atlas_n
        err = getattr(task, "_atlas_error", None)
        alb = getattr(task, "album", None)
        if alb is not None and getattr(alb, "id", None):
            alb.load()
            items = list(alb.items())
            result.append({"n": n, "albumId": alb.id, "albumartist": alb.albumartist, "album": alb.album, "year": alb.year,
                           "mbid": alb.mb_albumid, "dir": text(os.path.dirname(items[0].path)) if items else None,
                           "paths": [text(i.path) for i in items], "art": text(alb.artpath) if alb.artpath else None,
                           "odd": getattr(task, "_atlas_odd", []),
                           "dups": getattr(task, "_atlas_dups", []), "dupAction": a.dup if getattr(task, "_atlas_dups", None) else None})
        else:
            why = err or ("you already have this album, so it was skipped" if getattr(task, "_atlas_dups", None) else "beets skipped it")
            problems.append({"n": n, "why": why, "ask": getattr(task, "_atlas_ask", [])})
    if not result:
        fail("Nothing was imported: " + ("; ".join(p["why"] for p in problems) or "beets found no music it can read in this folder"), skipped=problems)
    left = []
    if os.path.isdir(path):
        for root, dirs, files in os.walk(path):
            for f in files:
                left.append(os.path.relpath(os.path.join(root, f), path))
    done({"ok": True, "imported": result, "skipped": problems, "left": left, "plugins": PLUGINS})


def cmd_unimport(a):
    config, lib = setup()
    alb = lib.get_album(int(a.album_id))
    if alb is None:
        fail("That album isn't in the beets library any more.")
    items = list(alb.items())
    if not items:
        fail("That album has no tracks in beets.")
    dest = os.path.abspath(a.dest)
    os.makedirs(dest, exist_ok=True)
    dirs = sorted({os.path.dirname(text(i.path)) for i in items})
    multi = len(dirs) > 1
    moved = []
    for i in items:
        src = text(i.path)
        if not os.path.exists(src):
            continue
        sub = os.path.basename(os.path.dirname(src)) if multi else ""
        dst = unique(os.path.join(dest, sub, os.path.basename(src)))
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        move_any(src, dst)
        moved.append(dst)
    art = text(alb.artpath) if alb.artpath else None
    if art and os.path.exists(art):
        dst = unique(os.path.join(dest, os.path.basename(art)))
        move_any(art, dst)
        moved.append(dst)
    alb.remove(delete=False, with_items=True)
    for d in sorted(dirs, key=len, reverse=True):
        cur = d
        while cur and os.path.isdir(cur) and os.path.realpath(cur) != os.path.realpath(text(lib.directory)):
            rest = [e for e in os.listdir(cur) if e not in (".DS_Store", "Thumbs.db")]
            if rest:
                break
            try:
                os.rmdir(cur)
            except OSError:
                break
            cur = os.path.dirname(cur)
    left = []
    for d in dirs:
        if os.path.isdir(d):
            left += [os.path.join(d, e) for e in os.listdir(d)]
    done({"ok": True, "moved": moved, "dest": dest, "left": left})


def cmd_readd(a):
    config, lib = setup()
    from beets import library
    items, bad = [], []
    for p in a.paths:
        try:
            items.append(library.Item.from_path(os.fsencode(p)))
        except Exception as ex:
            bad.append({"path": p, "why": str(ex)})
    if not items:
        fail("None of the restored files could be read.", bad=bad)
    already = [p for p in a.paths if lib.items(library.PathQuery("path", os.fsencode(p))).get()]
    if already:
        fail("Some of these files are already in the beets library.", already=already)
    alb = lib.add_album(items)
    d = os.path.dirname(text(items[0].path))
    for name in ("cover.jpg", "cover.png", "folder.jpg", "cover.webp"):
        if os.path.exists(os.path.join(d, name)):
            alb.artpath = os.fsencode(os.path.join(d, name))
            alb.store()
            break
    done({"ok": True, "albumId": alb.id, "albumartist": alb.albumartist, "album": alb.album, "tracks": len(items), "bad": bad})


AUDIO_EXT = {".flac", ".mp3", ".m4a", ".aac", ".ogg", ".opus", ".wav", ".aif", ".aiff", ".alac", ".wv", ".ape",
             ".dsf", ".dff", ".wma"}
CLUTTER = (".DS_Store", "Thumbs.db")


def one_line(v):
    """A name typed in Atlas: control characters and line breaks become spaces, runs of spaces one, no ends."""
    return re.sub(r"\s+", " ", re.sub(r"[\x00-\x1f\x7f]", " ", v or "")).strip()


def cmd_rename(a):
    """A new title and/or disambiguation for one album, the way `beet modify -a` would do it (without its templates,
    so a $ or % in the name stays as typed): the album and its tracks in the library, the tags in the files when beets
    writes tags, the album folder when beets moves or copies files. Files beets doesn't track (the animated cover,
    a booklet) follow the album to its new folder when nothing else is left in the old one."""
    config, lib = setup()
    from beets import ui, util
    alb = lib.get_album(int(a.album_id))
    if alb is None:
        fail("That album isn't in the beets library any more.")
    items = list(alb.items())
    if not items:
        fail("That album has no tracks in beets.")
    before = {"album": text(alb.album) or "", "albumdisambig": text(alb.albumdisambig) or ""}
    want = dict(before)
    if a.album is not None:
        want["album"] = one_line(a.album)[:300]
        if not want["album"]:
            fail("The album needs a title.")
    if a.disambig is not None:
        want["albumdisambig"] = one_line(a.disambig)[:300]
    old_dirs = sorted({os.path.dirname(text(i.path)) for i in items})
    if want == before:
        done({"ok": True, "changed": False, "before": before, "after": want, "dirs": old_dirs})
    for k, v in want.items():
        if v != before[k]:
            alb[k] = v
    write, move = ui.should_write(), ui.should_move()
    with lib.transaction():
        alb.store(inherit=True)
    unwritten = []
    for i in alb.items():                      # Item.try_sync, but keeping count of files beets couldn't write
        if write and not i.try_write():
            unwritten.append(os.path.basename(text(i.path)))
        if move and lib.directory in util.ancestry(i.path):
            i.move(with_album=True)
        i.store()
    new_dirs = sorted({os.path.dirname(text(i.path)) for i in alb.items()})
    carried, left = [], []
    if len(old_dirs) == 1 and len(new_dirs) == 1 and old_dirs[0] != new_dirs[0] and os.path.isdir(old_dirs[0]):
        old, new = old_dirs[0], new_dirs[0]
        rest = [e for e in sorted(os.listdir(old)) if e not in CLUTTER]
        busy = any(os.path.isdir(os.path.join(old, e)) or os.path.splitext(e)[1].lower() in AUDIO_EXT for e in rest)
        for e in rest:
            src, dst = os.path.join(old, e), os.path.join(new, e)
            if busy or os.path.isdir(src) or os.path.exists(dst):
                left.append(e)
                continue
            move_any(src, dst)
            carried.append(e)
        if not left:
            util.prune_dirs(os.fsencode(old), lib.directory, clutter=CLUTTER)
    done({"ok": True, "changed": True, "before": before, "after": want, "dirs": new_dirs, "from": old_dirs,
          "moved": new_dirs != old_dirs, "wrote": write, "unwritten": unwritten, "carried": carried, "left": left})


def engtitles_mod(config):
    """plugins/engtitles.py as a module: the one beets loaded when the plugin is switched on, else loaded from beets'
    pluginpath. None when the plugin file isn't there."""
    mod = sys.modules.get("beetsplug.engtitles") or sys.modules.get("atlas_engtitles")
    if mod is not None:
        return mod
    import importlib.util
    dirs = config["pluginpath"].as_str_seq() if config["pluginpath"].exists() else []
    for d in dirs + [os.path.join(os.environ.get("BEETSDIR", "/config/beets"), "plugins")]:
        path = os.path.join(os.path.expanduser(d), "engtitles.py")
        if os.path.isfile(path):
            spec = importlib.util.spec_from_file_location("atlas_engtitles", path)
            mod = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(mod)
            sys.modules["atlas_engtitles"] = mod
            return mod
    return None


def english_fields(config):
    """Teach beets the English-name tags (plugins/engtitles.py's register_fields), loaded from beets' pluginpath when
    the plugin isn't switched on in the config. False when the plugin file isn't there."""
    from beets.library import Item
    if "albumversion" in Item._media_fields:
        return True
    mod = engtitles_mod(config)
    if mod is None:
        return False
    mod.register_fields()
    return "albumversion" in Item._media_fields


def cmd_english(a):
    """English names for an album and its songs: albumversion on the album (and so on its tracks), subtitle on each
    song, written into the files' tags. Nothing moves: neither is in the path format."""
    config, lib = setup()
    from beets import ui
    if not english_fields(config):
        fail("beets can't write English names yet: plugins/engtitles.py isn't installed.")
    alb = lib.get_album(int(a.album_id))
    if alb is None:
        fail("That album isn't in the beets library any more.")
    items = {i.id: i for i in alb.items()}
    if not items:
        fail("That album has no tracks in beets.")
    before = {"english": text(alb.get("albumversion")) or "",
              "tracks": {str(k): text(i.get("subtitle")) or "" for k, i in items.items()}}
    new_album, new_tracks = None, {}
    if a.english is not None:
        v = one_line(a.english)[:300]
        if v != before["english"]:
            new_album = v
    for spec in a.track or []:
        iid, sep, v = spec.partition("=")
        if not sep or not iid.strip().isdigit():
            fail("Couldn't read the song name %r." % spec[:60])
        if int(iid) not in items:
            fail("Song %s isn't on this album." % iid)
        v = one_line(v)[:300]
        if v != before["tracks"][iid.strip()]:
            new_tracks[int(iid)] = v
    after = {"english": before["english"] if new_album is None else new_album,
             "tracks": dict(before["tracks"], **{str(k): v for k, v in new_tracks.items()})}
    if new_album is None and not new_tracks:
        done({"ok": True, "changed": False, "before": before, "after": after})
    touched = set(new_tracks)
    with lib.transaction():
        if new_album is not None:                    # on its tracks too (store inherits flexible fields)
            if new_album:
                alb["albumversion"] = new_album
            elif "albumversion" in alb:
                del alb["albumversion"]              # gone, not empty: later writes then leave the tag out
            alb.store(inherit=True)
            touched |= set(items)
        for iid, v in new_tracks.items():
            it = lib.get_item(iid)
            it.subtitle = v
            it.store()
    unwritten = []
    if ui.should_write():
        for iid in sorted(touched):
            it = lib.get_item(iid)
            gone = {k: None for k in ("albumversion", "subtitle") if not (text(it.get(k)) or "")}
            if not it.try_write(tags=gone or None):   # None takes an emptied name out of the file
                unwritten.append(os.path.basename(text(it.path)))
            else:
                it.mtime = it.current_mtime()
                it.store()
    done({"ok": True, "changed": True, "before": before, "after": after, "wrote": ui.should_write(),
          "unwritten": unwritten})


def cmd_english_find(a):
    """English names to suggest (plugins/engtitles.py's suggest). With no album: which albums still lack one, for
    their own name or a song's, which asks nothing of the internet. With albums: what MusicBrainz, Apple's catalogue
    and a reading in Latin letters offer for each. Nothing is written either way."""
    config, lib = setup()
    mod = engtitles_mod(config)
    if mod is None or not hasattr(mod, "suggest"):
        fail("beets can't look for English names yet: plugins/engtitles.py is missing or older than this helper.")
    if not a.album_id:
        songs = {}
        for i in lib.items():
            if i.album_id and mod.foreign(text(i.title)) and not (text(i.get("subtitle")) or "").strip():
                songs.setdefault(i.album_id, []).append(i.id)
        need = {}
        for alb in lib.albums():
            own = mod.foreign(text(alb.album)) and not (text(alb.get("albumversion")) or "").strip()
            if own or alb.id in songs:
                need[str(alb.id)] = [own, sorted(songs.get(alb.id, []))]
        done({"ok": True, "need": need})
    found = {}
    for aid in a.album_id:
        alb = lib.get_album(int(aid)) if str(aid).isdigit() else None
        if alb is not None:
            found[str(aid)] = mod.suggest(alb, list(alb.items()))
    done({"ok": True, "found": found})


def cmd_artist(a):
    """An artist's English name: their sort name (artist_sort, artists_sort, albumartist_sort, albumartists_sort) on
    every album and song that credits them, written into the files. Navidrome searches it, so Narjo and Feishin find
    the artist by it. The name, the folders and the files' names stay as they are: no sort name is in the path
    format. With --mbid, credits that carry that MusicBrainz id count whatever spelling they use."""
    config, lib = setup()
    from collections import Counter
    from beets import ui
    mod = engtitles_mod(config)
    if mod is None or not hasattr(mod, "set_artist_sort"):
        fail("beets can't write artists' English names yet: plugins/engtitles.py is missing or out of date.")
    name = one_line(a.name)[:300]
    if not name:
        fail("Which artist?")
    mbid = (a.mbid or "").strip().lower()
    if mbid and not mod.UUID.match(mbid):
        fail("That isn't a MusicBrainz artist id.")
    english = one_line(a.english or "")[:300]

    def matched(obj, lvl):
        single, idx = mod.artist_matches(obj, name, mbid, lvl)
        return single or bool(idx)

    albums = [al for al in lib.albums() if matched(al, True)]
    items = [it for it in lib.items() if matched(it, False) or (not it.album_id and matched(it, True))]
    if not albums and not items:
        fail("No songs by that artist are in beets.")
    seen = Counter()
    for obj, lvl in [(al, True) for al in albums] + [(it, False) for it in items]:
        f_sort, f_sorts = mod.LEVELS[lvl][1], mod.LEVELS[lvl][4]
        single, idx = mod.artist_matches(obj, name, mbid, lvl)
        sorts = list(obj.get(f_sorts) or [])
        if single:
            seen[obj.get(f_sort) or ""] += 1
        for k in idx:
            seen[sorts[k] if k < len(sorts) else ""] += 1
    filled = [v for v, _ in seen.most_common() if v]
    before = filled[0] if filled else ""
    touched, n_albums = set(), 0
    with lib.transaction():
        for al in albums:
            if mod.set_artist_sort(al, name, english, mbid, album=True):
                al.store(inherit=True)                   # albumartist_sort is on the album's songs too
                touched |= {i.id for i in al.items()}
                n_albums += 1
        for it0 in items:
            it = lib.get_item(it0.id)                    # fresh: an album store above may have changed it
            ch = mod.set_artist_sort(it, name, english, mbid, album=False)
            if not it.album_id:
                ch = mod.set_artist_sort(it, name, english, mbid, album=True) or ch
            if ch:
                it.store()
                touched.add(it.id)
    if not touched:
        done({"ok": True, "changed": False, "before": before, "after": english, "albums": 0, "songs": 0})
    unwritten = []
    if ui.should_write():
        for iid in sorted(touched):
            it = lib.get_item(iid)
            if not it.try_write():
                unwritten.append(os.path.basename(text(it.path)))
            else:
                it.mtime = it.current_mtime()
                it.store()
    done({"ok": True, "changed": True, "before": before, "after": english, "albums": n_albums, "songs": len(touched),
          "wrote": ui.should_write(), "unwritten": unwritten[:20], "n_unwritten": len(unwritten)})


def main():
    p = argparse.ArgumentParser(prog="atlas_beets.py")
    sub = p.add_subparsers(dest="cmd", required=True)
    l = sub.add_parser("lookup")
    l.add_argument("dir")
    l.add_argument("--id")
    l.add_argument("--artist")
    l.add_argument("--album")
    l.add_argument("--limit", type=int, default=6)
    i = sub.add_parser("import")
    i.add_argument("dir")
    i.add_argument("--choice", action="append")
    i.add_argument("--dup", choices=sorted(DUP), default="skip")
    i.add_argument("--same-titles", action="store_true")
    i.add_argument("--same", action="append")
    i.add_argument("--set", action="append")
    u = sub.add_parser("unimport")
    u.add_argument("album_id")
    u.add_argument("dest")
    r = sub.add_parser("readd")
    r.add_argument("paths", nargs="+")
    n = sub.add_parser("rename")
    n.add_argument("album_id")
    n.add_argument("--album")
    n.add_argument("--disambig")
    e = sub.add_parser("english")
    e.add_argument("album_id")
    e.add_argument("--english")
    e.add_argument("--track", action="append")
    ef = sub.add_parser("english-find")
    ef.add_argument("album_id", nargs="*")
    r2 = sub.add_parser("artist")
    r2.add_argument("name")
    r2.add_argument("--mbid")
    r2.add_argument("--english", required=True)
    sub.add_parser("check")
    sub.add_parser("songkeys-on")
    sub.add_parser("songkeys-undo").add_argument("--dry", action="store_true")
    b = sub.add_parser("backfill")
    b.add_argument("--no-key", action="store_true")
    b.add_argument("--key-limit", type=int, default=0, help="a trial by hand: stop once this many songs got a key")
    b.add_argument("--no-bpm", action="store_true")
    b.add_argument("--no-lyrics", action="store_true")
    b.add_argument("--gap", type=float, default=3.0, help="seconds per track for lyrics (LRCLIB asks for about 45 requests a minute)")
    a = p.parse_args()
    try:
        {"lookup": cmd_lookup, "import": cmd_import, "unimport": cmd_unimport, "readd": cmd_readd, "check": cmd_check,
         "backfill": cmd_backfill, "songkeys-on": cmd_songkeys_on, "songkeys-undo": cmd_songkeys_undo, "rename": cmd_rename, "english": cmd_english,
         "english-find": cmd_english_find, "artist": cmd_artist}[a.cmd](a)
    except SystemExit:
        raise
    except Exception as ex:
        fail(str(ex) or ex.__class__.__name__, trace=traceback.format_exc()[-2000:])


if __name__ == "__main__":
    main()

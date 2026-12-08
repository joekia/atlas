"""split1: ten songs on 告五人's 我肯定在幾百年前就說過愛你 carry their English name inside the title, the way MusicBrainz
lists that release: "爱人错过 Somewhere In Time". Players then show the English run on after the original instead of in
brackets. This takes the English out of the title and stores it as the song's English name (subtitle), which Navidrome
shows in brackets like every other English name: "爱人错过 (Somewhere In Time)". Joey asked for it on Dec 8, 2026.

Run inside Doctor's container, as Doctor's own user, fed from the repo on stdin (nothing is copied to the NAS):

  sudo docker exec -i -e BEETSDIR=/config/beets ix-navidrome-doctor-1 /venv/bin/python - < docs/examples/split1-titles.py
      preview: lists each song's new title, English name and file name, and anything in the way. Changes nothing.
  ... /venv/bin/python - --apply < docs/examples/split1-titles.py
      stops with nothing changed if any song isn't exactly as expected. Otherwise backs up beets' library
      (backups/split1-titles/library.db) and every song's title, English name, path and tags (before.json), then sets
      the two in beets, writes only those two tags into each file, renames the file in its folder the way beets
      names it, and reads everything back.
  ... /venv/bin/python - --rollback < docs/examples/split1-titles.py
      puts back every title, English name and file name from before.json, in beets and in the files.

Only the title and subtitle tags are written (as in genre1: a plain beets write would also copy every other beets field
into the file). The folder doesn't change, so the cover stays where it is. A MusicBrainz retag of this album would put
MusicBrainz's titles back.
"""
import json
import os
import sqlite3
import sys
import time

import mutagen
from beets import config, plugins, ui, util
from mediafile import MediaFile

ALBUM = "8a92f23c-27f7-4180-ba83-e04f3bff0065"        # the MusicBrainz release of 我肯定在幾百年前就說過愛你
# track, the title as it is now, the title it gets, its English name
PLAN = [
    (1, "爱人错过 Somewhere In Time", "爱人错过", "Somewhere In Time"),
    (2, "法兰西多士 Pain Toast", "法兰西多士", "Pain Toast"),
    (4, "红 Love", "红", "Love"),
    (5, "果然你还是 Fly To The Flame", "果然你还是", "Fly To The Flame"),
    (6, "夜里无星 Look For A Star", "夜里无星", "Look For A Star"),
    (7, "骄傲的鲸鱼 Pride And A Whale", "骄傲的鲸鱼", "Pride And A Whale"),
    (8, "从没去过巴塞隆纳 Let’s Go To Barcelona", "从没去过巴塞隆纳", "Let’s Go To Barcelona"),
    (9, "不具名的花 Anonymous Flower", "不具名的花", "Anonymous Flower"),
    (10, "简答题 The Answer", "简答题", "The Answer"),
    (11, "披星戴月的想你(Bonus track) Missing You Over Night And Night(Bonus track)", "披星戴月的想你(Bonus track)",
     "Missing You Over Night And Night"),
]
BACKUP = os.environ.get("SPLIT1_BACKUP") or "/config/beets/backups/split1-titles"
BEFORE = os.path.join(BACKUP, "before.json")
OURS = ("title", "subtitle")


def open_library():
    """beets as Doctor runs it (atlas_beets.py's setup): the plugins loaded, so the path format's own fields work."""
    config.resolve()
    plugins.load_plugins()
    lib = ui._open_library(config)
    plugins.send("library_opened", lib=lib)
    return lib


def text(v):
    return v.decode("utf-8", "replace") if isinstance(v, bytes) else ("" if v is None else str(v))


def tags_of(path):
    """Every text tag in the file, as mutagen reads it: {NAME: [values]}. Pictures aren't tags here."""
    f = mutagen.File(path)
    return {k.lower(): [text(x) for x in v] for k, v in sorted((f.tags or {}).items())}


def audio_md5(path):
    """FLAC's own checksum of the sound, from the file's header."""
    info = mutagen.File(path).info
    return "%032x" % getattr(info, "md5_signature", 0)


def plan(lib):
    """([{item, track, old, new, en, src, dst}], [what's in the way]). Nothing is changed or stored."""
    rows, wrong = [], []
    albums = [a for a in lib.albums() if text(a.mb_albumid).lower() == ALBUM]
    if len(albums) != 1:
        return rows, ["%d albums carry the MusicBrainz ID %s (expected one)" % (len(albums), ALBUM)]
    items = {}
    for i in albums[0].items():
        items.setdefault(i.track, []).append(i)
    for track, old, new, en in PLAN:
        got = items.get(track) or []
        if len(got) != 1:
            wrong.append("track %d: %d songs in beets (expected one)" % (track, len(got)))
            continue
        it = got[0]
        src = text(it.path)
        if it.title != old:
            wrong.append("track %d: the title is %r, not %r" % (track, it.title, old))
            continue
        if text(it.get("subtitle")).strip():
            wrong.append("track %d: already has an English name, %r" % (track, it.get("subtitle")))
            continue
        if text(it.format) != "FLAC" or not src.lower().endswith(".flac"):
            wrong.append("track %d: not a FLAC file (%s)" % (track, it.format))
            continue
        if not os.path.isfile(src):
            wrong.append("track %d: the file isn't there: %s" % (track, src))
            continue
        if util.bytestring_path(lib.directory) not in util.ancestry(it.path):
            wrong.append("track %d: the file isn't in the library folder: %s" % (track, src))
            continue
        on_disk = tags_of(src)
        if on_disk.get("title") != [old] or any(x.strip() for x in on_disk.get("subtitle", [])):
            wrong.append("track %d: the file's own tags differ: title %r, subtitle %r"
                         % (track, on_disk.get("title"), on_disk.get("subtitle")))
            continue
        name = os.path.basename(src)
        if not name.endswith(old + ".flac"):
            wrong.append("track %d: the file isn't named after its title: %s" % (track, name))
            continue
        want = os.path.join(os.path.dirname(src), name[:-len(old + ".flac")] + new + ".flac")
        it.title = new                                   # only to ask beets for the name; never stored
        dst = text(it.destination())
        it.title = old
        if dst != want:
            wrong.append("track %d: beets would name it %r, expected %r" % (track, dst, want))
            continue
        if os.path.lexists(dst):
            wrong.append("track %d: a file is already at %s" % (track, dst))
            continue
        rows.append({"item": it, "track": track, "old": old, "new": new, "en": en, "src": src, "dst": dst})
    return rows, wrong


def preview(lib):
    rows, wrong = plan(lib)
    for r in rows:
        print("%2d  %s  ->  %s  (%s)\n      file: %s  ->  %s" % (r["track"], r["old"], r["new"], r["en"],
                                                              os.path.basename(r["src"]), os.path.basename(r["dst"])))
    for w in wrong:
        print("IN THE WAY: " + w)
    print("%d song(s) would change, %d thing(s) in the way." % (len(rows), len(wrong)))
    return 1 if wrong else 0


def set_song(item, title, english, dst):
    """One song: the two tags in the file, the two fields in beets, the file's name. Returns an error or None."""
    try:
        f = MediaFile(item.path)
        f.update({"title": title, "subtitle": english or None})      # None takes the tag out of the file
        f.save()
        if text(item.path) != dst:
            util.move(item.path, util.bytestring_path(dst))            # refuses to replace a file
            item.path = util.bytestring_path(dst)
        item.title = title
        item.subtitle = english or ""
        item.mtime = item.current_mtime()
        item.store()
        return None
    except Exception as e:
        return "%s: %s: %s" % (text(item.path), type(e).__name__, e)


def apply(lib):
    if os.path.exists(BEFORE):
        sys.exit("STOP: %s already exists, so this has run before. Roll it back first, or move it aside." % BEFORE)
    rows, wrong = plan(lib)
    if wrong or len(rows) != len(PLAN):
        for w in wrong:
            print("IN THE WAY: " + w)
        sys.exit("STOP: nothing changed. %d of %d songs are as expected." % (len(rows), len(PLAN)))
    os.makedirs(BACKUP, exist_ok=True)
    src = sqlite3.connect(config["library"].as_filename())
    dst = sqlite3.connect(os.path.join(BACKUP, "library.db"))
    src.backup(dst)
    dst.close()
    src.close()
    folder = os.path.dirname(rows[0]["src"])
    record = {"when": int(time.time()), "album": ALBUM, "folder": folder, "listing": sorted(os.listdir(folder)),
              "songs": [{"id": r["item"].id, "track": r["track"], "title": r["old"], "subtitle": "", "path": r["src"],
                         "after": {"title": r["new"], "subtitle": r["en"], "path": r["dst"]},
                         "tags": tags_of(r["src"]), "audio": audio_md5(r["src"]), "size": os.path.getsize(r["src"])}
                        for r in rows]}
    with open(BEFORE + ".tmp", "w", encoding="utf-8") as fh:
        json.dump(record, fh, indent=1, ensure_ascii=False)
    os.replace(BEFORE + ".tmp", BEFORE)
    errors = [e for e in (set_song(r["item"], r["new"], r["en"], r["dst"]) for r in rows) if e]
    print("Split %d song(s). Backup: %s" % (len(rows) - len(errors), BACKUP))
    for e in errors:
        print("  couldn't change", e)
    bad = check(open_library(), record, after=True)
    return 1 if errors or bad else 0


def check(lib, record, after):
    """Read everything back: beets, the files' tags, the names in the folder, the sound. Returns how many are wrong."""
    bad = 0
    names = set(record["listing"])
    for s in record["songs"]:
        want = s["after"] if after else s
        other = s if after else s["after"]
        names.discard(os.path.basename(other["path"]))
        names.add(os.path.basename(want["path"]))
        it = lib.get_item(s["id"])
        problems = []
        if it is None:
            problems.append("not in beets")
        else:
            if it.title != want["title"] or text(it.get("subtitle")) != want["subtitle"]:
                problems.append("beets has %r / %r" % (it.title, it.get("subtitle")))
            if text(it.path) != want["path"]:
                problems.append("beets has the path %s" % text(it.path))
        if not os.path.isfile(want["path"]):
            problems.append("no file at %s" % want["path"])
        else:
            now = tags_of(want["path"])
            expect = dict(s["tags"])
            if after:
                expect["title"] = [want["title"]]
                expect["subtitle"] = [want["subtitle"]]
            if now != expect:
                diff = sorted(k for k in set(now) | set(expect) if now.get(k) != expect.get(k))
                problems.append("tags differ from what was meant: %s" % ", ".join(diff))
            if audio_md5(want["path"]) != s["audio"]:
                problems.append("the sound's checksum changed")
        if want["path"] != other["path"] and os.path.lexists(other["path"]):
            problems.append("a file is still at %s" % other["path"])
        if problems:
            bad += 1
            print("  WRONG track %d: %s" % (s["track"], "; ".join(problems)))
    listing = sorted(os.listdir(record["folder"]))
    if listing != sorted(names):
        bad += 1
        print("  WRONG the folder holds %r, expected %r" % (listing, sorted(names)))
    print("Read back %d song(s): %s." % (len(record["songs"]), "all as meant, every other tag and the sound untouched"
                                         if not bad else "%d wrong" % bad))
    return bad


def rollback(lib):
    if not os.path.exists(BEFORE):
        sys.exit("STOP: %s isn't there, so there's nothing to put back." % BEFORE)
    record = json.load(open(BEFORE, encoding="utf-8"))
    errors, n = [], 0
    for s in record["songs"]:
        it = lib.get_item(s["id"])
        if it is None:
            errors.append("track %d isn't in beets any more" % s["track"])
            continue
        if it.title == s["title"] and text(it.path) == s["path"] and not text(it.get("subtitle")):
            continue                                      # never changed (an apply that stopped half way)
        if text(it.path) != s["path"] and os.path.lexists(s["path"]):
            errors.append("track %d: a file is already at %s" % (s["track"], s["path"]))
            continue
        e = set_song(it, s["title"], s["subtitle"], s["path"])
        if e:
            errors.append(e)
        else:
            n += 1
    bad = check(open_library(), record, after=False)
    if not errors and not bad:
        os.replace(BEFORE, BEFORE + ".rolled-back-%d" % int(time.time()))
    print("Put back %d song(s)." % n)
    for e in errors:
        print("  ", e)
    return 1 if errors or bad else 0


if __name__ == "__main__":
    lib = open_library()
    if "--rollback" in sys.argv:
        sys.exit(rollback(lib))
    sys.exit(apply(lib) if "--apply" in sys.argv else preview(lib))

"""genre1: tidy the genres of albums already in the library, the way genrecap now does on every import (TODO #5).

Run inside Doctor's container, as Doctor's own user, fed from the repo on stdin (nothing is copied to the NAS):

  sudo docker exec -i -e BEETSDIR=/config/beets ix-navidrome-doctor-1 /venv/bin/python - < docs/examples/genre1-tidy.py
      preview: lists each album whose genres would change, changes nothing
  ... /venv/bin/python - --apply < docs/examples/genre1-tidy.py
      backs up beets' library (backups/genre1-library/library.db) and every album's and track's genres before
      (before.json), then sets the tidy genres in beets and writes only the genre tag into each file
  ... /venv/bin/python - --rollback < docs/examples/genre1-tidy.py
      puts back every genre from before.json, in beets and in the files

Only the genre tag is written. A plain beets write would also copy every other beets field into the files, and 11
tracks have a barcode in the file that beets doesn't have, which that would erase.
"""
import importlib.util
import json
import os
import sqlite3
import sys
import time

from beets import config, library
from mediafile import MediaFile

BACKUP = "/config/beets/backups/genre1-library"
BEFORE = os.path.join(BACKUP, "before.json")


def open_library():
    config.resolve()
    return library.Library(config["library"].as_filename(), config["directory"].as_filename())


def genrecap():
    spec = importlib.util.spec_from_file_location("genrecap", "/config/beets/plugins/genrecap.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod, mod.GenreCapPlugin()


def write_genres(item, genres):
    """Set one track's genres in beets and in its file's genre tag, nothing else. Returns an error or None."""
    item.genres = list(genres)
    try:
        f = MediaFile(item.path)
        f.genres = list(genres)
        f.save()
        item.mtime = item.current_mtime()
        err = None
    except Exception as e:
        err = "%s: %s" % (os.fsdecode(item.path), e)
    item.store()
    return err


def plan(lib, mod, cap):
    out = []
    for album in lib.albums():
        old = mod.as_list(album.get("genres"))
        new = cap.clean(old)
        if new != old:
            out.append((album, old, new))
    return out


def preview(lib, mod, cap):
    changes = plan(lib, mod, cap)
    for album, old, new in changes:
        print("%s - %s: %s  ->  %s" % (album.albumartist, album.album, "; ".join(old), "; ".join(new)))
    print("%d album(s) would change." % len(changes))


def apply(lib, mod, cap):
    if os.path.exists(BEFORE):
        sys.exit("STOP: %s already exists, so this has run before. Roll it back first, or move it aside." % BEFORE)
    changes = plan(lib, mod, cap)
    os.makedirs(BACKUP, exist_ok=True)
    src = sqlite3.connect(config["library"].as_filename())
    dst = sqlite3.connect(os.path.join(BACKUP, "library.db"))
    src.backup(dst)
    dst.close()
    src.close()
    record = [{"album": a.id, "name": "%s - %s" % (a.albumartist, a.album), "before": old, "after": new,
               "items": [{"id": i.id, "before": mod.as_list(i.get("genres"))} for i in a.items()]}
              for a, old, new in changes]
    with open(BEFORE + ".tmp", "w", encoding="utf-8") as fh:
        json.dump({"when": int(time.time()), "albums": record}, fh, indent=1, ensure_ascii=False)
    os.replace(BEFORE + ".tmp", BEFORE)
    errors, files = [], 0
    for album, old, new in changes:
        with lib.transaction():
            album.genres = new
            album.store(inherit=False)
        for item in album.items():
            errors += [e for e in [write_genres(item, new)] if e]
            files += 1
    print("Tidied %d album(s), %d file(s). Backup: %s" % (len(changes), files, BACKUP))
    for e in errors:
        print("  couldn't write", e)
    left = plan(lib, mod, cap)
    print("Albums still untidy: %d" % len(left))
    return 1 if errors or left else 0


def rollback(lib):
    if not os.path.exists(BEFORE):
        sys.exit("STOP: %s isn't there, so there's nothing to put back." % BEFORE)
    record = json.load(open(BEFORE, encoding="utf-8"))
    errors, n = [], 0
    for a in record["albums"]:
        album = lib.get_album(a["album"])
        if album is None:
            errors.append("album %s (%s) isn't in beets any more" % (a["album"], a["name"]))
            continue
        with lib.transaction():
            album.genres = a["before"]
            album.store(inherit=False)
        for x in a["items"]:
            item = lib.get_item(x["id"])
            if item is None:
                errors.append("track %s of %s isn't in beets any more" % (x["id"], a["name"]))
                continue
            errors += [e for e in [write_genres(item, x["before"])] if e]
        n += 1
    os.replace(BEFORE, BEFORE + ".rolled-back-%d" % int(time.time()))
    print("Put back the genres of %d album(s)." % n)
    for e in errors:
        print("  ", e)
    return 1 if errors else 0


if __name__ == "__main__":
    lib = open_library()
    if "--rollback" in sys.argv:
        sys.exit(rollback(lib))
    mod, cap = genrecap()
    sys.exit(apply(lib, mod, cap) if "--apply" in sys.argv else preview(lib, mod, cap))

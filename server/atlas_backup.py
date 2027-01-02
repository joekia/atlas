"""ATLAS Backup (backup1): what the desktop app copies to a folder on Joey's Mac, PC or a drive.

Joey, Dec 28, 2026: "Safety Copies first.", "Backup all" (the music too). The copying is the app's (engine/src/backup.rs in
atlas_desktop_client): Atlas only says what there is and hands it out. It writes nothing but a file of its own that is gone again.

GET api/backup: {"v": 1, "music": [[path, bytes, changed], ...], "videos": the same, "holds": {"playlists": how many, "loved": [songs,
  albums, artists], "plays": how many}, or null when Navidrome's database can't be read now}. The paths are inside the music library and
  the folder of music videos, with "/" between their parts. "changed" is in milliseconds. 503 with {"error"} when a folder can't
  be read or suddenly has nothing in it: an empty list must never look like an empty library.
GET api/backup/file?part=music&name=PATH: one of them, whole or a part of it (Range). Its ETag is "changed-bytes".
GET api/backup/data: everything that is not a file of music, in one zip that is made for this answer. README.txt in it says what
  is what: the playlists, hearts, ratings and plays out of Navidrome's database, beets' database, and what Atlas and Doctor keep.

What is hidden (a name that begins with a dot: Doctor's trash, the Mac's leftovers) and links are left out.

No secret ever goes in. So it is a list of what goes in, and nothing else does: not Navidrome's own database, which has the
sign-ins in it, and not beets' config. Like the rest of Atlas this has no sign-in; a page from elsewhere is refused.
"""
import json
import os
import re
import sqlite3
import tempfile
import threading
import time
import zipfile
from contextlib import closing

from atlas_memory import Unsure, navidrome, reading
from atlas_plays import opened, when

# Of Atlas's folder, of Doctor's and of Navidrome's: files, and folders with everything of these kinds in them. What can be worked out
# or fetched again stays out: covers, artists' looks, the moving covers, the Opus copies, the sound map's numbers, and the photos Navidrome fetches for
# itself (artwork/hashed, 3.7 GB of them on Dec 30, 2026: too much for a file that is made anew each month).
ATLAS = ("listens.json", "moments.json", "wants.json", "playlist-folders.json", "playlists-removed.json", "releases-ignored.json", "nd-playlists.json",
         "songkeys.json", "credits.json", "apple-credits.json", "videos-wrong.json", "videos-at.json", "lyric-sounds.json", "stories.json")
ATLAS_FOLDERS = {"playlists": (".json", ".jpg"), "stories": (".json",), "english/made": (".json",)}
ATLAS_BASES = ("playlist-memory.db",)
DOCTOR = ("backfill-keys.jsonl", "ignore.json", "english.json", "intake.json", "moodlists.json", "nd-playlists.json", "inbox/history.json", "inbox/bundles.json")
UPLOADS = ("playlist", "artist", "album", "radio")
PICTURES = (".jpg", ".jpeg", ".png", ".webp", ".gif")

README = """ATLAS Backup, %s

Beside this file's folder is Music: your library as it lies on the NAS.

navidrome/playlists/*.m3u8   each playlist, for any player. The songs' places are inside the folder Music.
navidrome/playlists.json     the same with everything Navidrome knows of them, the rules of smart playlists too
navidrome/marks.json         hearts, ratings and how often each song, album and artist was played
navidrome/plays.json         every play Navidrome has: when, and which song
navidrome/artwork/           the pictures you gave your playlists and artists
beets/library.db             beets' database of the library
atlas/                       your listens, wishlist, moments, playlist folders, earlier versions of playlists, and what
                             Atlas found out about your music
doctor/                      what Library Doctor remembers: what is fine, what came in, which keys it wrote

No password and no key to any service is in here.
"""


class Backup:
    def __init__(self, home, doctor, beets_db, nd_db, music, videos, log=lambda *a: None):
        self.home, self.doctor, self.beets_db, self.nd_db, self.log = home, doctor, beets_db, nd_db, log
        self.parts = {"music": music, "videos": videos}
        self.lock = threading.Lock()

    # ------------------------------------------------------------ the files

    def view(self):
        """(status, answer) for GET api/backup."""
        said = {"v": 1}
        for part, folder in self.parts.items():
            try:
                said[part] = listed(folder)
            except OSError:
                if part == "videos" and not os.path.isdir(folder):
                    said[part] = []         # no folder is no videos
                    continue
                return 503, {"error": "The %s can't be read right now." % ("music library" if part == "music" else "folder of music videos")}
        if not said["music"]:
            return 503, {"error": "The music library shows no files at all, so nothing is copied."}
        said["holds"] = holds(self.nd_db)
        return 200, said

    def file(self, part, name):
        """(path, when it was changed) of one of the files on the list, or None."""
        folder = self.parts.get(part)
        if not folder or not name or any(p in ("", "..") or p.startswith(".") for p in name.split("/")) or "\0" in name:
            return None
        path = os.path.join(folder, *name.split("/"))
        real = os.path.realpath(folder)
        if os.path.realpath(path) != os.path.join(real, *name.split("/")) or not os.path.isfile(path):
            return None
        return path, changed(os.stat(path))

    # ------------------------------------------------------------ everything else

    def data(self):
        """The path of a fresh zip. Whoever asked takes it away again. One at a time."""
        with self.lock:
            folder = os.path.join(self.home, "backup")
            os.makedirs(folder, exist_ok=True)
            for old in os.listdir(folder):  # one that was left when Atlas was stopped
                if old.endswith(".zip") and time.time() - os.path.getmtime(os.path.join(folder, old)) > 3600:
                    os.unlink(os.path.join(folder, old))
            handle, path = tempfile.mkstemp(suffix=".zip", dir=folder)
            os.close(handle)
            try:
                with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED, strict_timestamps=False) as box:
                    self.fill(box, folder)
            except BaseException:
                os.unlink(path)
                raise
            return path

    def fill(self, box, folder):
        box.writestr("README.txt", README % time.strftime("%B %-d, %Y"))
        for name, words in navidrome_told(self.nd_db):
            box.writestr("navidrome/" + name, words)
        for kind in UPLOADS:
            for path, name in within(os.path.join(os.path.dirname(self.nd_db), "artwork", kind), PICTURES):
                box.write(path, "navidrome/artwork/%s/%s" % (kind, name))
        base(box, self.beets_db, "beets/library.db", folder)
        for name in ATLAS_BASES:
            base(box, os.path.join(self.home, name), "atlas/" + name, folder)
        for top, names, to in ((self.home, ATLAS, "atlas/"), (self.doctor, DOCTOR, "doctor/")):
            for name in names:
                path = os.path.join(top, name)
                if os.path.isfile(path) and not os.path.islink(path):
                    box.write(path, to + name)
        for name, kinds in ATLAS_FOLDERS.items():
            for path, inside in within(os.path.join(self.home, name), kinds):
                box.write(path, "atlas/%s/%s" % (name, inside))


def changed(stat):
    return stat.st_mtime_ns // 1000000


def listed(folder):
    """[[path inside the folder, bytes, changed], ...] in order. An OSError when some of it can't be read: half a list would say
    that the rest is gone."""
    out, todo = [], [""]
    while todo:
        at = todo.pop()
        with os.scandir(os.path.join(folder, at)) as entries:
            for one in entries:
                if one.name.startswith("."):
                    continue
                name = at + one.name
                if one.is_dir(follow_symlinks=False):
                    todo.append(name + "/")
                elif one.is_file(follow_symlinks=False) and said(name):
                    stat = one.stat(follow_symlinks=False)
                    out.append([name, stat.st_size, changed(stat)])
    return sorted(out)


def said(name):
    """Whether a name can be told in JSON: one that isn't UTF-8 can't."""
    try:
        name.encode("utf-8")
    except UnicodeEncodeError:
        return False
    return True


def within(folder, kinds):
    """(path, name inside the folder) of every file of these kinds, or none when there is no such folder."""
    try:
        return [(os.path.join(folder, *name.split("/")), name) for name, _, _ in listed(folder) if name.lower().endswith(kinds)]
    except FileNotFoundError:
        return []


def base(box, db, name, folder):
    """An SQLite file as it is at one moment, also while somebody writes in it."""
    if not os.path.isfile(db):
        return
    copy = os.path.join(folder, "copy-%d.db" % threading.get_ident())
    try:
        with closing(opened(db)) as con, closing(sqlite3.connect(copy)) as to:
            con.backup(to)
        box.write(copy, name)
    finally:
        for end in ("", "-wal", "-shm", "-journal"):
            if os.path.exists(copy + end):
                os.unlink(copy + end)


# ---------------------------------------------------------------- what is only in Navidrome's database

def navidrome_told(db):
    """(name, words) of each file. By names of tables and columns: the sign-ins are in the same database. Raises Unsure when it
    can't be read or can't be right."""
    lists, media = navidrome(db)
    inside = lambda path: path[len("library/"):] if path.startswith("library/") else path
    of = lambda i: {"id": i, "path": inside(media[i][0]), "title": media[i][1], "artist": media[i][2], "album": media[i][3], "recording": media[i][4]} if i in media else {"id": i}
    with reading(db) as con:
        users = dict(con.execute("select id, user_name from user"))
        rules = {r[0]: r[1:] for r in con.execute("select id, rules, created_at, updated_at from playlist")}
        names = {"album": {r[0]: {"id": r[0], "album": r[1], "artist": r[2], "release": r[3]} for r in con.execute("select id, name, album_artist, mbz_album_id from album")},
                 "artist": {r[0]: {"id": r[0], "artist": r[1], "mbid": r[2]} for r in con.execute("select id, name, mbz_artist_id from artist")}}
        marks = con.execute("select user_id, item_type, item_id, play_count, play_date, rating, starred, starred_at from annotation "
                            "where play_count > 0 or rating > 0 or starred order by item_type, item_id").fetchall()
        plays = con.execute("select user_id, media_file_id, submission_time from scrobbles order by submission_time, id").fetchall()

    told, taken = [], set()
    for i, one in sorted(lists.items(), key=lambda x: (x[1]["name"], x[0])):
        rule, made, last = rules.get(i, (None, None, None))
        told.append({"id": i, "name": one["name"], "comment": one["comment"], "owner": one["owner"], "public": bool(one["public"]), "rules": parsed(rule),
                     "made": when(made), "changed": when(last), "songs": [of(s) for s in one["songs"]]})
        words = ["#EXTM3U", "#PLAYLIST:" + line(one["name"])]
        for s in one["songs"]:
            if s in media:
                words += ["#EXTINF:-1,%s - %s" % (line(media[s][2]), line(media[s][1])), line(inside(media[s][0]))]
        yield "playlists/%s.m3u8" % free(one["name"], taken), "\n".join(words) + "\n"
    yield "playlists.json", packed(told)
    yield "marks.json", packed([{"user": users.get(u, ""), "kind": {"media_file": "song"}.get(k, k), "plays": n or 0, "last": when(last), "rating": stars or 0,
                                 "loved": bool(love), "loved_at": when(at), **(of(i) if k == "media_file" else names.get(k, {}).get(i, {"id": i}))}
                                for u, k, i, n, last, stars, love, at in marks])
    # The songs once, and each play as [when, number of the song, user].
    number = {i: n for n, i in enumerate(sorted({p[1] for p in plays}))}
    yield "plays.json", packed({"songs": [of(i) for i in number], "plays": [[t, number[i], users.get(u, "")] for u, i, t in plays]})


def holds(db):
    """How much of it there is, for a page to show."""
    try:
        with reading(db) as con:
            loved = dict(con.execute("select item_type, count(*) from annotation where starred group by item_type"))
            return {"playlists": con.execute("select count(*) from playlist").fetchone()[0], "loved": [loved.get(k, 0) for k in ("media_file", "album", "artist")],
                    "plays": con.execute("select count(*) from scrobbles").fetchone()[0]}
    except (Unsure, sqlite3.Error):
        return None


def parsed(rule):
    try:
        return json.loads(rule) if rule else None
    except ValueError:
        return None


def packed(what):
    return json.dumps(what, ensure_ascii=False, separators=(",", ":"))


def line(words):
    return " ".join((words or "").split())


def free(name, taken):
    """A name for a file that every system takes, and that none has yet."""
    plain = re.sub(r'[<>:"/\\|?*\x00-\x1f]', "_", line(name)).strip(". ")[:120] or "Playlist"
    out, n = plain, 1
    while out.casefold() in taken:
        n += 1
        out = "%s (%d)" % (plain, n)
    taken.add(out.casefold())
    return out


__all__ = ["Backup", "Unsure"]

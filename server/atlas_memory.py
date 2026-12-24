"""Playlists with a memory (plmemory1): the earlier versions of every playlist in Navidrome.

When a playlist is changed or deleted by mistake, in ATLAS or in Narjo, the desktop app can bring back how it was. For
that Atlas looks at the playlists every hour and keeps the ones that changed. It only reads Navidrome's database: it
writes nothing there and changes no playlist.

GET api/playlist-memory: the playlists that have changed or were deleted, newest first.
  {"looked": when, "error": "", "none": "", "playlists": [{"id", "name", "owner", "songs", "versions": how many are kept,
   "changed": when, "seen": when last seen, "gone": when it was found deleted, or 0}]}
GET api/playlist-memory?id=ID: its versions, newest first.
  {"looked", "error", "none", "id", "name", "owner", "seen", "gone", "folder": the app's folder it is or was in, or "",
   "cover": whether it has or had a picture of its own, "versions": [{"at": the version's number, "from",
   "until": when it was seen to be different, or 0 for how it is now, "name", "comment", "songs": how many,
   "next": what the next newer one in this list did to it: {"added", "removed", "moved", "renamed", "comment"},
   or null for the newest}]}
GET api/playlist-memory?id=ID&at=VERSION: its songs in order.
  {"id", "at", "from", "until", "name", "comment", "public", "owner", "lost": how many aren't in the library any more,
   "songs": [{"id": Navidrome's id for it now, or null, "missing": its file is away for now, "title", "artist", "album"}]}
POST api/playlist-memory {"action": "look"}: look now, and answer {"ok": true, "looked": when} once what there is now
  is kept.
POST api/playlist-memory {"action": "back", "id": OLD, "as": NEW}: the app has made the deleted playlist OLD again, and
  it is called NEW now. Its versions go on under that id, and it is no longer among the deleted ones: {"ok": true,
  "looked"}. Asked again, the same answer. 409 with {"error"} when the two can't be one playlist.
Times are in seconds. "none" says in words that nothing is kept yet, "error" why the last look failed. An answer that
can't be given is {"error": words} with 404 (no such version) or 503 (a file can't be read).

What is kept: name, comment, public or not, owner and the songs in order, when the name, the comment or the songs changed.
A song is kept once, with Navidrome's id and what finds it again without that id. Not kept: smart playlists (their songs
change by themselves) and AudioMuse's mixes (by_audiomuse).

When Navidrome's database is missing, locked, damaged, or suddenly shows no songs, only empty playlists or, where there
were several, none at all,
that look counts for nothing: nothing is added, and nothing is taken for deleted. "error" says so until a look goes well.

All of it is in one SQLite file, atlas/playlist-memory.db. A look is one transaction, so it is there whole or not at all.
When that file can't be read Atlas says so and leaves it as it is.
"""
import bisect
import hashlib
import json
import os
import sqlite3
import threading
import time
import unicodedata
import urllib.parse
import zlib
from collections import Counter, defaultdict
from contextlib import closing, contextmanager

from atlas_plays import load, opened

HOUR, DAY = 3600, 86400
EVERY = 3               # seconds between two looks, however often one is asked for

# Which versions stay. A look an hour can make 24 a day, so once a day they are thinned by their age (thin):
#   younger than 14 days     every one
#   younger than 90 days     the last one of each day, and every one that stood for a night or longer (NIGHT)
#   younger than a year      the last one of each week
#   older                    the last one of each 30 days
# So the state before a day's changes stays, and the one after them too. The days are UTC's, because Atlas's container
# knows no other: one ends in the evening in New York, and what was finished after that and spoiled the next morning are
# two versions of one day. It stood for a night, so it stays. The newest version of a playlist always stays, a deleted
# one's as well. Measured: 300 playlists, 30 of them of 5,000 songs and the rest of 200, all changed twice a day, weigh
# 178 MB after five years, 269 versions of each.
NIGHT = 6 * HOUR
KEEP = ((14 * DAY, 0), (90 * DAY, DAY), (365 * DAY, 7 * DAY), (float("inf"), 30 * DAY))
# The most the file may weigh. Above it (shrink), down to nine tenths of it: first the earlier versions, the ones
# replaced longest ago before the others, whichever playlist they are of. Then what is left of the deleted playlists,
# the ones deleted longest ago first. How the playlists are now is never dropped.
MOST = 200 * 1024 * 1024

TABLES = """
begin immediate;
create table if not exists song (no integer primary key autoincrement, nd text not null unique, path text, title text, artist text,
  album text, mbid text);
create table if not exists playlist (id text primary key, owner text, seen integer, gone integer, folder text default '', cover integer default 0);
create table if not exists version (no integer primary key autoincrement, playlist text not null, first integer, until integer,
  name text, comment text, public integer, count integer, mark text, songs blob);
create index if not exists version_playlist on version (playlist, no);
create table if not exists fact (name text primary key, value integer);
pragma user_version = 1;
commit;
"""

# What Doctor writes with an AudioMuse mix when it gives it a readable name, and the words such a name begins with
# (MOOD_NOTE, MOOD_TEMPO and MOOD_FEEL in doctor/library_doctor.py).
MIX_NOTE = "AudioMuse mood mix"
MIX_WORDS = {"Slow", "Fast", "Danceable", "Aggressive", "Happy", "Party", "Relaxed", "Sad"}


class Unsure(Exception):
    """This look counts for nothing. Says why, for people."""


# ---------------------------------------------------------------- what Navidrome has

def by_audiomuse(pid, name, comment, mixes):
    """Whether AudioMuse made this playlist: by the name it gives, or by the one Doctor gave it since (mixes is
    "managed" in Doctor's moodlists.json). One that was given another name by hand is somebody's own, whatever its
    comment still says. The desktop app tells them apart the same way (by_audiomuse in its engine/src/playlists.rs)."""
    head, _, end = name.rpartition(" (")
    if (head if end[:-1].isdigit() and end.endswith(")") else name).endswith("_automatic"):
        return True
    if not comment.startswith(MIX_NOTE):
        return False
    mix = mixes.get(pid)
    if isinstance(mix, dict) and name in (mix.get("named"), mix.get("friendly")):
        return True
    feel, dot, _ = name.partition(" · ")
    words = feel.replace(",", " ").replace("&", " ").split()
    return bool(dot and words) and MIX_WORDS.issuperset(words)


@contextmanager
def reading(db):
    """Navidrome's database, open for reading, all from one moment. Raises Unsure when it can't be read.

    Read where it is, on a connection that can't write. Navidrome keeps its database in WAL mode, in which a reader
    holds up nobody and sees one moment, so this is safer than a copy, which can catch the file between two writes. In
    any other mode a reader would lock Navidrome out, so then nothing is read. tests/navidrome/memory.sh shows both."""
    try:
        with closing(opened(db)) as con:
            if con.execute("pragma journal_mode").fetchone()[0] != "wal":
                raise Unsure("Navidrome's database isn't as Atlas knows it, so Atlas left it alone.")
            con.execute("begin")
            yield con
    except (sqlite3.Error, OSError) as e:
        raise Unsure("Atlas can't read Navidrome's database right now.") from e


def songs_in(con):
    """{song id: (path, title, artist, album, recording id, missing)}. Raises Unsure when there are none: that can't be
    right."""
    media = {r[0]: tuple(x or "" for x in r[1:6]) + (bool(r[6]),) for r in con.execute(
        "select id, path, title, artist, album, lower(mbz_recording_id), missing from media_file")}
    if not media:
        raise Unsure("Navidrome shows no songs at all, so Atlas left everything as it was.")
    return media


def navidrome(db):
    """({playlist id: {"name", "comment", "public", "owner", "smart", "cover", "songs": [ids in order]}}, songs_in), all
    from one moment. Raises Unsure when it can't be read or can't be right."""
    with reading(db) as con:
        picture = "p.uploaded_image" if any(r[1] == "uploaded_image" for r in con.execute("pragma table_info(playlist)")) else "''"
        lists = {r[0]: {"name": r[1] or "", "comment": r[2] or "", "public": int(bool(r[3])), "owner": r[4] or "",
                        "smart": bool(r[5]) and r[5] not in ("null", b"null"), "count": r[6] or 0, "cover": int(bool(r[7])), "songs": []}
                 for r in con.execute("select p.id, p.name, p.comment, p.public, u.user_name, p.rules, p.song_count, " + picture +
                                      " from playlist p left join user u on u.id = p.owner_id")}
        rows = con.execute("select playlist_id, media_file_id from playlist_tracks order by playlist_id, id").fetchall()
        media = songs_in(con)
    if not rows and any(p["count"] for p in lists.values()):
        raise Unsure("Navidrome shows every playlist empty, so Atlas left everything as it was.")
    for pid, song in rows:
        if pid in lists:
            lists[pid]["songs"].append(song)
    return lists, media


# ---------------------------------------------------------------- one version

def pack(numbers):
    """The songs' numbers as few bytes: each as the step from the one before. Songs that came in one after the other
    have numbers in a row, so an album is a row of ones."""
    return zlib.compress(json.dumps([b - a for a, b in zip([0] + numbers, numbers)], separators=(",", ":")).encode(), 9)


def unpack(blob):
    out, at = [], 0
    for step in json.loads(zlib.decompress(blob)):
        at += step
        out.append(at)
    return out


def mark(p):
    """Two versions with the same mark are the same."""
    return hashlib.sha256(json.dumps([p["name"], p["comment"], p["songs"]]).encode()).hexdigest()[:32]


def changes(old, new):
    """(added, removed, moved) from one list of songs to another. A song that is in it twice is two songs. Moved is the
    fewest songs one has to pick up to get from the one order to the other."""
    a, b = 0, 0             # what is the same at both ends needs no counting
    while a < min(len(old), len(new)) and old[a] == new[a]:
        a += 1
    while b < min(len(old), len(new)) - a and old[-1 - b] == new[-1 - b]:
        b += 1

    def named(songs):
        nth = Counter()
        for s in songs:
            nth[s] += 1
            yield s, nth[s]
    old, place = list(named(old[a:len(old) - b])), {}
    for at, s in enumerate(named(new[a:len(new) - b])):
        place[s] = at
    both = [place[s] for s in old if s in place]
    row = []                # the longest run of songs that are still in the same order
    for at in both:
        i = bisect.bisect_left(row, at)
        row[i:i + 1] = [at]
    return len(place) - len(both), len(old) - len(both), len(both) - len(row)


# ---------------------------------------------------------------- finding a song again

def fold(s):
    return " ".join(unicodedata.normalize("NFKC", s).casefold().split())


class Finder:
    """What a kept song is in Navidrome now."""

    def __init__(self, media):
        self.media, self.by = media, None

    def only(self, *key):
        ids = self.by.get(key, ())
        return ids[0] if len(ids) == 1 else None

    def find(self, nd, path, title, artist, album, mbid):
        """(id or None, whether its file is away for now). The kept id, else by path, recording id, and artist, title
        and album, each only when a single song fits. A song whose file is away keeps its id: Navidrome takes it in a
        playlist and shows it again once the file is back. Another copy of it is another song, which may be in the same
        playlist. Only one at the very same path is it: that file is there, and Navidrome calls it something else now."""
        row = self.media.get(nd)
        if row and not row[5]:
            return nd, False
        if self.by is None:
            self.by = defaultdict(list)
            for i, (p, t, a, al, rec, away) in self.media.items():
                if away:
                    continue
                self.by["path", p].append(i)
                self.by["name", fold(a), fold(t), fold(al)].append(i)
                if rec:
                    self.by["rec", rec].append(i)
                    self.by["rec", rec, fold(al)].append(i)
        got = path and self.only("path", path)
        if row:
            return got or nd, not got
        got = (got or mbid and (self.only("rec", mbid) or self.only("rec", mbid, fold(album)))
               or title and self.only("name", fold(artist), fold(title), fold(album)))
        return got or None, False


# ---------------------------------------------------------------- what is kept

class Memory:
    def __init__(self, file, nd_db, mixes, log, clock=time.time, folders=dict):
        """`folders` gives {playlist id: folder id}, or raises ValueError when that can't be read."""
        self.file, self.nd_db, self.mixes, self.log, self.clock, self.folders = file, nd_db, mixes, log, clock, folders
        self.lock, self.began, self.looked, self.error, self.checked = threading.Lock(), -EVERY, 0, "", False

    def kept(self, make=False):
        """The kept file, open, or None when there is none yet. Raises Unsure when it is there and can't be read: it is
        never made anew over an old one."""
        if not os.path.exists(self.file) or not os.path.getsize(self.file):
            if not make:
                return None
            self.make()
        try:
            con = sqlite3.connect("file:%s?mode=rw" % urllib.parse.quote(self.file), uri=True, timeout=30, isolation_level=None)
            try:
                if con.execute("pragma user_version").fetchone()[0] != 1:
                    raise sqlite3.DatabaseError("not a memory this Atlas knows")
                if not self.checked and con.execute("pragma quick_check(1)").fetchone()[0] != "ok":
                    raise sqlite3.DatabaseError("damaged")
                self.checked = True
                return con
            except BaseException:
                con.close()
                raise
        except (sqlite3.Error, OSError) as e:
            raise Unsure("Atlas can't read the playlists it keeps. It left the file as it is.") from e

    def make(self):
        """The kept file, with nothing in it yet. It is made beside its place and gets its name when it is whole. Half a
        file, after a full disk or a stop in the middle, would be one Atlas can't read, for good."""
        half = "%s.%d.new" % (self.file, os.getpid())
        try:
            if os.path.exists(half):
                os.remove(half)
            with closing(sqlite3.connect(half, isolation_level=None)) as con:
                con.execute("pragma auto_vacuum = full")       # so that the file gets smaller when versions go
                con.executescript(TABLES)
            os.replace(half, self.file)
        except (sqlite3.Error, OSError) as e:
            for x in (half, half + "-journal"):
                if os.path.exists(x):
                    os.remove(x)
            raise Unsure("Atlas couldn't keep the playlists.") from e

    # ---- looking

    def look(self):
        """Look now, and return why it failed, or "". Two never run at once. One asked for within EVERY seconds of the
        last waits instead of being left out, so what was there when it was asked for is always kept; many asked for
        at once are answered by one."""
        asked = time.monotonic()
        with self.lock:
            if self.began <= asked:
                time.sleep(max(0, self.began + EVERY - time.monotonic()))
                self.began = time.monotonic()
                was, self.error = self.error, self.look_once()
                if was and not self.error:
                    self.log("playlist memory: fine again")
            return self.error

    def look_once(self):
        try:
            with closing(self.kept(make=True)) as con:
                con.execute("begin immediate")      # before Navidrome is read, so that an older look can't be kept after a newer one
                now = int(self.clock())
                kept = self.take(con, now, *navidrome(self.nd_db))
                con.execute("commit")
            self.looked = now
            if kept:
                self.log("playlist memory: %s" % kept)
            return ""
        except Unsure as e:
            why, detail = str(e), e.__cause__
        except (sqlite3.Error, OSError) as e:
            self.checked = False
            why, detail = "Atlas couldn't keep the playlists.", e
        if why != self.error:
            self.log("playlist memory: %s%s" % (why, " (%s)" % detail if detail else ""))
        return why

    def take(self, con, now, lists, media):
        """Keep what is new in this look. Returns what for the log, or ""."""
        facts = dict(con.execute("select name, value from fact"))
        before = dict(con.execute("select id, gone from playlist"))
        if not lists and sum(not gone for gone in before.values()) > 1:     # a single one may well have been deleted
            raise Unsure("Navidrome shows no playlists at all, so Atlas left everything as it was.")
        mixes = load(self.mixes).get("managed")
        mixes = mixes if isinstance(mixes, dict) else {}
        own = {pid: p for pid, p in lists.items() if not p["smart"] and not by_audiomuse(pid, p["name"], p["comment"], mixes)}
        number = self.take_songs(con, own, media)
        try:
            folders = self.folders()
        except ValueError:
            folders = None                          # then what is kept of them stays as it is
        last = {r[0]: r[1:] for r in con.execute("select playlist, max(no), mark, public from version group by playlist")}
        new = 0
        for pid, p in own.items():
            no, was, public = last.get(pid, (0, "", 0))
            con.execute("insert into playlist (id, owner, seen, gone, cover) values (?, ?, ?, 0, ?) on conflict (id) do update set owner = excluded.owner, "
                        "cover = excluded.cover", (pid, p["owner"], now, p["cover"]))
            if folders is not None:
                con.execute("update playlist set folder = ? where id = ?", (str(folders.get(pid) or ""), pid))
            if mark(p) == was:
                if public != p["public"]:
                    con.execute("update version set public = ? where no = ?", (p["public"], no))
                continue
            con.execute("update version set until = max(first, ?) where no = ? and until = 0", (now, no))
            con.execute("insert into version (playlist, first, until, name, comment, public, count, mark, songs) values (?, ?, 0, ?, ?, ?, ?, ?, ?)",
                        (pid, now, p["name"], p["comment"], p["public"], len(p["songs"]), mark(p), pack([number[s] for s in p["songs"]])))
            new += 1
        gone = [pid for pid, when in before.items() if not when and pid not in lists]
        back = [pid for pid, when in before.items() if when and pid in lists]
        for pid in gone:
            con.execute("update playlist set gone = ?, seen = ? where id = ?", (now, facts.get("looked") or now, pid))
            con.execute("update version set until = max(first, ?) where playlist = ? and until = 0", (now, pid))
        for pid in back:        # Navidrome's database was put back from a backup
            con.execute("update playlist set gone = 0 where id = ?", (pid,))
            con.execute("update version set until = 0 where no = (select max(no) from version where playlist = ?)", (pid,))
        con.execute("insert or replace into fact values ('looked', ?)", (now,))
        thinned = self.thin(con, now, facts.get("thinned"))
        dropped = self.shrink(con)
        return ", ".join("%d %s" % (n, what) for n, what in ((new, "new or changed"), (len(gone), "deleted"), (len(back), "back again"),
                                                              (thinned, "versions thinned out"), (dropped, "dropped to save room")) if n)

    def take_songs(self, con, own, media):
        """{song id: its number here}. A song's path and names are the last ones Navidrome gave it: they are what finds
        it again. What isn't in Navidrome any more stays as it was."""
        kept = {r[0]: r[1:] for r in con.execute("select nd, path, title, artist, album, mbid from song")}
        now = {nd: media[nd][:5] for nd in kept if nd in media}
        for p in own.values():
            for nd in p["songs"]:
                if nd not in kept:
                    now[nd] = media.get(nd, ("",) * 6)[:5]
        con.executemany("insert into song (nd, path, title, artist, album, mbid) values (?, ?, ?, ?, ?, ?) on conflict (nd) do update "
                        "set path = excluded.path, title = excluded.title, artist = excluded.artist, album = excluded.album, mbid = excluded.mbid",
                        [(nd,) + row for nd, row in now.items() if kept.get(nd) != row])
        return dict(con.execute("select nd, no from song"))

    # ---- not keeping too much

    def thin(self, con, now, last):
        """Once a day, drop the versions KEEP has no place for. Not when the clock has jumped, back or by days ahead: a
        wrong clock would make everything look old. Then a day has to go by first."""
        if last is not None and 0 <= now - last < DAY:
            return 0
        con.execute("insert or replace into fact values ('thinned', ?)", (now,))
        if last is None or not 0 <= now - last < 3 * DAY:
            return 0
        stay, every = {}, []
        for no, pid, first, until in con.execute("select no, playlist, first, until from version order by no"):
            step = next(step for age, step in KEEP if now - first < age)
            stay[pid, step, first // step if step else no] = no
            if step == DAY and until - first >= NIGHT:
                stay[no] = no
            stay[pid] = no                          # the newest
            every.append(no)
        out = [(no,) for no in set(every).difference(stay.values())]
        con.executemany("delete from version where no = ?", out)
        return len(out)

    def shrink(self, con):
        """Drop what goes first until the file is small enough (MOST)."""
        def size():
            pages, free, page = (con.execute("pragma " + x).fetchone()[0] for x in ("page_count", "freelist_count", "page_size"))
            return (pages - free) * page
        if size() <= MOST:
            return 0
        newest = "(select max(no) from version group by playlist)"
        rows = con.execute("select no, length(songs) + 200 from version where no not in %s order by until, no" % newest).fetchall()
        rows += con.execute("select v.no, length(v.songs) + 200 from version v join playlist p on p.id = v.playlist "
                            "where p.gone > 0 and v.no in %s order by p.gone, v.no" % newest).fetchall()
        at = 0
        while True:
            used = set()
            for (blob,) in con.execute("select songs from version"):
                used.update(unpack(blob))
            con.executemany("delete from song where no = ?", [(no,) for (no,) in con.execute("select no from song").fetchall() if no not in used])
            over = size() - MOST * 0.9
            if over <= 0 or at == len(rows):
                return at
            while at < len(rows) and over > 0:
                con.execute("delete from version where no = ?", (rows[at][0],))
                over -= rows[at][1]
                at += 1
            con.execute("delete from playlist where gone > 0 and id not in (select playlist from version)")

    # ---- answering

    def get(self, q):
        """GET api/playlist-memory. (status, answer)."""
        pid, at = ((q.get(k) or [""])[0] for k in ("id", "at"))
        try:
            con = self.kept()
            if not con:
                none = "Nothing is kept yet. Atlas looks at the playlists every hour."
                rest = {"id": pid, "versions": []} if pid else {"playlists": []}
                return (404, {"error": none}) if at else (200, dict({"looked": 0, "error": self.error, "none": none}, **rest))
            with closing(con):
                con.execute("begin")
                if at:
                    return self.one(con, pid, at)
                looked = (con.execute("select value from fact where name = 'looked'").fetchone() or [0])[0]
                more = self.versions(con, pid, looked) if pid else self.lists(con, looked)
                return 200, dict({"looked": looked, "error": self.error}, **more)
        except Unsure as e:
            return 503, {"error": str(e)}
        except (sqlite3.Error, OSError, ValueError, zlib.error) as e:
            self.log("playlist memory: couldn't be read (%s)" % e)
            self.checked = False
            return 503, {"error": "Atlas can't read the playlists it keeps."}

    def lists(self, con, looked):
        out = [{"id": pid, "name": name, "owner": owner, "songs": count, "versions": n, "changed": first,
                "seen": seen if gone else looked, "gone": gone}
               for pid, owner, seen, gone, n, _no, name, count, first in con.execute(
                   "select p.id, p.owner, p.seen, p.gone, count(*), max(v.no), v.name, v.count, v.first from playlist p "
                   "join version v on v.playlist = p.id group by p.id having count(*) > 1 or p.gone > 0")]
        out.sort(key=lambda p: (-(p["gone"] or p["changed"]), p["name"]))
        return {"none": "" if out else "No playlist has changed since Atlas began to keep them.", "playlists": out}

    def versions(self, con, pid, looked):
        rows = con.execute("select no, first, until, name, comment, count, songs from version where playlist = ? order by no desc", (pid,)).fetchall()
        if not rows:
            return {"none": "Nothing is kept of this playlist yet.", "id": pid, "versions": []}
        owner, seen, gone, folder, cover = con.execute("select owner, seen, gone, folder, cover from playlist where id = ?", (pid,)).fetchone()
        out, newer = [], None
        for no, first, until, name, comment, count, blob in rows:
            songs, change = unpack(blob), None
            if newer:
                change = dict(zip(("added", "removed", "moved"), changes(songs, newer[0])), renamed=name != newer[1], comment=comment != newer[2])
            out.append({"at": no, "from": first, "until": until, "name": name, "comment": comment, "songs": count, "next": change})
            newer = songs, name, comment
        return {"none": "" if len(out) > 1 or gone else "This playlist hasn't changed since Atlas began to keep it.", "id": pid,
                "name": out[0]["name"], "owner": owner, "seen": seen if gone else looked, "gone": gone, "folder": folder, "cover": bool(cover),
                "versions": out}

    def one(self, con, pid, at):
        row = con.execute("select v.no, first, until, name, comment, public, owner, songs from version v join playlist p on p.id = playlist "
                          "where playlist = ? and v.no = ?", (pid, int(at) if at.isdecimal() and len(at) < 16 else 0)).fetchone()
        if not row:
            return 404, {"error": "That version isn't kept any more."}
        kept = {r[0]: r[1:] for r in con.execute("select no, nd, path, title, artist, album, mbid from song")}
        finder, songs = Finder(navidrome(self.nd_db)[1]), []
        for no in unpack(row[7]):
            nd, path, title, artist, album, mbid = kept[no]
            now, away = finder.find(nd, path, title, artist, album, mbid)
            songs.append({"id": now, "missing": away, "title": title, "artist": artist, "album": album})
        return 200, {"id": pid, "at": row[0], "from": row[1], "until": row[2], "name": row[3], "comment": row[4], "public": bool(row[5]),
                     "owner": row[6], "lost": sum(not s["id"] for s in songs), "songs": songs}

    # ---- a deleted one that was made again

    def back(self, old, new):
        """The versions of the deleted playlist `old` go on under `new`, the id it was made again with. Returns why not,
        or "". When it came back just as it was, its last version simply goes on."""
        with self.lock, closing(self.kept(make=True)) as con:
            con.execute("begin immediate")
            rows = {r[0]: r[1:] for r in con.execute("select id, owner, gone from playlist where id in (?, ?)", (old, new))}
            newest = "select no, mark from version where playlist = ? order by no desc limit 1"
            is_now, was = (con.execute(newest, (pid,)).fetchone() for pid in (new, old))
            if new not in rows or rows[new][1] or not is_now:
                return "Atlas doesn't see the playlist that was made again."
            if old not in rows:
                return ""                           # done already
            first = con.execute("select min(no) from version where playlist = ?", (new,)).fetchone()[0]
            if old == new or not rows[old][1] or rows[old][0] != rows[new][0] or (was and was[0] > first):
                return "Those are two playlists."
            if was and was[1] == is_now[1] and first == is_now[0]:
                con.execute("update version set until = 0, public = (select public from version where no = ?) where no = ?", (is_now[0], was[0]))
                con.execute("delete from version where no = ?", (is_now[0],))
            con.execute("update version set playlist = ? where playlist = ?", (new, old))
            con.execute("delete from playlist where id = ?", (old,))
            con.execute("commit")
        self.log("playlist memory: a deleted one was brought back")
        return ""

    def post(self, body):
        """POST api/playlist-memory: {"action": "look"}, or "back" with "id" and "as". (status, answer)."""
        action = body.get("action") if isinstance(body, dict) else None
        old, new = (body.get("id"), body.get("as")) if action == "back" else ("-", "-")
        if action not in ("look", "back") or not all(isinstance(x, str) and x for x in (old, new)):
            return 400, {"error": "bad request"}
        why = self.look()
        if why:
            return 503, {"error": why}
        if action == "back":
            try:
                why = self.back(old, new)
            except (Unsure, sqlite3.Error, OSError) as e:
                self.checked = False
                self.log("playlist memory: couldn't be written (%s)" % e)
                return 503, {"error": "Atlas couldn't keep the playlists."}
            if why:
                return 409, {"error": why}
        return 200, {"ok": True, "looked": self.looked}

    def loop(self):
        """A look soon after a start and then every hour, ten minutes after one that failed. A playlist can be made and
        spoiled within a day, so a look a night would be too few."""
        time.sleep(30)
        while True:
            try:
                failed = self.look()
            except Exception as e:
                failed = repr(e)
                self.log("playlist memory failed: %s" % failed)
            time.sleep(600 if failed else HOUR)

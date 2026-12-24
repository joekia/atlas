"""Moments (moments1): the seconds in songs that got Joey.

A key in the desktop app keeps the second a song is at. Atlas has them all, so they are the same on every computer and
outlive the app. It only reads Navidrome's database, to know the songs: it writes nothing there or in the music files.

Each person has their own. "who" is the name they sign in to Navidrome with, in capitals or not, as Navidrome takes it. It
keeps the lists apart and protects nothing: Atlas has no sign-in.

GET api/moments?who=name: every moment of theirs, the last one kept first.
  {"moments": [{"id", "song": Navidrome's id for it now, or null when it isn't in the library any more, "missing": its
   file is away for now, "seconds": how long that song is now, or null, "at": the second in it, one decimal, "kept": when,
   "title", "artist", "album"}]}
  A moment whose song is gone stays, and has its song again once that is back. When its file was replaced by a shorter
  one, "at" can be past the end.
POST api/moments {"who": name, "add": [{"id", "song", "at", "kept", "title", "artist", "album"}], "away": [ids]}: keep
  some, take some away, or both, 500 in one request at most. {"ok": true, "gone": [those of "add" that had been taken away
  before]} once it is on the disk.
  "id" is the app's, new for each moment: letters, digits, - and _, 64 at most. An id Atlas has already changes nothing,
  so a request can be sent again. One that was taken away stays away, whoever sends it later: a moment that is brought
  back needs a new id. "title", "artist" and "album" may be left out. They find a song that got another id before its
  moment was sent.
Times are in seconds. "kept" goes by the computer's clock, and one that is ahead is taken as now. A request counts whole or not at all. An answer that can't be given is {"error": words}: 400 with
"id" too when one moment is to blame (leave it out and send the rest), 409 when there is no room, 413 when the request is
too long, 503 when a file can't be read or written (send it again later).

All of it is in one file, atlas/moments.json, written beside its place and renamed when it is whole. When it can't be read
Atlas says so and leaves it as it is.
"""
import json
import os
import re
import threading
import time

from atlas_memory import Finder, Unsure, fold, reading, songs_in

HOUR, DAY = 3600, 86400
ID = re.compile(r"[A-Za-z0-9_-]{1,64}")
AT_ONCE = 500                   # moments in one request
LONGEST = 512 * 1024            # bytes in one request
MOST = 50000                    # moments kept and taken away together: 8 MB in 15,000 songs, written whole in a quarter of a second
NAMES = ("title", "artist", "album")


class Refused(Exception):
    """This request changes nothing. (the answer's status, why in words, the id of the moment that is to blame)."""


# ---------------------------------------------------------------- what was sent

def named(x):
    return isinstance(x, str) and bool(ID.fullmatch(x))


def number(x):
    return isinstance(x, (int, float)) and not isinstance(x, bool)


def words(x):
    """A name as it can be kept: half a letter (a lone surrogate) could never be written as an answer again."""
    return " ".join(x.encode("utf-8", "ignore").decode().split())[:500] if isinstance(x, str) else ""


def person(x):
    """Whose moments, from the name they sign in with. Refused when there is none."""
    who = words(x).casefold()
    if not who:
        raise Refused(400, "It isn't said whose moments.")
    return who


def sent(body, now):
    """({id: moment}, [ids to take away]) of a request, or Refused."""
    add, away = (body.get("add", []), body.get("away", [])) if isinstance(body, dict) else (None, None)
    if not isinstance(add, list) or not isinstance(away, list) or not (add or away):
        raise Refused(400, "That is not a list of moments.")
    if len(add) + len(away) > AT_ONCE:
        raise Refused(400, "Those are too many at once. %d is the most." % AT_ONCE)
    if not all(map(named, away)):
        raise Refused(400, "A moment to take away has no proper id.")
    out = {}
    for m in add:
        if not isinstance(m, dict) or not named(m.get("id")):
            raise Refused(400, "A moment has no proper id.")
        if not named(m.get("song")):
            raise Refused(400, "That moment has no song.", m["id"])
        if not number(m.get("at")) or not 0 <= m["at"] <= DAY:
            raise Refused(400, "That second can't be in a song.", m["id"])
        # A computer's clock may be ahead, by hours or by years. The moment is worth more than its time: it is as of now.
        if not number(m.get("kept")) or not m["kept"] > 0:
            raise Refused(400, "That time can't be right.", m["id"])
        out.setdefault(m["id"], {"song": m["song"], "at": round(m["at"] + 0.0, 1), "kept": int(min(m["kept"], now)),
                                 **{k: words(m.get(k)) for k in NAMES}})
    return out, away


# ---------------------------------------------------------------- the songs

def follow(songs, media):
    """{song id a moment came with: (its id now or None, whether its file is away for now)}. `songs` is what is kept
    of each, under that same id: [id it was last found by, path, title, artist, album, recording id], and is brought up
    to date, because the next change is found from how the song is now. The id it came with goes first. Another album's
    copy of the recording only stands in for a song that is gone. It changes nothing in what is kept, so the song's own
    file is found again when it is back, which can be under a new id."""
    finder, out = Finder(media), {}
    for first, row in songs.items():
        nd, away = (first, False) if first in media and not media[first][5] else finder.find(*row)
        if nd and (nd in (first, row[0]) or media[nd][0] == row[1] or fold(media[nd][3]) == fold(row[4])):
            songs[first] = [nd, *media[nd][:5]]
        out[first] = nd, away
    return out


def lengths(con, ids):
    """{song id: how many seconds long it is}, for those Navidrome knows."""
    found = (con.execute("select id, duration from media_file where id = ?", (s,)).fetchone() for s in ids)
    return {r[0]: r[1] for r in found if r and r[1]}


# ---------------------------------------------------------------- what is kept

def count(kept):
    """(how many moments are kept, how many were taken away), of everybody."""
    return tuple(sum(len(mine[k]) for mine in kept["people"].values()) for k in ("moments", "gone"))


class Moments:
    def __init__(self, file, nd_db, log, clock=time.time):
        self.file, self.nd_db, self.log, self.clock, self.lock, self.error = file, nd_db, log, clock, threading.Lock(), ""

    def load(self):
        """{"v": 1, "songs": as in follow, "people": {who: {"moments": {id: {"song", "at", "kept"}}, "gone": [ids taken
        away]}}}. Raises Unsure when the file is there and can't be read: that must never look like "no moments yet"."""
        try:
            with open(self.file, encoding="utf-8") as f:
                kept = json.load(f)
            fine = kept["v"] == 1 and all(len(row) == 6 for row in kept["songs"].values()) and all(
                all(named(x) for x in mine["gone"]) and all(m["song"] in kept["songs"] and number(m["at"]) and number(m["kept"])
                                                            for m in mine["moments"].values()) for mine in kept["people"].values())
            if not fine:
                raise ValueError("not moments this Atlas knows")
            return kept
        except FileNotFoundError:
            return {"v": 1, "songs": {}, "people": {}}
        except (OSError, ValueError, KeyError, TypeError, AttributeError, RecursionError) as e:
            raise Unsure("Atlas can't read the moments it keeps. It left the file as it is.") from e

    def save(self, kept):
        """On the disk when this returns: the app forgets a moment it still had to send once Atlas has it."""
        try:
            with open(self.file + ".tmp", "w", encoding="utf-8") as f:
                json.dump(kept, f, separators=(",", ":"))
                f.flush()
                os.fsync(f.fileno())
            os.replace(self.file + ".tmp", self.file)
        except OSError as e:
            raise Unsure("Atlas couldn't keep the moments.") from e

    def songs_now(self):
        with reading(self.nd_db) as con:
            return songs_in(con)

    # ---- asked by the app

    def get(self, who):
        """GET api/moments. (status, answer)."""
        try:
            who, kept = person(who), self.load()
            mine = kept["people"].get(who, {"moments": {}})["moments"]
            songs = {m["song"]: kept["songs"][m["song"]] for m in mine.values()}
            now, long = {}, {}
            if songs:
                with reading(self.nd_db) as con:
                    now = follow(songs, songs_in(con))
                    long = lengths(con, {song for song, _ in now.values() if song})
        except Refused as e:
            return self.refused(e)
        except Unsure as e:
            return self.unsure(e)
        rows = []
        for mid, m in mine.items():
            (song, away), row = now[m["song"]], songs[m["song"]]
            rows.append({"id": mid, "song": song, "missing": away, "seconds": long.get(song), "at": m["at"], "kept": m["kept"], **dict(zip(NAMES, row[2:5]))})
        return 200, {"moments": sorted(rows, key=lambda m: (-m["kept"], m["id"]))}

    def post(self, body):
        """POST api/moments. (status, answer)."""
        try:
            add, away = sent(body, int(self.clock()))
            who = person(body.get("who"))
            with self.lock:
                kept = self.load()
                before = count(kept)
                gone = self.change(kept, who, add, away)
                after = count(kept)
                if after != before:
                    if sum(after) > max(MOST, sum(before)):
                        raise Refused(409, "There is no room for more moments. Atlas keeps %d." % MOST)
                    self.save(kept)
                    self.log("moments: %d kept, %d taken away" % after)
            return 200, {"ok": True, "gone": gone}
        except Refused as e:
            return self.refused(e)
        except Unsure as e:
            return self.unsure(e)

    def change(self, kept, who, add, away):
        """Put a request into what is kept, among the moments of this person alone. Returns the ids of `add` that they had
        taken away."""
        mine = kept["people"].setdefault(who, {"moments": {}, "gone": []})
        gone = dict.fromkeys(mine["gone"] + away)
        mine["gone"] = list(gone)
        mine["moments"] = {mid: m for mid, m in mine["moments"].items() if mid not in gone}
        new = {mid: m for mid, m in add.items() if mid not in gone and mid not in mine["moments"]}
        if new:
            with reading(self.nd_db) as con:
                media = songs_in(con)
                long = lengths(con, {m["song"] for m in new.values()})
            for mid, m in new.items():
                if m["at"] > long.get(m["song"], DAY) + 1:     # a player's clock and Navidrome's differ a little
                    raise Refused(400, "That second is past the end of the song.", mid)
                kept["songs"].setdefault(m["song"], [m["song"], "", *(m[k] for k in NAMES), ""])
                mine["moments"][mid] = {k: m[k] for k in ("song", "at", "kept")}
            follow(kept["songs"], media)
        used = {m["song"] for one in kept["people"].values() for m in one["moments"].values()}
        kept["songs"] = {s: row for s, row in kept["songs"].items() if s in used}
        return [mid for mid in add if mid in gone]

    def refused(self, e):
        code, why, *mid = e.args
        return code, dict({"error": why}, **({"id": mid[0]} if mid else {}))

    def unsure(self, e):
        """A 503 with why, and what was behind it in the log, once and not for every question."""
        if str(e) != self.error:
            self.log("moments: %s (%s)" % (e, e.__cause__))
        self.error = str(e)
        return 503, {"error": str(e)}

    # ---- by itself

    def look(self):
        """Bring what finds the songs again up to date."""
        with self.lock:
            kept = self.load()
            was = dict(kept["songs"])
            if was:
                follow(kept["songs"], self.songs_now())
                if kept["songs"] != was:
                    self.save(kept)
        self.error = ""

    def loop(self):
        """Every hour. A song can be moved, and later replaced, while no moment is kept or asked for. Then only what it
        was called in between finds it."""
        while True:
            time.sleep(HOUR)
            try:
                self.look()
            except Unsure as e:
                self.unsure(e)
            except Exception as e:
                self.log("moments: failed (%r)" % e)

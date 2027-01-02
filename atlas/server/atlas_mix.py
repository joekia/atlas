"""The mix of the day (onemix1): one Daily mix for all of Joey's devices.

The apps make it (engine/src/daily.rs in atlas_desktop_client): the first of them that is opened on a day, or the one where "Get a new
one" was pressed. Atlas only keeps it, so that the others show the same one. It is told a day and Navidrome's song ids, and nothing else.

GET api/daily-mix?day=2027-01-02: {"day", "mark", "songs": [ids, in the order they play]}. "mark" is "" and "songs" is empty while nobody
  has made one for that day. The day is the device's own: one that travels may be a day ahead or behind.
POST api/daily-mix {"day", "songs", "instead"}: "instead" is the mark of the mix that this one takes the place of, "" for the first of the
  day. The answer is the same as above, and always the mix that holds now: the one that was sent, or the one somebody else sent first. So
  two at once end with one mix. "mark" is made of the day and the songs, and is the same again when this file was lost and a device
  brings its mix back.
{"error": words} with 400 when something is not as it should be, and nothing was changed.

What is new is told to the open questions of ATLAS Connect too (docs/connect.md, "mix"). All of it is in one small file,
atlas/daily-mix.json, with the three days that it can be somewhere on earth. When that can't be written, the mix holds until Atlas is
started again.
"""
import datetime
import hashlib
import json
import os
import re
import threading
import time

SONGS = 100
DAY = re.compile(r"[0-9]{4}-[0-9]{2}-[0-9]{2}")
SONG = re.compile(r"[A-Za-z0-9_-]{1,64}")


class Wrong(Exception):
    """What was asked is not as it is written above."""


def read_day(day, today):
    """A day that it is somewhere now. A device whose clock is a year ahead would else leave its mix here for good."""
    try:
        if isinstance(day, str) and DAY.fullmatch(day) and abs((datetime.date.fromisoformat(day) - today).days) <= 1:
            return day
    except ValueError:      # the 31st of February
        pass
    raise Wrong("That isn't a day that it can be now.")


def read_songs(songs):
    if not isinstance(songs, list) or not 1 <= len(songs) <= SONGS:
        raise Wrong("songs isn't a list of 1 to %d ids." % SONGS)
    if not all(isinstance(one, str) and SONG.fullmatch(one) for one in songs):
        raise Wrong("One of songs isn't an id.")
    if len(set(songs)) != len(songs):
        raise Wrong("A song is in songs twice.")
    return songs


def mark_of(day, songs):
    return hashlib.sha256(" ".join([day] + songs).encode()).hexdigest()[:16] if songs else ""


class Mixes:
    def __init__(self, home, tells=lambda mark: None, log=lambda *what: None, clock=time.time):
        self.file, self.tells, self.log, self.clock = os.path.join(home, "daily-mix.json"), tells, log, clock
        self.lock = threading.Lock()
        self.days, self.last = {}, ""       # the songs of each day, and the mark of the mix that was kept last
        self.unwritten = False
        try:
            with open(self.file, encoding="utf-8") as f:
                held = json.load(f)
            self.days, self.last = {str(datetime.date.fromisoformat(day)): read_songs(songs) for day, songs in held["days"].items()}, str(held["last"])
        except (OSError, ValueError, KeyError, TypeError, AttributeError, Wrong):
            pass                            # none yet, or one that can't be read: the next device brings its mix back
        if self.last:
            tells(self.last)

    def today(self):
        return datetime.datetime.fromtimestamp(self.clock(), datetime.timezone.utc).date()

    def told(self, day):
        songs = self.days.get(day, [])
        return 200, {"day": day, "mark": mark_of(day, songs), "songs": songs}

    def view(self, day):
        """(status, answer) for GET api/daily-mix."""
        try:
            with self.lock:
                return self.told(read_day(day, self.today()))
        except Wrong as why:
            return 400, {"error": str(why)}

    def post(self, body):
        """(status, answer) for POST api/daily-mix."""
        if not isinstance(body, dict):
            return 400, {"error": "bad request"}
        try:
            with self.lock:
                today = self.today()
                day, songs = read_day(body.get("day"), today), read_songs(body.get("songs"))
                if not isinstance(body.get("instead"), str):
                    raise Wrong("instead isn't a mark.")
                if body["instead"] == mark_of(day, self.days.get(day, [])) and songs != self.days.get(day):
                    self.days[day] = songs
                    self.days = {one: held for one, held in self.days.items() if abs((datetime.date.fromisoformat(one) - today).days) <= 1}
                    self.last = mark_of(day, songs)
                    self.keep()
                    self.tells(self.last)
                return self.told(day)
        except Wrong as why:
            return 400, {"error": str(why)}

    def keep(self):
        try:
            with open(self.file + ".tmp", "w", encoding="utf-8") as f:
                json.dump({"v": 1, "days": self.days, "last": self.last}, f, separators=(",", ":"))
            os.replace(self.file + ".tmp", self.file)
            self.unwritten = False
        except OSError as e:
            if not self.unwritten:
                self.log("daily mix: it could not be written down (%s), and holds until Atlas is started again" % type(e).__name__)
            self.unwritten = True

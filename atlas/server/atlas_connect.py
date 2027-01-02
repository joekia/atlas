"""ATLAS Connect (connect1): which device plays what, and commands from one to another.

The protocol is docs/connect.md; the players are built against that, so a change here is a change there. Everything is in memory: after a
restart each device says anew what it is. Nothing in here goes to the log.
"""
import json
import math
import re
import secrets
import threading
import time

HERE = 45           # seconds after its last question that a device counts as away
KEPT = 7 * 86400    # how long one that is away stays on the list
WAIT = 25           # the longest a question stays open
FRESH = 15          # seconds a command waits to be fetched
LOOK = 5            # how often an open question looks for devices that went away
DEVICES = 32
NAME = 60           # characters
OPEN = 4            # questions of one device at once: an app that asks more is broken
WAITING = 50        # commands of one device
SONGS = 5000
APP = 1024          # bytes: what a device says about its app
KINDS = ("mac", "windows", "iphone", "ipad")
REPEATS = ("off", "all", "one")
COMMANDS = ("play", "pause", "next", "previous", "seek", "volume", "repeat", "shuffle", "jump", "load", "add", "bring", "name")
NEWEST_ONLY = ("seek", "volume")
DEVICE = re.compile(r"[A-Za-z0-9-]{8,64}")
SONG = re.compile(r"[A-Za-z0-9_-]{1,64}")
COVER = re.compile(r"[A-Za-z0-9_:-]{1,100}")     # a disc's has a colon: dc-<album>:2_<when>


class Wrong(Exception):
    """What was asked is not as docs/connect.md has it."""


def words(value, most, what):
    if not isinstance(value, str):
        raise Wrong("%s isn't text." % what)
    return " ".join(value.split())[:most]


def number(value, low, high, what):
    if isinstance(value, bool) or not isinstance(value, (int, float)) or not math.isfinite(value) or not low <= value <= high:
        raise Wrong("%s isn't a number from %s to %s." % (what, low, high))
    return value


def whole(value, low, high, what):
    if number(value, low, high, what) != int(value):
        raise Wrong("%s isn't a whole number." % what)
    return int(value)


def one_of(value, among, what):
    if value not in among:
        raise Wrong("%s is none of %s." % (what, ", ".join(among)))
    return value


def matching(value, pattern, what):
    if not isinstance(value, str) or not pattern.fullmatch(value):
        raise Wrong("%s isn't an id." % what)
    return value


def song_ids(value):
    if not isinstance(value, list) or len(value) > SONGS:
        raise Wrong("songs isn't a list of up to %d ids." % SONGS)
    return [matching(one, SONG, "One of songs") for one in value]


def read_song(song):
    if song is None:
        return None
    if not isinstance(song, dict):
        raise Wrong("song isn't a song.")
    told = {"id": matching(song.get("id"), SONG, "song.id")}
    for part in ("title", "artist", "album"):
        told[part] = words(song.get(part) or "", 300, "song." + part)
    # Only shown. One that can't be passed on is left out: the others are to know the song all the same.
    for part, pattern in (("albumId", SONG), ("cover", COVER)):
        told[part] = song[part] if isinstance(song.get(part), str) and pattern.fullmatch(song[part]) else None
    told["length"] = None if song.get("length") is None else number(song["length"], 0, 1e6, "song.length")
    return told


def read_from(place):
    """Where the queue comes from: an album, a playlist. Only its words, and what it takes to open it."""
    if place is None:
        return None
    if not isinstance(place, dict) or len(place) > 8:
        raise Wrong("from isn't a place.")
    return {words(name, 20, "from"): words(value, 300, "from") if isinstance(value, str) else whole(value, 0, 1e12, "from") for name, value in place.items() if value is not None}


def read_app(app):
    """What a device says about the ATLAS on it: passed on as it is, or left out. Nothing here goes by it."""
    if not isinstance(app, dict) or not app:
        return {}
    try:
        return {"app": app} if len(json.dumps(app, allow_nan=False)) <= APP else {}
    except (ValueError, RecursionError):
        return {}


def read_now(body):
    """What a device said, as the others get it."""
    takes = body.get("takes")
    if not isinstance(takes, list):
        raise Wrong("takes isn't a list.")
    queue = body.get("queue")
    if queue is not None:
        if not isinstance(queue, dict):
            raise Wrong("queue isn't a queue.")
        of = whole(queue.get("of"), 0, SONGS, "queue.of")
        queue = {"stamp": words(queue.get("stamp"), 64, "queue.stamp"), "index": whole(queue.get("index"), 0, max(of - 1, 0), "queue.index"), "of": of}
    song = read_song(body.get("song"))
    return {
        "name": words(body.get("name"), NAME, "name") or "ATLAS", "kind": one_of(body.get("kind"), KINDS, "kind"),
        "takes": [one for one in COMMANDS if one in takes],     # one that this Atlas doesn't know can't be passed on
        "playing": bool(song) and body.get("playing") is True, "at": number(body.get("at") or 0, 0, 1e6, "at"),
        "volume": None if body.get("volume") is None else whole(body["volume"], 0, 100, "volume"),
        "repeat": one_of(body.get("repeat") or "off", REPEATS, "repeat"), "shuffle": body.get("shuffle") is True, "song": song,
        "sound": words(body.get("sound") or "", 80, "sound"), "queue": queue, "from": read_from(body.get("from")),
        "did": whole(body.get("did") or 0, 0, 1e15, "did"), "said": words(body.get("said") or "", 300, "said"),
        **read_app(body.get("app")),
    }


def read_command(body):
    do = one_of(body.get("do"), COMMANDS, "do")
    told = {"do": do}
    if do == "seek":
        told["at"] = number(body.get("at"), 0, 1e6, "at")
    elif do == "volume":
        told["percent"] = whole(body.get("percent"), 0, 100, "percent")
    elif do == "repeat":
        told["mode"] = one_of(body.get("mode"), REPEATS, "mode")
    elif do == "shuffle":
        if not isinstance(body.get("on"), bool):
            raise Wrong("on is neither true nor false.")
        told["on"] = body["on"]
    elif do == "jump":
        told.update(index=whole(body.get("index"), 0, SONGS - 1, "index"), stamp=words(body.get("stamp"), 64, "stamp"))
    elif do == "load":
        songs = song_ids(body.get("songs"))
        if not songs:
            raise Wrong("songs is empty.")
        told.update(songs=songs, index=whole(body.get("index"), 0, len(songs) - 1, "index"), at=number(body.get("at") or 0, 0, 1e6, "at"),
                    playing=body.get("playing") is not False, repeat=one_of(body.get("repeat") or "off", REPEATS, "repeat"))
        told["place"] = read_from(body.get("place"))
        if body.get("beside") is True:          # nothing is handed over: the one that sends it plays on
            told["beside"] = True
    elif do == "add":
        told["songs"] = song_ids(body.get("songs"))
        if not told["songs"]:
            raise Wrong("songs is empty.")
        for what in ("next", "play"):
            if not isinstance(body.get(what, False), bool):
                raise Wrong("%s is neither true nor false." % what)
            told[what] = body.get(what, False)
        if told["play"] and not told["next"]:
            raise Wrong("play goes with next only.")
        told["at"] = number(body.get("at") or 0, 0, 1e6, "at")
    elif do == "name":
        told["name"] = words(body.get("name"), NAME, "name")
    return told


class Device:
    def __init__(self):
        self.now = None         # what it said last, and when
        self.said_at = 0.0
        self.seen = 0.0         # when it last asked or said something
        self.here = True
        self.open = 0           # its questions that wait at the moment
        self.stamp = None       # of the songs it sent
        self.songs = []
        self.commands = []      # (number, when, command)

    def goes(self):
        """It is away. Its name stays on the list, and what it played doesn't."""
        self.here, self.stamp, self.songs, self.commands = False, None, [], []


class Connect:
    def __init__(self, clock=time.monotonic):
        self.clock = clock
        self.changed = threading.Condition()
        self.boot = secrets.token_hex(8)
        self.rev = 1
        self.number = int(time.time() * 1000)    # so a number from before a restart is always lower than a new one
        self.devices = {}
        self.mix = ""           # the mark of the Daily mix that was kept last (atlas_mix.py)

    def mix_is(self, mark):
        """There is another Daily mix: the devices hear of it at once, and ask for it themselves."""
        with self.changed:
            self.mix = mark
            self.news()

    # called with the lock held

    def news(self):
        self.rev += 1
        self.changed.notify_all()

    def sweep(self):
        now, news = self.clock(), False
        for who, device in list(self.devices.items()):
            if device.here and now - device.seen > HERE:
                device.goes()
                news = True
            elif not device.here and now - device.seen > KEPT:
                del self.devices[who]
                news = True
            device.commands = [one for one in device.commands if now - one[1] <= FRESH]
        if news:
            self.news()

    def present(self, who):
        device = self.devices.get(who)
        return device if device and device.here else None

    def listed(self):
        now = self.clock()
        since = lambda then: max(0, int((now - then) * 1000))
        return [{"device": who, "here": True, **device.now, "age": since(device.said_at)} if device.here
                else {"device": who, "here": False, "name": device.now["name"], "kind": device.now["kind"], "away": since(device.seen),
                      **({"app": device.now["app"]} if "app" in device.now else {})}
                for who, device in self.devices.items()]

    # what is asked

    def post(self, what, body):
        """The POSTs, by the last part of their address. Returns the status and the answer."""
        if not isinstance(body, dict):
            return 400, {"error": "bad request"}
        try:
            with self.changed:
                self.sweep()
                return {"now": self.says, "do": self.command, "bye": self.leaves}[what](body)
        except Wrong as why:
            return 400, {"error": str(why)}

    def says(self, body):
        who, now = matching(body.get("device"), DEVICE, "device"), read_now(body)
        songs = song_ids(body["songs"]) if body.get("songs") is not None else None
        if songs is not None and (not now["queue"] or len(songs) != now["queue"]["of"]):
            raise Wrong("songs isn't the whole queue.")
        device = self.devices.get(who)
        if not device:
            if len(self.devices) >= DEVICES:        # the one that is away the longest makes room
                away = [(one.seen, name) for name, one in self.devices.items() if not one.here]
                if not away:
                    return 409, {"error": "There are too many devices already."}
                del self.devices[min(away)[1]]
            device = self.devices[who] = Device()
        device.now, device.said_at, device.here = now, self.clock(), True
        device.seen = device.said_at
        stamp = now["queue"] and now["queue"]["stamp"]
        if songs is not None:
            device.stamp, device.songs = stamp, songs
        elif device.stamp != stamp:
            device.stamp, device.songs = None, []
        self.news()
        return 200, {"ok": True, "boot": self.boot, "wants": ["songs"] if stamp and device.stamp is None else []}

    def leaves(self, body):
        device = self.present(matching(body.get("device"), DEVICE, "device"))
        if device:
            device.goes()
            device.seen = self.clock()
            self.news()
        return 200, {"ok": True}

    def command(self, body):
        by, to = matching(body.get("from"), DEVICE, "from"), matching(body.get("to"), DEVICE, "to")
        told = read_command(body)
        device = self.present(to)
        if not device:
            return 404, {"error": "That device isn't here any more."}
        if told["do"] not in device.now["takes"]:
            return 409, {"error": "%s can't do that." % device.now["name"]}
        if told["do"] in NEWEST_ONLY:
            device.commands = [one for one in device.commands if one[2]["do"] != told["do"]]
        if len(device.commands) >= WAITING:
            return 409, {"error": "%s doesn't answer." % device.now["name"]}
        self.number += 1
        device.commands.append((self.number, self.clock(), {"n": self.number, "from": by, **told}))
        self.changed.notify_all()
        return 200, {"ok": True, "n": self.number}

    def queue(self, who):
        """What "play here" needs of another device."""
        with self.changed:
            self.sweep()
            device = self.present(who)
            if not device or not device.songs:
                return 404, {"error": "That device isn't here any more." if not device else "%s has no queue." % device.now["name"]}
            now = device.now
            return 200, {"device": who, "songs": device.songs, "stamp": device.stamp, "index": now["queue"]["index"], "at": now["at"],
                         "age": max(0, int((self.clock() - device.said_at) * 1000)), "playing": now["playing"], "repeat": now["repeat"], "from": now["from"]}

    def listen(self, who, boot=None, since=0, after=0, wait=WAIT):
        """An open question: answered when there is something new, or a command for this device, or when the time is up."""
        if not isinstance(who, str) or not DEVICE.fullmatch(who):
            return 400, {"error": "device isn't an id."}
        with self.changed:
            if boot != self.boot:       # it knows nothing of this run of Atlas
                since = after = 0
            ends = self.clock() + max(0, min(wait, WAIT))
            while True:
                self.sweep()
                device, now = self.present(who), self.clock()
                told = {"boot": self.boot, "rev": self.rev, "wants": [] if device else ["now"], "devices": self.listed(), "commands": [], **({"mix": self.mix} if self.mix else {})}
                if not device:
                    return 200, told
                device.seen = now
                device.commands = [one for one in device.commands if one[0] > after]
                if device.commands or since != self.rev or now >= ends:
                    told["commands"] = [one[2] for one in device.commands]
                    return 200, told
                if device.open >= OPEN:
                    return 429, {"error": "This device has too many questions open."}
                device.open += 1
                try:
                    self.changed.wait(min(LOOK, ends - now))
                finally:
                    device.open -= 1

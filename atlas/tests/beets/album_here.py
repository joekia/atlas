"""What the album_*.sh checks share: Doctor with its HTTP API, a library of made-up songs, and a stand-in Navidrome that keeps
Navidrome's rules, so that a wrong order shows. It knows a song by its path, or, when that is gone, by its tags; a song found by neither
is another song. An album is its artist, title, year and disambiguation. It reads a file again only when its time is later, and only in a scan.
What a real Navidrome does with all of it is tests/navidrome/album.sh, which has ND_USER set, and there none is stood in for.

doctor_here.py is how Doctor is loaded; `T` is the folder of the script that asks."""
import datetime
import hashlib
import json
import os
import threading
import time
import urllib.error
import urllib.parse
import urllib.request

from doctor_here import check, done, ld  # noqa: F401  (for the scripts)

T = os.environ["T"]
LIB = T + "/lib"
SOUND = (".flac", ".mp3", ".m4a", ".opus")
albums = ld.albumset


class Navidrome:
    """reads: whether a scan reads anything. seen: what every scan found, as (folders, titles of the albums)."""
    file = T + "/navidrome.json"

    def __init__(self):
        self.reads, self.seen, self.up, self.top, self.last = True, [], True, "", 0
        self.marks = {}
        self.songs = json.load(open(self.file)) if os.path.exists(self.file) else {}

    def scan(self):
        from mediafile import MediaFile
        here = {}
        for d, _, files in os.walk(LIB):
            if "/.doctor" not in d:
                here.update({os.path.relpath(os.path.join(d, f), LIB): os.path.join(d, f) for f in files if f.endswith(SOUND)})
        by_path = {s["path"]: s for s in self.songs.values()}
        new = []
        for path, full in here.items():
            ms = os.stat(full).st_mtime_ns // 1000000
            was = by_path.get(path)
            if was and was["ms"] >= ms:
                was["missing"] = False
                continue
            m = MediaFile(full)
            tags = {"title": m.title, "artist": m.artist, "album": m.album, "track": m.track, "disc": m.disc, "ms": ms, "path": path, "missing": False,
                    "albumId": "al" + hashlib.sha1(repr((m.albumartist, m.album, m.year, m.albumdisambig, m.mb_albumid)).encode()).hexdigest()[:20]}
            if was:
                was.update(tags)
            else:
                new.append(tags)
        gone = [s for s in self.songs.values() if s["path"] not in here]
        for tags in new:
            same = lambda s: all(s[k] == tags[k] for k in ("title", "artist", "album", "track", "disc", "albumId"))
            was = next((s for s in gone if same(s)), None)
            if was:
                gone.remove(was)
            else:
                was = {"id": "so%d" % (len(self.songs) + 1)}
                self.songs[was["id"]] = was
            was.update(tags)
        for s in gone:
            s["missing"] = True
        with open(self.file, "w") as f:
            json.dump(self.songs, f)
        self.last += 1
        for s in self.songs.values():
            d = os.path.join(LIB, os.path.dirname(s["path"]))
            if not s["missing"]:
                self.marks[s["albumId"]] = repr([(f, os.stat(os.path.join(d, f)).st_mtime_ns) for f in sorted(os.listdir(d)) if f.startswith("cover")])
        self.seen.append((sorted({os.path.dirname(p) for p in here}), sorted({s["album"] or "" for s in self.songs.values() if not s["missing"]})))

    def api(self, method, path, **_):
        if not self.up:
            raise urllib.error.URLError("nobody there")
        if path.startswith("/api/album/"):             # what its pictures are told apart by: here, as they were at the last scan
            return {"imageHash": self.marks.get(path.rsplit("/", 1)[1])}
        q = urllib.parse.parse_qs(urllib.parse.urlparse(path).query)
        out = []
        for s in self.songs.values():
            if ("id" in q and s["id"] not in q["id"] or "album_id" in q and s["albumId"] not in q["album_id"]
                    or "path" in q and not s["path"].startswith(q["path"][0]) or q.get("missing") == ["false"] and s["missing"]):
                continue
            at = datetime.datetime.fromtimestamp(s["ms"] / 1000, datetime.timezone.utc)
            out.append(dict({k: s[k] for k in ("id", "title", "album", "albumId", "missing")}, path=self.top + s["path"],
                            updatedAt=at.strftime("%Y-%m-%dT%H:%M:%S.") + "%03dZ" % (s["ms"] % 1000)))
        return out

    def subsonic(self, method, **_):
        if not self.up:
            raise urllib.error.URLError("nobody there")
        if method == "startScan" and self.reads:
            self.scan()
        return {"scanStatus": {"scanning": False, "lastScan": str(self.last)}}


REAL = ld.nd_on()
if not REAL:
    nd = Navidrome()
    ld.nd_on, ld.nd_api, ld.subsonic = lambda: True, nd.api, nd.subsonic
ld.bind_beets()


def serve():
    srv = ld.ThreadingHTTPServer(("127.0.0.1", 0), ld.Handler)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    return srv.server_address[1]


PORT = serve()


def ask(path, body=None):
    """(status, answer) of Doctor: an object, or the bytes of a picture."""
    req = urllib.request.Request("http://127.0.0.1:%d/%s" % (PORT, path), method="POST" if body else "GET",
                                 data=json.dumps(dict(body, token=ld.TOKEN)).encode() if body else None, headers={"Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=120) as r:
            raw, kind, code = r.read(), r.headers["Content-Type"], r.status
    except urllib.error.HTTPError as x:
        raw, kind, code = x.read(), x.headers["Content-Type"], x.code
    return code, json.loads(raw) if kind.startswith("application/json") else raw


def press(op, **more):
    return ask("api/action", dict(more, op=op))


def until(what, limit=90):
    """Waits for something to be true, and gives it back."""
    end = time.time() + limit
    while time.time() < end:
        got = what()
        if got:
            return got
        time.sleep(0.05)
    print("  ....  waited too long")
    return None


def over(answer):
    """The job of an answer once it is over."""
    job = answer[1].get("job") or {}
    return until(lambda: next((j for j in ask("api/album/jobs")[1]["done"] if j["job"] == job.get("job")), None)) or {"state": answer, "words": answer}


def album(name):
    return next(a for a in ld.LIB.albums() if a.album == name)


def number(a):
    """Navidrome's number of an album of beets."""
    first = os.path.relpath(os.fsdecode(next(iter(a.items())).path), LIB)
    return next(s["albumId"] for s in (ld.nd_songs() if REAL else nd.songs.values()) if s["path"] == first)


def folder(a):
    return os.path.relpath(os.path.dirname(os.fsdecode(next(iter(a.items())).path)), LIB)


def everything(a):
    """All that an Undo has to bring back: every tag of every file, which file it is, where it is, and what beets has."""
    import mutagen
    known = lambda m, but: {k: m[k] for k in m.keys() if k not in but and m.get(k) not in (None, "", [], 0)}
    out = {"folder": folder(a), "inside": sorted(os.listdir(os.path.join(LIB, folder(a)))), "album": known(a, ("artpath",))}
    for i in a.items():
        path = os.fsdecode(i.path)
        f = mutagen.File(path)
        tags = f.tags if isinstance(f.tags, list) else sorted((k, repr(v)) for k, v in (f.tags or {}).items())
        out[i.id] = (os.path.basename(path), sorted(map(repr, tags)), [p.data for p in getattr(f, "pictures", [])], os.stat(path).st_ino, known(i, ("mtime", "path")))
    return out


def wrong(a, b):
    """Where two of everything() are not the same."""
    return {k: (a.get(k), b.get(k)) for k in {*a, *b} if a.get(k) != b.get(k)}

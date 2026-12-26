"""Repairing one song, the part with Soulseek (repair1): one file is searched for and got, instead of the whole album.

Joey, Dec 25, 2026: "You can do yes to adding the draft for the fixes." Doctor finds the songs that break off or skip; the desktop
app shows them and has the keys. A search and a download reach other people on Soulseek: only a press starts one, here as on
the Soulseek page. What is done with the file is Doctor's (doctor/doctor_repair.py): it reads which file was asked for in
atlas/repair-want.json, and says what became of it in library-doctor/repairs.json.

  GET api/repair                 {"repairs": [R, ...]}
  GET api/repair?song=N          R, 404 when that song has none. N is Doctor's (beets') number for the song.
  GET api/repair/N/new           the new file, while it waits for a decision
  POST api/repair                {"action": "search", "song": N, "q": other words (optional)}
                                 {"action": "get", "song": N, "copy": id}
                                 {"action": "stop", "song": N}                a search or a download; the copies are forgotten

  R: {"song", "title", "artist", "of": the seconds it should have, "yours": {"plays", "quality", "size"}, "since", "state", ...}
    searching, found   "copies": [{"copy", "length", "folder", "quality", "size", "free", "queue", "speed"}], best first, 12 at most;
                       "early": how many end too early as well, "other": in another kind of file, "unsaid": that give no length
    getting            "copy", "got", "size", "place", "speed"
    failed             "why", and the copies, so that another one can be got
    checking
    here               "new": {"plays", "quality", "size"}, "same": true, false or null (Doctor can't tell), "whole", "why"
    in                 "new", "until": when the old file leaves the trash

Whose file it is never leaves Atlas: a copy has a number, not a name. Tests: tests/test_repair_api.py (fake slskd).
"""
import hashlib
import json
import os
import re
import sqlite3
import threading
import time
import unicodedata

NEAR = 3.0                                        # seconds a whole copy may differ
MOST = 12
KINDS = ("flac", "mp3", "m4a", "ogg", "opus")
STALE = 24 * 3600                                 # what a search found is of no use the next day
HANDED = 20 * 60                                  # slskd has it all, and Doctor still hasn't
OTHER_TAKE = re.compile(r"\b(live|remix|acoustic|demo|instrumental|karaoke|cover|session|rehearsal)\b", re.I)


class No(Exception):
    def __init__(self, code, why):
        super().__init__(why)
        self.code = code


def plain(s):
    s = "".join(c for c in unicodedata.normalize("NFKD", s or "") if not unicodedata.combining(c)).casefold()
    return " ".join(re.sub(r"[^\w]+|_", " ", re.sub(r"['’‘`´]", "", s)).split())


def main_part(title):
    """The title without what stands in brackets or behind a slash: people leave that out, or write it in another way."""
    return re.split(r"\s+/\s+|\s*[(\[]|\s+feat\.? ", title or "")[0].strip() or title or ""


def words_for(artist, title):
    """What is searched for. Soulseek looks for whole words, and a sign in one of them finds nothing."""
    return " ".join(dict.fromkeys((plain(main_part(artist)) + " " + plain(main_part(title))).split()))


def sort_out(responses, song, base, folder_of, quality):
    """(the copies that can be asked for, how many end too early, are another kind of file, don't say how long they are)."""
    want, kind = plain(main_part(song["title"])), song["kind"]
    takes = {m.lower() for m in OTHER_TAKE.findall(song["title"] + " " + (song.get("album") or ""))}
    copies, early, other, unsaid = [], 0, 0, 0
    for r in responses or []:
        for f in r.get("files") or []:
            path = f.get("filename") or ""
            name = base(path)
            stem, ext = os.path.splitext(name)
            ext = (f.get("extension") or ext).lower().lstrip(".")
            if ext not in KINDS and ext not in ("wav", "aif", "aiff", "ape", "wv", "alac", "aac", "wma"):
                continue
            length = int(f.get("length") or 0)
            named = (" " + want + " ") in (" " + plain(stem) + " ")
            # The file may be named in another script. Then its number on the album and its length to a second have to do.
            number = re.match(r"\s*(?:\d{1,2}[-.])?0*(\d{1,3})\b", stem)
            if not named and not (length and abs(length - song["of"]) <= 1.5 and number and int(number.group(1)) == song["track"]):
                continue
            if {m.lower() for m in OTHER_TAKE.findall(stem)} - takes:
                continue
            if ext != kind:
                other += 1
            elif not length:
                unsaid += 1
            elif length < song["of"] - NEAR:
                early += 1
            elif length <= song["of"] + NEAR:
                label, rank = quality([{"ext": ext, "depth": int(f.get("bitDepth") or 0), "rate": int(f.get("sampleRate") or 0),
                                        "kbps": int(f.get("bitRate") or 0), "vbr": bool(f.get("isVariableBitRate"))}])
                user = str(r.get("username") or "")
                copies.append({"copy": hashlib.sha1((user + "\0" + path).encode("utf-8")).hexdigest()[:16], "length": length,
                               "folder": base(folder_of(path)), "quality": label, "size": int(f.get("size") or 0), "free": bool(r.get("hasFreeUploadSlot")),
                               "queue": int(r.get("queueLength") or 0), "speed": int(r.get("uploadSpeed") or 0),
                               "_user": user, "_file": path, "_ext": "." + ext, "_rank": rank, "_named": named})
    copies.sort(key=lambda c: (not c["_named"], not c["free"], -c["_rank"], c["queue"], abs(c["length"] - song["of"]), -c["speed"]))
    return copies[:MOST], early, other, unsaid


def shown(copy):
    return {k: v for k, v in copy.items() if not k.startswith("_")}


class Repair:
    def __init__(self, home, doctor, beets, music, slskd, log=print):
        """slskd: {"call", "start", "queue", "files", "state", "why", "base", "folder", "quality", "error"} of server/atlas.py."""
        self.file, self.doctor, self.beets, self.music = os.path.join(home, "repair-want.json"), doctor, beets, music
        self.slskd, self.log, self.lock = slskd, log, threading.RLock()

    # -------- what is kept

    def load(self):
        try:
            with open(self.file, encoding="utf-8") as f:
                return json.load(f)["songs"]
        except FileNotFoundError:
            return {}
        except (OSError, ValueError, KeyError, TypeError):
            raise No(503, "Atlas can't read what it keeps about repairs.")

    def save(self, songs):
        with open(self.file + ".tmp", "w", encoding="utf-8") as f:
            json.dump({"v": 1, "songs": songs}, f, ensure_ascii=False)
        os.replace(self.file + ".tmp", self.file)

    def done(self):
        """What Doctor did with the files that came."""
        try:
            with open(os.path.join(self.doctor, "repairs.json"), encoding="utf-8") as f:
                return json.load(f)["songs"]
        except (OSError, ValueError, KeyError, TypeError):
            return {}

    def song(self, n):
        """The song as beets has it, and how much of it Doctor could play."""
        try:
            con = sqlite3.connect("file:%s?mode=ro" % self.beets, uri=True, timeout=10)
            try:
                row = con.execute("select title, artist, album, length, track, path, samplerate, bitdepth, bitrate from items where id = ?", (n,)).fetchone()
            finally:
                con.close()
        except sqlite3.Error as e:
            self.log("repair: beets' library can't be read", e)
            raise No(503, "Atlas can't read the library right now.")
        if not row:
            raise No(404, "That song isn't in the library any more.")
        path = os.fsdecode(row[5]) if isinstance(row[5], bytes) else row[5]
        # beets keeps a path from its music folder on, or whole
        rel = path[len(self.music) + 1:] if path.startswith(self.music + "/") else path.split("/library/", 1)[-1] if path.startswith("/") else path
        kind = os.path.splitext(rel)[1].lower().lstrip(".")
        if kind not in KINDS:
            raise No(409, "Doctor can't swap this kind of file.")
        plays, size = None, None
        try:
            with open(os.path.join(self.doctor, "health.json"), encoding="utf-8") as f:
                st = json.load(f)["files"].get(rel)
            plays, size = round(st[5], 1), st[0]
        except (OSError, ValueError, KeyError, TypeError, IndexError):
            pass
        quality, _ = self.slskd["quality"]([{"ext": kind, "depth": row[7] or 0, "rate": row[6] or 0, "kbps": round((row[8] or 0) / 1000), "vbr": False}])
        return {"title": row[0] or "", "artist": row[1] or "", "album": row[2] or "", "of": round(float(row[3] or 0), 1), "track": row[4] or 0, "kind": kind,
                "yours": {"plays": plays, "quality": quality, "size": size}}

    # -------- how a repair stands

    def follow(self, one):
        """What a running search found so far. True: it is worth keeping."""
        try:
            s = self.slskd["call"]("GET", "/searches/" + one["search"]) or {}
            over = bool(s.get("isComplete"))
            answers = self.slskd["call"]("GET", "/searches/%s/responses" % one["search"]) or []
        except self.slskd["error"] as e:
            if getattr(e, "code", 0) != 404:
                raise No(getattr(e, "code", 0) or 502, str(e))
            one["state"] = "found"                    # cleared on the Soulseek page: what was found so far stays
            return True
        one["copies"], one["early"], one["other"], one["unsaid"] = sort_out(answers, one, self.slskd["base"], self.slskd["folder"], self.slskd["quality"])
        if over:
            one["state"] = "found"
        return True

    def transfer(self, one):
        c = one["get"]
        for f in self.slskd["files"](c["_user"], self.slskd["folder"](c["_file"])):
            if f.get("filename") == c["_file"]:
                return f
        return None

    def getting(self, one):
        """({what the app is told}, changed)."""
        c = one["get"]
        out = {"state": "getting", "copy": shown(c), "got": 0, "size": c["size"], "place": None, "speed": 0}
        try:
            f = self.transfer(one)
        except self.slskd["error"] as e:
            raise No(getattr(e, "code", 0) or 502, str(e))
        state = self.slskd["state"](f.get("state")) if f else "gone"
        age = time.time() - one["got_at"]
        if state == "failed":
            why = self.slskd["why"].get(str(f.get("state")).split(", ")[-1], "failed")
            return self.fail(one, "The other side %s it." % why if why == "refused" else "The download %s." % ("was cancelled" if why == "cancelled" else why)), True
        if state in ("done", "gone"):
            done_at = one.setdefault("done_at", time.time()) if state == "done" else one.get("done_at")
            if time.time() - (done_at or one["got_at"]) > HANDED:
                return self.fail(one, "It came, but Doctor never got it." if done_at else "slskd doesn't know about this download any more."), True
            if done_at:
                return {"state": "checking"}, state == "done" and age < HANDED
            return out, False
        out.update(got=int(f.get("bytesTransferred") or 0), place=f.get("placeInQueue") if state == "queued" else None,
                   speed=int(f.get("averageSpeed") or 0) if state == "active" else 0)
        return out, False

    def fail(self, one, why):
        one.update(state="failed", why=why, asked=None, get=None)
        one.pop("done_at", None)
        return self.copies(one)

    def copies(self, one):
        out = {"state": one["state"], "copies": [shown(c) for c in one.get("copies") or []],
               "early": one.get("early", 0), "other": one.get("other", 0), "unsaid": one.get("unsaid", 0)}
        if one["state"] == "failed":
            out["why"] = one.get("why") or "It didn't work."
        return out

    def tell(self, n, one, did):
        """(R or None, whether what is kept changed)."""
        base = {"song": int(n), "title": (one or did).get("title", ""), "artist": (one or did).get("artist", ""), "of": (one or did).get("of"),
                "yours": (did or {}).get("yours") or (one or {}).get("yours"), "since": int((one or did).get("since") or did.get("came") or 0)}
        changed = False
        if one and not one.get("asked"):
            if time.time() - one["since"] > STALE:
                return (self.tell(n, None, did)[0] if did else None), "gone"
            if one["state"] == "searching":
                changed = self.follow(one)
            return dict(base, **self.copies(one)), changed
        if did and (not one or did.get("asked") == one["asked"]):
            state = did.get("state")
            if state == "checking":
                return dict(base, state="checking"), False
            if state == "here":
                return dict(base, state="here", new=did.get("new"), same=did.get("same"), whole=bool(did.get("whole")), why=did.get("why")), False
            if state == "in":
                return dict(base, state="in", new=did.get("new"), until=did.get("until")), False
            if not one:
                return None, False
            if time.time() - one["since"] > STALE:
                return None, "gone"
            one.update(state="found", asked=None, get=None)          # thrown away: the other copies are still there
            one.pop("done_at", None)
            return dict(base, **self.copies(one)), True
        if not one:
            return None, False
        out, changed = self.getting(one)
        return dict(base, **out), changed

    def view(self, only=None):
        """(status, body)."""
        try:
            with self.lock:
                songs, did, out, dirty = self.load(), self.done(), [], False
                for n in sorted(set(songs) | set(did), key=int):
                    if only is not None and n != only:
                        continue
                    try:
                        r, changed = self.tell(n, songs.get(n), did.get(n))
                    except No as e:                    # slskd is away: the others can still be told
                        if only is not None:
                            raise
                        r, changed = {"song": int(n), "title": songs[n]["title"], "artist": songs[n]["artist"], "of": songs[n]["of"], "yours": songs[n]["yours"],
                                      "since": int(songs[n]["since"]), "state": "failed", "why": str(e), "copies": [], "early": 0, "other": 0, "unsaid": 0}, False
                    if changed == "gone":
                        songs.pop(n)
                    dirty = dirty or bool(changed)
                    if r:
                        out.append(r)
                if dirty:
                    self.save(songs)
        except No as e:
            return e.code, {"error": str(e)}
        if only is not None:
            return (200, out[0]) if out else (404, {"error": "That song isn't being repaired."})
        return 200, {"repairs": sorted(out, key=lambda r: -r["since"])}

    def new_file(self, n):
        """Where the new file of a song is, or None."""
        rec = self.done().get(str(n)) or {}
        path = rec.get("file") or ""
        room = os.path.join(self.music, ".doctor-repair")
        return path if rec.get("state") == "here" and os.path.dirname(path) == room and os.path.isfile(path) else None

    # -------- the presses

    def post(self, body):
        """(status, body)."""
        try:
            n, action = body.get("song"), body.get("action")
            if isinstance(n, bool) or not isinstance(n, int) or n < 1 or action not in ("search", "get", "stop"):
                raise No(400, "Say which song, and search, get or stop.")
            with self.lock:
                getattr(self, action)(str(n), body)
        except No as e:
            return e.code, {"error": str(e)}
        except AttributeError:
            return 400, {"error": "bad request"}
        except self.slskd["error"] as e:
            return getattr(e, "code", 0) or 502, {"error": str(e)}
        code, r = self.view(str(n))
        return (200, {"song": n, "state": "none"}) if action == "stop" and code == 404 else (code, r)

    def busy(self, songs, n):
        one = songs.get(n) or {}
        return bool(one.get("asked")) and (self.done().get(n) or {}).get("asked") != one["asked"]

    def search(self, n, body):
        songs = self.load()
        if self.busy(songs, n):
            raise No(409, "A copy of this song is on its way. Stop that first.")
        song = self.song(int(n))
        q = " ".join(str(body.get("q") or "").split())[:200] or words_for(song["artist"], song["title"])
        started = self.slskd["start"](q)
        songs[n] = dict(song, since=time.time(), state="searching", search=started["id"], q=q, copies=[], early=0, other=0, unsaid=0, asked=None)
        self.save(songs)

    def get(self, n, body):
        songs = self.load()
        one = songs.get(n)
        if not one:
            raise No(404, "Search for this song first.")
        if self.busy(songs, n):
            raise No(409, "A copy of this song is on its way already.")
        if one["state"] == "searching":
            self.follow(one)
        c = next((c for c in one.get("copies") or [] if c["copy"] == body.get("copy")), None)
        if not c:
            raise No(404, "That copy isn't there any more. Search again.")
        asked = hashlib.sha1(("%s %s %f" % (n, c["copy"], time.time())).encode()).hexdigest()[:12]
        # Written first: Doctor has to know the file before slskd can hand it on, or it goes to the Inbox.
        before = json.loads(json.dumps(songs))
        one.update(state="getting", asked=asked, get=c, size=c["size"], ext=c["_ext"], got_at=time.time())
        one.pop("done_at", None)
        self.save(songs)
        try:
            self.slskd["queue"](c["_user"], [{"filename": c["_file"], "size": c["size"]}], None)
        except self.slskd["error"]:
            self.save(before)
            raise

    def stop(self, n, body):
        songs = self.load()
        one = songs.pop(n, None)
        if not one:
            return
        did = self.done().get(n) or {}
        came = one.get("asked") and did.get("asked") == one["asked"]
        if came and did.get("state") in ("checking", "here"):
            raise No(409, "The file is here already. Put it in or throw it away.")
        if came:
            pass                                      # it was put in or thrown away: there is nothing left to stop
        elif one.get("asked"):
            f = self.transfer(one)
            if f and self.slskd["state"](f.get("state")) in ("active", "queued"):
                self.slskd["cancel"](one["get"]["_user"], f)
        elif one["state"] == "searching":
            try:
                self.slskd["call"]("PUT", "/searches/" + one["search"])
            except self.slskd["error"]:
                pass
        self.save(songs)

"""Old plays that Atlas hands over, into Navidrome (ndhistory1).

Atlas has no Navidrome login; Doctor has one. Atlas works out which old listens Navidrome is missing
(server/atlas_plays.py) and writes them to atlas/nd-plays/now.json. Doctor gives each to Navidrome as its own
"scrobble" call with the old date: Navidrome adds one to the song, its album and its artists, writes the history row,
and moves "last played" only forward.

Navidrome would also pass such a play on to ListenBrainz, where it came from. Each client has a switch for that, so
this signs in as a client of its own (CLIENT), turns that client's "scrobble to external services" off, and sends
nothing unless Navidrome says it is off, asked again before every BATCH plays. Joey's players keep theirs. Navidrome
knows a client by its name and its User-Agent together: change either and it makes a new one, switched on.

A batch is never sent twice: Doctor writes down that it has it before the first play goes out, and if anything breaks
off it leaves the rest. Atlas then looks at what is in Navidrome and plans again. What Doctor did is in
library-doctor/nd-plays.json: {id, state: sending | done | stopped, sent, of, error, at}.
"""
import hashlib
import json
import os
import secrets
import threading
import time
import traceback
import urllib.parse
import urllib.request

CLIENT = "atlas-history"
BATCH = 50
TOO_OLD = 900           # half of atlas_plays.LEASE: by the time Atlas plans again, nothing here is still going out


class Stop(Exception):
    pass


class Navidrome:
    def __init__(self, url, user, word):
        self.url, self.user, self.word, self.token = url, user, word, None

    def call(self, path, data=None, method=None, kind="application/json"):
        head = {"Content-Type": kind, "User-Agent": CLIENT, "Accept": "application/json"}
        if self.token:
            head["X-ND-Authorization"] = "Bearer " + self.token
        with urllib.request.urlopen(urllib.request.Request(self.url + path, data=data, method=method, headers=head), timeout=60) as r:
            raw = r.read()
        return json.loads(raw) if raw.strip() else None

    def subsonic(self, name, more=()):
        salt = secrets.token_hex(6)
        q = [("u", self.user), ("t", hashlib.md5((self.word + salt).encode()).hexdigest()), ("s", salt),
             ("v", "1.16.1"), ("c", CLIENT), ("f", "json")] + list(more)
        r = self.call("/rest/" + name, urllib.parse.urlencode(q).encode(), "POST", "application/x-www-form-urlencoded")
        if ((r or {}).get("subsonic-response") or {}).get("status") != "ok":
            raise Stop("Navidrome said no to %s." % name)

    def players(self):
        return [p for p in self.call("/api/player") or [] if p.get("client") == CLIENT]

    def quiet(self):
        """Sign in, and turn this client's passing on off."""
        self.token = self.call("/auth/login", json.dumps({"username": self.user, "password": self.word}).encode(), "POST")["token"]
        self.subsonic("ping")                 # Navidrome makes the client the first time it calls
        for p in self.players():
            if p.get("scrobbleEnabled") is not False:
                self.call("/api/player/" + p["id"], json.dumps(dict(p, scrobbleEnabled=False)).encode(), "PUT")

    def is_quiet(self):
        mine = self.players()
        return len(mine) == 1 and mine[0].get("scrobbleEnabled") is False


def send(nd, rows, go_on, said):
    """Give rows [[id, when], ...] to Navidrome. go_on() is asked before each part, said(n) told after it."""
    nd.quiet()
    for i in range(0, len(rows), BATCH):
        if not go_on():
            raise Stop("Atlas took the rest back.")
        if not nd.is_quiet():
            raise Stop("Navidrome doesn't say this client's scrobbling is off, so nothing more was sent.")
        part = rows[i:i + BATCH]
        nd.subsonic("scrobble", [("id", r[0]) for r in part] + [("time", int(r[1]) * 1000) for r in part] + [("submission", "true")])
        said(i + len(part))


def load(path):
    try:
        with open(path, encoding="utf-8") as f:
            d = json.load(f)
    except (OSError, ValueError):
        return {}
    return d if isinstance(d, dict) else {}


def save(path, d):
    with open(path + ".tmp", "w", encoding="utf-8") as f:
        json.dump(d, f, ensure_ascii=False)
    os.replace(path + ".tmp", path)


def one_pass(nd, want_path, done_path, now=time.time):
    """Send Atlas's batch if it is one Doctor hasn't had. Returns what it wrote down, or None when there was nothing."""
    want, done = load(want_path), load(done_path)
    if done.get("state") == "sending":        # Doctor was restarted in the middle: never send any of it again
        done.update(state="stopped", error="Doctor was restarted while sending.")
        save(done_path, done)
    bid, rows = want.get("id"), want.get("plays") or []
    if not bid or bid == done.get("id") or not rows:
        return None
    until = (want.get("at") or 0) + TOO_OLD
    if now() >= until:
        return None
    done = {"v": 1, "id": bid, "state": "sending", "sent": 0, "of": len(rows), "error": "", "at": int(now())}
    save(done_path, done)

    def said(n):
        done["sent"] = n

    try:
        send(nd, rows, lambda: now() < until and load(want_path).get("id") == bid, said)
        done["state"] = "done"
    except Stop as e:
        done.update(state="stopped", error=str(e))
    except (OSError, ValueError, KeyError, TypeError) as e:
        done.update(state="stopped", error="Couldn't talk to Navidrome (%s)." % e.__class__.__name__)
    done["at"] = int(now())
    save(done_path, done)
    print("old plays: %s, %d of %d sent to Navidrome. %s" % (done["state"], done["sent"], done["of"], done["error"]), flush=True)
    return done


def worker(make, logged_in, want_path, done_path, sleep=time.sleep):
    while True:
        try:
            if logged_in():
                one_pass(make(), want_path, done_path)
        except Exception:
            traceback.print_exc()
        sleep(15)


def start(url, user, word, logged_in, want_path, done_path):
    threading.Thread(target=worker, args=(lambda: Navidrome(url, user, word), logged_in, want_path, done_path), daemon=True).start()

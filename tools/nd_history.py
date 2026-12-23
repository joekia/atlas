#!/usr/bin/env python3
"""Bring old listens into Navidrome for songs that joined the library later, with Navidrome running.

  sudo python3 tools/nd_history.py                  dry run: reads, prints what it would add, writes nothing
  sudo python3 tools/nd_history.py --apply          backs the database up, then adds the plays through Navidrome
  sudo python3 tools/nd_history.py --undo FILE      dry run of taking one run's plays back out (FILE: its record)
  sudo python3 tools/nd_history.py --undo FILE --apply     does it; Navidrome must be stopped for this one

The listens are the ones Atlas keeps (atlas/listens.json, from ListenBrainz), matched to songs with Atlas's own
match.json and server/atlas.py's own title rules, so the two can't drift apart.

Each play goes in as Navidrome's own "scrobble" call with its old date. Navidrome then adds one to the song, its album
and its artists, writes the history row, and moves "last played" only if the date is later. It would also pass the play
on to ListenBrainz, so this signs in as a client of its own (atlas-history), turns that client's "scrobble to external
services" off, and sends nothing unless Navidrome says it is off. Joey's other clients keep theirs.

No overlap. A listen is added only when
  - its song has no play in Navidrome's history within SAME_PLAY seconds of it;
  - no other song has taken it: at any second Navidrome never gets more plays than ListenBrainz has listens (an album
    that brings a second copy of a song doesn't get the first copy's plays again);
  - the song's count stays at or below what ListenBrainz has for it.
So running it again adds nothing. Nothing is lowered, and stars and ratings are never touched.
"""
import argparse
import ast
import bisect
import hashlib
import json
import os
import re
import secrets
import shlex
import sqlite3
import subprocess
import sys
import time
import unicodedata
import urllib.parse
import urllib.request
from collections import Counter, defaultdict

ATLAS = "/mnt/Main/apps/beets/config/beets/atlas"
ND_DB = "/mnt/Main/apps/navidrome/data/navidrome.db"
RECORDS = "/mnt/Main/apps/beets/config/beets/library-doctor/nd-history"
ND_CONTAINER = "ix-navidrome-navidrome-1"
SENDER = "docker exec -i ix-navidrome-doctor-1 /venv/bin/python"    # Doctor has the Navidrome login
START = "import sys,json; d=json.load(sys.stdin); sys.argv.append('--send'); exec(d['code'], {'__name__': '__main__', 'ROWS': d['rows']})"
CLIENT = "atlas-history"
SAME_PLAY = 30
BATCH = 50


def stop(msg):
    print("STOP: " + msg)
    sys.exit(1)


# ---------------------------------------------------------------- what to add

def matching():
    """fold and norm_title, out of server/atlas.py as it stands."""
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "server", "atlas.py")
    with open(path, encoding="utf-8") as f:
        tree = ast.parse(f.read())
    names = ("text", "fold", "title_core", "norm_title")
    ns = {"re": re, "unicodedata": unicodedata}
    exec(compile(ast.Module([n for n in tree.body if isinstance(n, ast.FunctionDef) and n.name in names], []), path, "exec"), ns)
    return ns["fold"], ns["norm_title"]


def listens_by_song(atlas):
    """{Navidrome's id: [when, ...]} of the listens whose song is in the library, and how many aren't."""
    with open(os.path.join(atlas, "listens.json"), encoding="utf-8") as f:
        st = json.load(f)
    with open(os.path.join(atlas, "match.json"), encoding="utf-8") as f:
        m = json.load(f)
    if not st.get("rows") or not m.get("nd"):
        stop("Atlas has no listens, or no song ids in match.json. Let a build finish first.")
    fold, norm_title = matching()
    plays, outside = defaultdict(list), 0
    for ts, artist, title, _release, rec in st["rows"]:
        k = (m["rec"].get(rec) if rec else None) or m["at"].get(fold(artist) + "|" + norm_title(title))
        nd = m["nd"].get(k) if k else None
        if nd:
            plays[nd].append(int(ts))
        else:
            outside += 1
    return st, plays, outside


def opened(db):
    con = sqlite3.connect("file:%s?mode=ro" % urllib.parse.quote(db), uri=True, timeout=30)
    con.execute("begin")          # one moment of the database for all the reads
    return con


def navidrome(db):
    con = opened(db)
    users = [r[0] for r in con.execute("select id from user")]
    if len(users) != 1:
        stop("this expects one Navidrome user and found %d" % len(users))
    media = {r[0]: r[1:] for r in con.execute(
        "select id, album_id, title, artist, album, created_at from media_file where missing = 0")}
    counts = {(t, i): (n or 0, d) for t, i, n, d in con.execute(
        "select item_type, item_id, play_count, play_date from annotation where user_id = ?", users)}
    hist = defaultdict(list)
    for mid, ts in con.execute("select media_file_id, submission_time from scrobbles where user_id = ? "
                               "order by submission_time", users):
        if mid in media:
            hist[mid].append(int(ts))
    con.close()
    return users[0], media, counts, hist


def plan(plays, media, counts, hist):
    """The plays to add, oldest first, as (id, when), and why the others aren't."""
    there, wanted = Counter(), Counter()
    for v in hist.values():
        there.update(v)
    for mid, tss in plays.items():
        if mid in media:
            wanted.update(tss)
    add, why = [], Counter()
    for mid in sorted(plays):
        if mid not in media:
            why["not scanned by Navidrome yet"] += len(plays[mid])
            continue
        have, room = list(hist.get(mid, ())), len(plays[mid]) - counts.get(("media_file", mid), (0, ""))[0]
        for ts in sorted(plays[mid]):
            i = bisect.bisect_left(have, ts - SAME_PLAY)
            if i < len(have) and have[i] <= ts + SAME_PLAY:
                why["already in its history"] += 1
            elif there[ts] >= wanted[ts]:
                why["already counted on another copy of the song"] += 1
            elif room <= 0:
                why["its count is already as high"] += 1
            else:
                add.append((mid, ts))
                bisect.insort(have, ts)
                there[ts] += 1
                room -= 1
    add.sort(key=lambda r: (r[1], r[0]))
    return add, why


# ---------------------------------------------------------------- sending (runs where the Navidrome login is)

def send(rows):
    """Hand [[id, when], ...] to Navidrome. Nothing goes out unless this client's scrobbling is off."""
    url = os.environ.get("ND_URL", "http://127.0.0.1:4533").rstrip("/")
    user, word, tok = os.environ.get("ND_USER", ""), os.environ.get("ND_PASS", ""), None

    def call(path, data=None, method=None, kind="application/json"):
        head = {"Content-Type": kind, "User-Agent": CLIENT, "Accept": "application/json"}
        if tok:
            head["X-ND-Authorization"] = "Bearer " + tok
        elif os.environ.get("ND_TEST_HEADER"):       # the throwaway Navidrome in the tests signs in by header
            head["Remote-User"] = user
        with urllib.request.urlopen(urllib.request.Request(url + path, data=data, method=method, headers=head), timeout=120) as r:
            raw = r.read()
        return json.loads(raw) if raw.strip() else None

    def subsonic(name, more=()):
        salt = secrets.token_hex(6)
        q = [("u", user), ("t", hashlib.md5((word + salt).encode()).hexdigest()), ("s", salt), ("v", "1.16.1"),
             ("c", CLIENT), ("f", "json")] if word else [("u", user), ("v", "1.16.1"), ("c", CLIENT), ("f", "json")]
        r = call("/rest/" + name, urllib.parse.urlencode(q + list(more)).encode(), "POST", "application/x-www-form-urlencoded")
        if r["subsonic-response"].get("status") != "ok":
            raise RuntimeError("Navidrome said no to %s" % name)

    def mine():
        return [p for p in call("/api/player") or [] if p.get("client") == CLIENT]

    if word:
        tok = call("/auth/login", json.dumps({"username": user, "password": word}).encode(), "POST")["token"]
    subsonic("ping")                                  # Navidrome makes the client the first time it calls
    for p in mine():
        if p.get("scrobbleEnabled") is not False:
            call("/api/player/" + p["id"], json.dumps(dict(p, scrobbleEnabled=False)).encode(), "PUT")
    sent = 0
    for i in range(0, len(rows), BATCH):
        now = mine()
        if len(now) != 1 or now[0].get("scrobbleEnabled") is not False:
            print("sent %d" % sent)
            print("STOP: Navidrome doesn't say this client's scrobbling is off, so nothing more was sent.")
            sys.exit(1)
        part = rows[i:i + BATCH]
        subsonic("scrobble", [("id", r[0]) for r in part] + [("time", int(r[1]) * 1000) for r in part] + [("submission", "true")])
        sent += len(part)
    print("sent %d" % sent)


# ---------------------------------------------------------------- apply and undo

def backup(db):
    path = "%s.pre-history-%s" % (db, time.strftime("%Y%m%d-%H%M%S"))
    src, dst = sqlite3.connect("file:%s?mode=ro" % urllib.parse.quote(db), uri=True), sqlite3.connect(path)
    src.backup(dst)
    src.close()
    good = dst.execute("pragma integrity_check").fetchone()[0]
    dst.close()
    own = os.stat(db)
    os.chown(path, own.st_uid, own.st_gid)
    os.chmod(path, 0o660)
    if good != "ok":
        stop("the backup didn't check out (%s). Nothing was added." % good)
    return path


def check(before, after, add):
    """What a run did, read back: every play in, and nothing else lowered or changed."""
    _u, media, c0, h0 = before
    _u, _m, c1, h1 = after
    want, bad = Counter(mid for mid, _ in add), []
    for mid, n in want.items():
        if c1.get(("media_file", mid), (0, ""))[0] < c0.get(("media_file", mid), (0, ""))[0] + n:
            bad.append("count of " + mid)
    rows = {m: Counter(v) for m, v in h1.items()}
    bad += ["history of " + mid for mid, ts in add if rows.get(mid, {}).get(ts, 0) != 1]
    bad += ["%s %s went down" % k for k, (n, d) in c0.items() if c1.get(k, (0, ""))[0] < n or (d or "") > (c1.get(k, (0, ""))[1] or "")]
    return bad


def undo(db, path, really):
    """Take one run's plays back out: its history rows, and as many off each count. "Last played" goes back to what it
    was unless something was played since."""
    with open(path, encoding="utf-8") as f:
        rec = json.load(f)
    if really:
        r = subprocess.run(["docker", "inspect", "-f", "{{.State.Running}}", ND_CONTAINER], capture_output=True, text=True)
        if db == ND_DB and r.stdout.strip() != "false":
            stop("Navidrome is running. Undo writes to its database, so it has to be stopped first.")
        print("Backup: " + backup(db))
    con = sqlite3.connect(db if really else "file:%s?mode=ro" % urllib.parse.quote(db), uri=not really)
    uid, gone = rec["user"], Counter()
    if not really:
        for mid, ts in rec["plays"]:
            gone["rows"] += con.execute("select count(*) from scrobbles where user_id=? and media_file_id=? and submission_time=?", (uid, mid, ts)).fetchone()[0]
        print("Would take out {:,} of {:,} plays. Dry run: nothing was written.".format(gone["rows"], len(rec["plays"])))
        return
    con.execute("begin immediate")
    took = Counter()
    for mid, ts in rec["plays"]:
        n = con.execute("delete from scrobbles where id = (select id from scrobbles where user_id=? and media_file_id=? "
                        "and submission_time=? limit 1)", (uid, mid, ts)).rowcount
        if n:
            for key in rec["touches"][mid]:
                took[tuple(key)] += 1
            gone["rows"] += 1
    for (kind, iid), n in took.items():
        was = rec["was"].get(kind + " " + iid) or [0, None]
        now = rec["now"].get(kind + " " + iid) or [0, None]
        con.execute("update annotation set play_count = max(0, play_count - ?), play_date = case when play_date is ? then ? "
                    "else play_date end where user_id=? and item_type=? and item_id=?", (n, now[1], was[1], uid, kind, iid))
    con.commit()
    con.execute("pragma wal_checkpoint(TRUNCATE)")
    con.close()
    print("Took out {:,} of {:,} plays.".format(gone["rows"], len(rec["plays"])))


def touches(db, ids):
    """{song: [[kind, id], ...]}: what Navidrome counts a play of it on."""
    con, out = opened(db), {}
    for mid, alb, parts in con.execute("select id, album_id, participants from media_file"):
        if mid in ids:
            who = {p["id"] for p in (json.loads(parts or "{}") or {}).get("artist") or [] if p.get("id")}
            out[mid] = [["media_file", mid], ["album", alb]] + [["artist", a] for a in sorted(who)]
    con.close()
    return out


def report(st, plays, outside, before, add, why):
    _u, media, counts, _h = before
    inside = sum(len(v) for v in plays.values())
    print("Listens Atlas has: {:,}, read from ListenBrainz {}".format(inside + outside, time.strftime("%b %d %H:%M", time.localtime(st.get("synced") or 0))))
    print("  of songs in the library: {:,} on {:,} songs; not in the library: {:,}".format(inside, len(plays), outside))
    for k, n in why.most_common():
        print("  {:,} {}".format(n, k))
    songs, albums = Counter(m for m, _ in add), Counter(media[m][0] for m, _ in add)
    names = {v[0]: (v[3], v[2]) for v in media.values()}
    print("To add: {:,} plays on {:,} songs of {:,} albums".format(len(add), len(songs), len(albums)))
    for alb, n in albums.most_common(12):
        print("  {:>6,}  {} ({})".format(n, *names[alb]))
    over = [m for m, n in songs.items() if counts.get(("media_file", m), (0, ""))[0] + n > len(plays[m])]
    print("Songs that would end above ListenBrainz's own count: %d" % len(over))


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--apply", action="store_true")
    ap.add_argument("--undo", metavar="FILE")
    ap.add_argument("--atlas", default=ATLAS)
    ap.add_argument("--db", default=ND_DB)
    ap.add_argument("--records", default=RECORDS)
    ap.add_argument("--sender", default=SENDER, help="for the tests: how to run python beside Navidrome")
    a = ap.parse_args()
    if a.undo:
        return undo(a.db, a.undo, a.apply)
    st, plays, outside = listens_by_song(a.atlas)
    before = navidrome(a.db)
    add, why = plan(plays, *before[1:])
    report(st, plays, outside, before, add, why)
    if not a.apply:
        print("Dry run: nothing was written.")
        return
    if not add:
        print("Nothing to add.")
        return
    saved = backup(a.db)
    print("Backup: " + saved)
    ids = {m for m, _ in add}
    hit = touches(a.db, ids)
    keys = {tuple(k) for v in hit.values() for k in v}
    os.makedirs(a.records, exist_ok=True)
    path = os.path.join(a.records, time.strftime("%Y%m%d-%H%M%S") + ".json")
    rec = {"at": int(time.time()), "user": before[0], "backup": saved, "plays": add, "touches": hit,
           "was": {"%s %s" % k: before[2].get(k, (0, None)) for k in keys}, "now": {}, "done": False}

    def keep():
        with open(path + ".tmp", "w", encoding="utf-8") as f:
            json.dump(rec, f, ensure_ascii=False)
        os.replace(path + ".tmp", path)

    keep()                        # before the first play goes in, so a run that breaks off can be undone too
    print("Record, for the undo: " + path)
    with open(os.path.abspath(__file__), encoding="utf-8") as f:
        source = f.read()
    r = subprocess.run(shlex.split(a.sender) + ["-c", START], input=json.dumps({"code": source, "rows": add}), capture_output=True, text=True)
    print(r.stdout.strip())
    after = navidrome(a.db)
    rec["now"], rec["done"] = {"%s %s" % k: after[2].get(k, (0, None)) for k in keys}, r.returncode == 0
    keep()
    bad = check(before, after, add)
    if r.returncode or bad:
        stop("it didn't all go in (%s; %d things don't check out, first: %s)" % (
            (r.stderr.strip().splitlines() or ["the sender stopped"])[-1][:200] if r.returncode else "sent", len(bad), bad[:1]))
    print("Read back: all {:,} plays are in, and nothing went down.".format(len(add)))


if __name__ == "__main__":
    send(ROWS) if "--send" in sys.argv else main()      # noqa: F821 (START puts ROWS there)

"""Old listens into Navidrome, by themselves (ndhistory1).

Joey adds albums he has listened to for years elsewhere. ListenBrainz knows those plays, Navidrome doesn't. After each
build Atlas works out which are missing (plan) and hands them to Doctor, which has the Navidrome login and gives them
to Navidrome with their old dates (doctor/doctor_plays.py). Then Atlas reads Navidrome's database and checks (settle).
Atlas itself only ever reads that database.

No overlap. A listen is added only when
  - its song has no play in Navidrome's history within SAME_PLAY seconds of it;
  - no other song has taken it: at any second Navidrome never gets more plays than ListenBrainz has listens (an album
    that brings a second copy of a song doesn't get the first copy's plays again);
  - the song's count stays at or below what ListenBrainz has for it.
So any number of runs is safe. Two batches are never on their way at once: a batch is settled when Doctor says it is
through with it, or LEASE seconds later, and Doctor sends nothing from a batch older than half of that.

In atlas/nd-plays/: now.json (the batch for Doctor), state.json, one record per batch (<id>.json, for the undo in
tools/nd_history.py) and the last KEEP copies of Navidrome's database, each from just before a batch.
"""
import bisect
import glob
import json
import os
import re
import sqlite3
import time
import urllib.parse
from collections import Counter, defaultdict
from datetime import datetime

SAME_PLAY = 30
LEASE = 1800
KEEP = 3
DATE = re.compile(r"(\d{4}-\d\d-\d\d)[ T](\d\d:\d\d:\d\d)(?:\.(\d+))?(Z|[+-]\d\d:\d\d)?")


def load(path):
    try:
        with open(path, encoding="utf-8") as f:
            d = json.load(f)
    except (OSError, ValueError):
        return {}
    return d if isinstance(d, dict) else {}


def save(path, d):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path + ".tmp", "w", encoding="utf-8") as f:
        json.dump(d, f, ensure_ascii=False, separators=(",", ":"))
    os.replace(path + ".tmp", path)


# ---------------------------------------------------------------- what to add

def listens_by_song(rows, m, fold, norm_title):
    """{Navidrome's id: [when, ...]} of the listens whose song is in the library, and how many aren't. The matching is
    the one the Stats page uses (build_lib in atlas.py)."""
    plays, outside = defaultdict(list), 0
    for ts, artist, title, _release, rec in rows:
        k = (m["rec"].get(rec) if rec else None) or m["at"].get(fold(artist) + "|" + norm_title(title))
        nd = m["nd"].get(k) if k else None
        if nd:
            plays[nd].append(int(ts))
        else:
            outside += 1
    return plays, outside


def when(v):
    """One of Navidrome's dates in milliseconds, 0 for none. Since 0.66 it keeps them like that. Before, and in our records
    from then, they are text ("2026-12-01 10:00:00.123987654+00:00"), which its update cut to the millisecond. The seconds of a
    play (submission_time) were always a number and stay seconds."""
    if isinstance(v, (int, float)):
        return int(v)
    m = DATE.fullmatch(v or "")
    if not m:
        return 0
    day, clock, part, zone = m.groups()
    whole = datetime.fromisoformat("%sT%s%s" % (day, clock, zone if zone and zone != "Z" else "+00:00"))
    return int(whole.timestamp()) * 1000 + int(((part or "") + "000")[:3])


def opened(db):
    return sqlite3.connect("file:%s?mode=ro" % urllib.parse.quote(db), uri=True, timeout=30)


def navidrome(db):
    """What Navidrome has now, all from one moment: the user's id, the songs that are there, every count and "last
    played", and the history (of missing songs too: until Navidrome forgets one, its plays are taken)."""
    con = opened(db)
    try:
        con.execute("begin")
        users = [r[0] for r in con.execute("select id from user")]
        if len(users) != 1:
            raise ValueError("this expects one Navidrome user and found %d" % len(users))
        media = {r[0]: r[1:] for r in con.execute(
            "select id, album_id, title, artist, album, participants from media_file where missing = 0")}
        counts = {(t, i): (n or 0, d) for t, i, n, d in con.execute(
            "select item_type, item_id, play_count, play_date from annotation where user_id = ?", users)}
        hist = defaultdict(list)
        for mid, ts in con.execute("select media_file_id, submission_time from scrobbles where user_id = ? "
                                   "order by submission_time", users):
            hist[mid].append(int(ts))
    finally:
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


def touches(media, mid):
    """What Navidrome counts a play of a song on: the song, its album, its artists."""
    try:
        who = {p["id"] for p in (json.loads(media[mid][4] or "{}") or {}).get("artist") or [] if p.get("id")}
    except (ValueError, TypeError, AttributeError):
        who = set()
    return [["media_file", mid], ["album", media[mid][0]]] + [["artist", a] for a in sorted(who)]


def backup(db, folder, name):
    """A copy of Navidrome's database, checked, and the older ones cleared away. It holds what the database holds
    (sign-ins among it), so only Atlas's own user may read it."""
    os.makedirs(folder, exist_ok=True)
    path = os.path.join(folder, "navidrome-%s.db" % name)
    os.close(os.open(path, os.O_CREAT | os.O_WRONLY | os.O_TRUNC, 0o600))
    src, dst = opened(db), sqlite3.connect(path)
    try:
        src.backup(dst)
        good = dst.execute("pragma integrity_check").fetchone()[0]
    finally:
        src.close()
        dst.close()
    if good != "ok":
        os.remove(path)
        raise ValueError("the copy of Navidrome's database didn't check out (%s)" % good)
    for old in sorted(glob.glob(os.path.join(folder, "navidrome-*.db")))[:-KEEP]:
        os.remove(old)
    return path


# ---------------------------------------------------------------- one look, every half minute (plays_loop in atlas.py)

def step(folder, done_file, db, listens, on, built, log, now=None):
    """Settle the batch that is out, or plan the next one when there was a build since the last. listens() gives what
    listens_by_song does, or None when Atlas has none."""
    now = int(time.time() if now is None else now)
    state_file = os.path.join(folder, "state.json")
    st = load(state_file)
    if st.get("out"):
        done = load(done_file)
        mine = done.get("id") == st["out"]
        rec = load(os.path.join(folder, st["out"] + ".json"))
        if not (mine and done.get("state") in ("done", "stopped")) and now - (rec.get("at") or 0) < LEASE:
            return
        settle(folder, db, st, rec, done if mine else {}, log, now)
        save(state_file, st)
    due = now >= st["retry"] if st.get("retry") else built > (st.get("built") or 0)      # after a failure: wait first
    if not on or st.get("halted") or not due:
        return
    got = listens()
    if not got:
        return
    uid, media, counts, hist = navidrome(db)
    add, _why = plan(got[0], media, counts, hist)
    if add:
        bid = time.strftime("%Y%m%d-%H%M%S", time.gmtime(now))
        hit = {mid: touches(media, mid) for mid in {m for m, _ in add}}
        saved = backup(db, folder, bid)
        save(os.path.join(folder, bid + ".json"), {
            "id": bid, "at": now, "user": uid, "backup": saved, "plays": add, "touches": hit, "done": False,
            "was": {"%s %s" % tuple(k): counts.get(tuple(k), (0, None)) for v in hit.values() for k in v}, "now": {}})
        st["out"] = bid
    st.update(built=built, looked=now, error="")
    st.pop("retry", None)
    save(state_file, st)
    if add:                       # last: from here on Doctor may send it
        save(os.path.join(folder, "now.json"), {"v": 1, "id": st["out"], "at": now, "plays": add})
        log("old plays: %d for Navidrome, on %d songs, handed to Doctor" % (len(add), len(hit)))


def settle(folder, db, st, rec, done, log, now):
    """Read back what a batch did. Anything that doesn't add up stops the whole thing until Joey switches it on again."""
    _uid, media, counts, hist = navidrome(db)
    rows, into, bad = {}, Counter(), ""
    for mid, ts in rec.get("plays") or []:
        if mid not in media:
            continue              # the song went away since
        if mid not in rows:
            rows[mid] = Counter(hist.get(mid, ()))
        n = rows[mid][ts]
        into[mid] += 1 if n else 0
        if n > 1:
            bad = "a play went in twice"
        elif not n and done.get("state") == "done":
            bad = bad or "a play Doctor sent isn't there"
    for mid, n in into.items():
        was, is_now = rec["was"].get("media_file " + mid) or [0, None], counts.get(("media_file", mid), (0, None))
        if is_now[0] < was[0] + n or when(is_now[1]) < when(was[1]):
            bad = bad or "a count or a last played date is lower than it should be"
    total = sum(into.values())
    if rec.get("id"):
        rec.update(done=total == len(rec["plays"]), now={k: counts.get(tuple(k.split(" ", 1)), (0, None)) for k in rec["was"]})
        save(os.path.join(folder, rec["id"] + ".json"), rec)
    if total:
        songs = [m for m, n in into.items() if n]
        st["last"] = {"at": now, "plays": total, "songs": len(songs), "albums": len({media[m][0] for m in songs}), "record": rec["id"]}
        st["total"] = (st.get("total") or 0) + total
    st["out"], st["error"] = None, "" if done.get("state") == "done" else done.get("error") or "Doctor didn't answer."
    if bad:
        st["halted"] = bad
        log("old plays: STOPPED, %s (record %s)" % (bad, rec.get("id")))
    else:
        if done.get("state") != "done":
            st["retry"] = now + LEASE
        log("old plays: %d of %d are in Navidrome%s" % (total, len(rec.get("plays") or []), ". " + st["error"] if st["error"] else ""))


def switched(folder, on):
    """The switch was pressed. Off takes back what Doctor hasn't sent yet; on also clears a stop."""
    if not on:
        save(os.path.join(folder, "now.json"), {"v": 1, "id": "", "plays": []})
        return
    st = load(os.path.join(folder, "state.json"))
    st.pop("halted", None)
    st.pop("retry", None)
    st["built"] = 0
    save(os.path.join(folder, "state.json"), st)


def view(folder, on):
    st = load(os.path.join(folder, "state.json"))
    return {"on": on, "sending": bool(st.get("out")), "halted": st.get("halted") or "", "error": st.get("error") or "",
            "looked": st.get("looked") or 0, "last": st.get("last"), "total": st.get("total") or 0}

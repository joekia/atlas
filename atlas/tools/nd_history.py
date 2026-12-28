#!/usr/bin/env python3
"""Old listens in Navidrome: what Atlas would add now, and taking a batch back out.

  sudo python3 tools/nd_history.py                       what is missing now; writes nothing
  sudo python3 tools/nd_history.py --undo RECORD         what taking that batch out would do; writes nothing
  sudo python3 tools/nd_history.py --undo RECORD --apply does it. Navidrome must be stopped, and the switch on Atlas's
                                                         History page off (or Atlas would put the plays back)

Atlas adds them by itself after each build (server/atlas_plays.py, doctor/doctor_plays.py). A batch's record is in
atlas/nd-plays/<id>.json; the one from Dec 23, 2026 is in library-doctor/nd-history/. "Last played" goes back to what it
was before the batch, unless something was played since. Stars and ratings are never touched. A record from before
Navidrome 0.66 has its dates as text; they go back as the milliseconds Navidrome keeps now.
"""
import argparse
import ast
import json
import os
import re
import sqlite3
import subprocess
import sys
import time
import unicodedata
from collections import Counter

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "server"))
sys.dont_write_bytecode = True
import atlas_plays  # noqa: E402

ATLAS = "/mnt/Main/apps/beets/config/beets/atlas"
ND_DB = "/mnt/Main/apps/navidrome/data/navidrome.db"
ND_CONTAINER = "ix-navidrome-navidrome-1"


def stop(msg):
    print("STOP: " + msg)
    sys.exit(1)


def matching():
    """fold and norm_title, out of server/atlas.py as it stands (it needs Python 3.12 to load, the NAS has 3.11)."""
    path = os.path.join(ROOT, "server", "atlas.py")
    with open(path, encoding="utf-8") as f:
        tree = ast.parse(f.read())
    names = ("text", "fold", "title_core", "norm_title")
    ns = {"re": re, "unicodedata": unicodedata}
    exec(compile(ast.Module([n for n in tree.body if isinstance(n, ast.FunctionDef) and n.name in names], []), path, "exec"), ns)
    return ns["fold"], ns["norm_title"]


def look(atlas, db):
    st, m = atlas_plays.load(os.path.join(atlas, "listens.json")), atlas_plays.load(os.path.join(atlas, "match.json"))
    if not st.get("rows") or not m.get("nd"):
        stop("Atlas has no listens, or no song ids in match.json. Let a build finish first.")
    plays, outside = atlas_plays.listens_by_song(st["rows"], m, *matching())
    _uid, media, counts, hist = atlas_plays.navidrome(db)
    add, why = atlas_plays.plan(plays, media, counts, hist)
    inside = sum(len(v) for v in plays.values())
    print("Listens Atlas has: {:,}, read from ListenBrainz {}".format(inside + outside, time.strftime("%b %d %H:%M", time.localtime(st.get("synced") or 0))))
    print("  of songs in the library: {:,} on {:,} songs; not in the library: {:,}".format(inside, len(plays), outside))
    for k, n in why.most_common():
        print("  {:,} {}".format(n, k))
    songs, albums = Counter(mid for mid, _ in add), Counter(media[mid][0] for mid, _ in add)
    names = {v[0]: (v[3], v[2]) for v in media.values()}
    print("To add: {:,} plays on {:,} songs of {:,} albums".format(len(add), len(songs), len(albums)))
    for alb, n in albums.most_common(12):
        print("  {:>6,}  {} ({})".format(n, *names[alb]))
    print("Nothing was written.")


def undo(atlas, db, path, really):
    with open(path, encoding="utf-8") as f:
        rec = json.load(f)
    uid = rec["user"]
    if not really:
        con = atlas_plays.opened(db)
        n = sum(1 for mid, ts in rec["plays"] if con.execute(
            "select 1 from scrobbles where user_id=? and media_file_id=? and submission_time=?", (uid, mid, ts)).fetchone())
        con.close()
        print("Would take out {:,} of {:,} plays. Nothing was written.".format(n, len(rec["plays"])))
        return
    if not atlas_plays.load(os.path.join(atlas, "settings.json")).get("plays_off"):
        stop("switch \"Old plays into Navidrome\" off on Atlas's History page first, or Atlas puts them back.")
    if db == ND_DB:
        r = subprocess.run(["docker", "inspect", "-f", "{{.State.Running}}", ND_CONTAINER], capture_output=True, text=True)
        if r.stdout.strip() != "false":
            stop("Navidrome is running. The undo writes to its database, so it has to be stopped first.")
    own = os.stat(db)
    saved = "%s.pre-undo-%s" % (db, time.strftime("%Y%m%d-%H%M%S"))
    src, dst = sqlite3.connect(db), sqlite3.connect(saved)
    src.backup(dst)
    good = dst.execute("pragma integrity_check").fetchone()[0]
    dst.close()
    os.chown(saved, own.st_uid, own.st_gid)
    os.chmod(saved, 0o660)
    if good != "ok":
        stop("the backup didn't check out (%s). Nothing was changed." % good)
    print("Backup: " + saved)
    con, took, n = src, Counter(), 0
    con.execute("begin immediate")
    for mid, ts in rec["plays"]:
        if con.execute("delete from scrobbles where id = (select id from scrobbles where user_id=? and media_file_id=? "
                       "and submission_time=? limit 1)", (uid, mid, ts)).rowcount:
            took.update(tuple(k) for k in rec["touches"][mid])
            n += 1
    for (kind, iid), less in took.items():
        was, then = (rec[x].get(kind + " " + iid) or [0, None] for x in ("was", "now"))
        row = con.execute("select play_date from annotation where user_id=? and item_type=? and item_id=?", (uid, kind, iid)).fetchone()
        last = row[0] if row else None
        if last is not None and atlas_plays.when(last) == atlas_plays.when(then[1]):      # nothing was played since
            last = atlas_plays.when(was[1]) or None if isinstance(last, int) else was[1]
        con.execute("update annotation set play_count = max(0, play_count - ?), play_date = ? "
                    "where user_id=? and item_type=? and item_id=?", (less, last, uid, kind, iid))
    con.commit()
    con.execute("pragma wal_checkpoint(TRUNCATE)")
    con.close()
    for s in ("", "-wal", "-shm"):
        if os.path.exists(db + s):
            os.chown(db + s, own.st_uid, own.st_gid)
    print("Took out {:,} of {:,} plays.".format(n, len(rec["plays"])))


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--undo", metavar="RECORD")
    ap.add_argument("--apply", action="store_true", help="with --undo: do it")
    ap.add_argument("--atlas", default=ATLAS)
    ap.add_argument("--db", default=ND_DB)
    a = ap.parse_args()
    if a.apply and not a.undo:
        stop("--apply is only for --undo. Atlas adds plays by itself.")
    undo(a.atlas, a.db, a.undo, a.apply) if a.undo else look(a.atlas, a.db)


if __name__ == "__main__":
    main()

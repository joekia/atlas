"""Old listens into Navidrome (tools/nd_history.py): no overlap, nothing sent on to ListenBrainz, and the undo.

  python3 tests/test_nd_history.py

A fake Navidrome over HTTP counts plays the way 0.65 does (a scrobble adds one to the song, its album and its artists,
writes a history row, and passes the play on only when that client's switch is on). Standard library only.
"""
import http.server
import json
import os
import sqlite3
import subprocess
import sys
import tempfile
import threading
import urllib.parse

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TOOL = os.path.join(ROOT, "tools", "nd_history.py")
sys.path.insert(0, os.path.join(ROOT, "tools"))
sys.dont_write_bytecode = True
import nd_history as N  # noqa: E402

PASSED, FAILED = [], []


def check(name, cond, detail=""):
    (PASSED if cond else FAILED).append(name)
    print("  %s %s%s" % ("ok  " if cond else "FAIL", name, "" if cond else "  " + str(detail)))


T = 1600000000
print("Which plays to add")
media = {k: (k + "-album", k, "Artist", "Album", "") for k in ("a", "b", "c")}
P = lambda plays, counts=None, hist=None: N.plan(plays, media, {("media_file", k): (n, "") for k, n in (counts or {}).items()}, hist or {})
check("a song without plays gets all its listens, oldest first", P({"a": [T + 500, T]})[0] == [("a", T), ("a", T + 500)])
check("a play already there isn't added again", P({"a": [T, T + 500]}, {"a": 1}, {"a": [T]})[0] == [("a", T + 500)])
check("nor one a few seconds off", P({"a": [T, T + 500]}, {"a": 1}, {"a": [T + 9]})[0] == [("a", T + 500)])
check("two listens within 30 seconds are one play", P({"a": [T, T + 10, T + 500]})[0] == [("a", T), ("a", T + 500)])
add, why = P({"b": [T, T + 500]}, {"a": 1}, {"a": [T]})
check("a second copy of a song doesn't get the first copy's plays", add == [("b", T + 500)] and why["already counted on another copy of the song"] == 1, (add, why))
check("two different songs at the same second both count", P({"a": [T], "b": [T]}, {"a": 1}, {"a": [T]})[0] == [("b", T)])
check("a count never passes ListenBrainz's", len(P({"a": [T, T + 500, T + 1000]}, {"a": 2})[0]) == 1)
check("a song Navidrome hasn't scanned waits", P({"new": [T]})[0] == [])
first = P({"a": [T, T + 500], "b": [T, T + 900]})[0]
hist = {k: sorted(t for m, t in first if m == k) for k in ("a", "b")}
check("a second time adds nothing", P({"a": [T, T + 500], "b": [T, T + 900]}, {k: len(v) for k, v in hist.items()}, hist)[0] == [])
fold, norm = N.matching()
check("the title rules are Atlas's own", fold("Björk & Co.") == "bjorkandco" and norm("Song (2011 Remaster)") == "song")

print("The whole way, against a fake Navidrome")
TMP = tempfile.mkdtemp(prefix="ndhist-test-")
DB = os.path.join(TMP, "navidrome.db")
con = sqlite3.connect(DB)
con.executescript("""
create table user (id text, user_name text);
create table media_file (id text, album_id text, title text, artist text, album text, created_at text, participants text, missing bool);
create table annotation (user_id text, item_id text, item_type text, play_count integer default 0, play_date datetime,
  rating integer default 0, starred bool default 0, unique (user_id, item_id, item_type));
create table scrobbles (id integer primary key, media_file_id text, user_id text, submission_time integer);
insert into user values ('u', 'someone');
""")
who = json.dumps({"artist": [{"id": "ar"}]})
con.executemany("insert into media_file values (?, 'al', ?, 'Artist', 'Album', '', ?, 0)", [("a", "One", who), ("b", "Two", who)])
con.executemany("insert into annotation values ('u', ?, ?, 1, '2026-12-01 10:00:00.123+00:00', ?, ?)",
                [("a", "media_file", 5, 1), ("al", "album", 0, 0), ("ar", "artist", 0, 0)])
con.execute("insert into scrobbles (media_file_id, user_id, submission_time) values ('a', 'u', ?)", (T,))
con.commit()
con.close()
json.dump({"user": "x", "synced": T, "rows": [[T + 900, "Artist", "Two", "", ""], [T + 500, "Artist", "One", "", ""], [T, "Artist", "One", "", ""],
                                              [T, "Someone", "Else", "", ""]]}, open(os.path.join(TMP, "listens.json"), "w"))
json.dump({"rec": {}, "at": {"artist|one": "k1", "artist|two": "k2"}, "nd": {"k1": "a", "k2": "b"}}, open(os.path.join(TMP, "match.json"), "w"))


class Fake(http.server.BaseHTTPRequestHandler):
    players, passed_on, stuck = {}, [], False

    def answer(self, d):
        raw = json.dumps(d).encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

    def do(self):
        body = self.rfile.read(int(self.headers.get("Content-Length") or 0)).decode()
        if self.path == "/auth/login":
            return self.answer({"token": "t"})
        if self.path == "/api/player":
            return self.answer(list(self.players.values()))
        if self.path.startswith("/api/player/"):
            if not Fake.stuck:
                self.players[self.path.rsplit("/", 1)[1]] = json.loads(body)
            return self.answer({})
        q = urllib.parse.parse_qs(body)
        me = self.players.setdefault("p" + q["c"][0], {"id": "p" + q["c"][0], "client": q["c"][0], "scrobbleEnabled": True})
        if self.path == "/rest/scrobble":
            c = sqlite3.connect(DB)
            for sid, ms in zip(q["id"], q["time"]):
                ts = int(ms) // 1000
                when = c.execute("select strftime('%Y-%m-%d %H:%M:%S+00:00', ?, 'unixepoch')", (ts,)).fetchone()[0]
                for kind, iid in (("media_file", sid), ("album", "al"), ("artist", "ar")):
                    c.execute("insert into annotation (user_id, item_id, item_type, play_count, play_date) values ('u', ?, ?, 1, ?) on conflict do "
                              "update set play_count = play_count + 1, play_date = max(ifnull(play_date, ''), excluded.play_date)", (iid, kind, when))
                c.execute("insert into scrobbles (media_file_id, user_id, submission_time) values (?, 'u', ?)", (sid, ts))
                if me["scrobbleEnabled"]:
                    self.passed_on.append(sid)
            c.commit()
            c.close()
        self.answer({"subsonic-response": {"status": "ok"}})

    do_GET = do_POST = do_PUT = do

    def log_message(self, *a):
        pass


srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Fake)
threading.Thread(target=srv.serve_forever, daemon=True).start()
ENV = dict(os.environ, ND_URL="http://127.0.0.1:%d" % srv.server_port, ND_USER="someone", ND_PASS="word")
REC = os.path.join(TMP, "records")


def tool(*args):
    return subprocess.run([sys.executable, TOOL, "--db", DB, "--atlas", TMP, "--records", REC, "--sender", sys.executable] + list(args),
                          env=ENV, capture_output=True, text=True)


def state():
    c = sqlite3.connect(DB)
    r = (sorted(c.execute("select item_type, item_id, play_count, play_date, rating, starred from annotation where play_count > 0")),
         sorted(c.execute("select media_file_id, submission_time from scrobbles")))
    c.close()
    return r


start = state()
r = tool()
check("a dry run writes nothing", "To add: 2 plays" in r.stdout and state() == start and not Fake.players, r.stdout + r.stderr)
Fake.stuck = True
r = tool("--apply")
check("nothing is sent while the switch won't go off", r.returncode == 1 and state() == start and not Fake.passed_on, r.stdout + r.stderr)
Fake.stuck = False
r = tool("--apply")
ann, rows = state()
check("the plays are in, song, album and artist", r.returncode == 0 and [x[:3] for x in ann] == [
    ("album", "al", 3), ("artist", "ar", 3), ("media_file", "a", 2), ("media_file", "b", 1)], r.stdout + r.stderr)
check("with their old dates", rows == [("a", T), ("a", T + 500), ("b", T + 900)], rows)
check("last played, the star and the rating stay", ann[2][3:] == ("2026-12-01 10:00:00.123+00:00", 5, 1), ann)
check("nothing is passed on to ListenBrainz", not Fake.passed_on, Fake.passed_on)
check("the login isn't printed or kept", "word" not in r.stdout + r.stderr + "".join(open(os.path.join(REC, f)).read() for f in os.listdir(REC)))
r = tool("--apply")
check("a second run adds nothing", "Nothing to add." in r.stdout and state() == (ann, rows), r.stdout)
last = os.path.join(REC, max(f for f in os.listdir(REC) if json.load(open(os.path.join(REC, f)))["done"]))
tool("--undo", last)
check("the undo's dry run writes nothing", state() == (ann, rows))
r = tool("--undo", last, "--apply")
check("the undo puts everything back", state() == start, (state(), r.stdout + r.stderr))
srv.shutdown()

print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)

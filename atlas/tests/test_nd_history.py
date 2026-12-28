"""Old listens into Navidrome (server/atlas_plays.py plans and checks, doctor/doctor_plays.py sends, tools/nd_history.py
undoes): no overlap, never the same batch twice, nothing sent on to ListenBrainz, the switch, and the undo.

  python3 tests/test_nd_history.py

A fake Navidrome over HTTP counts plays the way 0.65 does (a scrobble adds one to the song, its album and its artists,
writes a history row, and passes the play on only when that client's switch is on). It keeps "last played" as text, as
Navidrome did up to 0.65, and is then done all over with milliseconds, as since 0.66 (--numbers). tests/navidrome/plays.sh
does it with a real one. Standard library only.
"""
import http.server
import json
import os
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import threading
import urllib.parse

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TOOL = os.path.join(ROOT, "tools", "nd_history.py")
for d in ("tools", "server", "doctor"):
    sys.path.insert(0, os.path.join(ROOT, d))
sys.dont_write_bytecode = True
import atlas_plays as N  # noqa: E402
import doctor_plays as D  # noqa: E402
import nd_history as U  # noqa: E402

PASSED, FAILED = [], []


def check(name, cond, detail=""):
    (PASSED if cond else FAILED).append(name)
    print("  %s %s%s" % ("ok  " if cond else "FAIL", name, "" if cond else "  " + str(detail)))


T = 1600000000
NUMBERS = "--numbers" in sys.argv
LAST = 1796119200123 if NUMBERS else "2026-12-01 10:00:00.123+00:00"      # the same moment

print("Navidrome's dates")
check("text and milliseconds are the same moment, cut to the millisecond",
      [N.when(v) for v in (1796119200123, "2026-12-01 10:00:00.123+00:00", "2026-12-01 10:00:00.123987654+00:00", "2026-12-01T10:00:00.123Z",
                           "2026-12-01 05:00:00.123-05:00")] == [1796119200123] * 5)
check("so are dates without a fraction, or with a short one", [N.when(v) for v in ("2026-12-01 10:00:00+00:00", "2026-12-01 10:00:00.5+00:00")] == [1796119200000, 1796119200500])
check("no date, or none that can be read, is 0", [N.when(v) for v in (None, "", "yesterday")] == [0, 0, 0])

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
check("a play on a copy that is only missing for now still counts", P({"a": [T]}, {}, {"gone": [T]})[0] == [])
fold, norm = U.matching()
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
con.executemany("insert into annotation values ('u', ?, ?, 1, ?, ?, ?)",
                [("a", "media_file", LAST, 5, 1), ("al", "album", LAST, 0, 0), ("ar", "artist", LAST, 0, 0)])
con.execute("insert into scrobbles (media_file_id, user_id, submission_time) values ('a', 'u', ?)", (T,))
con.commit()
con.close()
json.dump({"user": "x", "synced": T, "rows": [[T + 900, "Artist", "Two", "", ""], [T + 500, "Artist", "One", "", ""], [T, "Artist", "One", "", ""],
                                              [T, "Someone", "Else", "", ""]]}, open(os.path.join(TMP, "listens.json"), "w"))
json.dump({"rec": {}, "at": {"artist|one": "k1", "artist|two": "k2"}, "nd": {"k1": "a", "k2": "b"}}, open(os.path.join(TMP, "match.json"), "w"))


class Fake(http.server.BaseHTTPRequestHandler):
    players, passed_on, stuck, down_after, numbers = {}, [], False, None, NUMBERS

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
        if self.path == "/rest/scrobble" and Fake.down_after == 0:
            return self.send_error(500)
        if self.path == "/rest/scrobble":
            Fake.down_after = Fake.down_after and Fake.down_after - 1
            c = sqlite3.connect(DB)
            for sid, ms in zip(q["id"], q["time"]):
                ts = int(ms) // 1000
                when = ts * 1000 if Fake.numbers else c.execute("select strftime('%Y-%m-%d %H:%M:%S+00:00', ?, 'unixepoch')", (ts,)).fetchone()[0]
                for kind, iid in (("media_file", sid), ("album", "al"), ("artist", "ar")):
                    c.execute("insert into annotation (user_id, item_id, item_type, play_count, play_date) values ('u', ?, ?, 1, ?) on conflict do "
                              "update set play_count = play_count + 1, play_date = max(ifnull(play_date, excluded.play_date), excluded.play_date)", (iid, kind, when))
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
DIR, DONE = os.path.join(TMP, "nd-plays"), os.path.join(TMP, "doctor.json")
LOG, CLOCK = [], [2000000000]
D.BATCH = 1


def atlas(on=True, built=1):
    """One look by Atlas."""
    CLOCK[0] += 1
    m, st = N.load(os.path.join(TMP, "match.json")), N.load(os.path.join(TMP, "listens.json"))
    N.step(DIR, DONE, DB, lambda: N.listens_by_song(st["rows"], m, fold, norm), on, built, LOG.append, now=CLOCK[0])
    return N.view(DIR, on)


def doctor():
    CLOCK[0] += 1
    return D.one_pass(D.Navidrome("http://127.0.0.1:%d" % srv.server_port, "someone", "word"), os.path.join(DIR, "now.json"), DONE, now=lambda: CLOCK[0])


def tool(*args):
    return subprocess.run([sys.executable, TOOL, "--db", DB, "--atlas", TMP] + list(args), capture_output=True, text=True)


def state():
    c = sqlite3.connect(DB)
    r = (sorted(c.execute("select item_type, item_id, play_count, play_date, rating, starred from annotation where play_count > 0")),
         sorted(c.execute("select media_file_id, submission_time from scrobbles")))
    c.close()
    return r


start = state()
r = tool()
check("the tool's look writes nothing", "To add: 2 plays" in r.stdout and state() == start and not Fake.players, r.stdout + r.stderr)
atlas(on=False)
check("switched off, nothing is planned", not os.path.exists(os.path.join(DIR, "now.json")))
v = atlas()
check("after a build Atlas hands over what is missing", v["sending"] and len(N.load(os.path.join(DIR, "now.json"))["plays"]) == 2, v)
one = N.load(os.path.join(DIR, "now.json"))["id"]
check("with a copy of the database first, for Atlas's own user only", os.stat(os.path.join(DIR, "navidrome-%s.db" % one)).st_mode & 0o777 == 0o600)
atlas(built=2)
check("another build doesn't plan while a batch is out", N.load(os.path.join(DIR, "now.json"))["id"] == one)
Fake.stuck = True
d = doctor()
check("Doctor sends nothing while the switch won't go off", d["state"] == "stopped" and state() == start and not Fake.passed_on, d)
v = atlas(built=2)
check("Atlas says so and tries again later", "scrobbling is off" in v["error"] and not v["sending"] and not v["halted"], v)
Fake.stuck = False

CLOCK[0] += N.LEASE
atlas(built=2)
Fake.down_after = 1
d = doctor()
check("Navidrome going away in the middle stops the batch", d["state"] == "stopped" and d["sent"] == 1 and len(state()[1]) == 2, d)
check("and Doctor doesn't pick it up again", doctor() is None and len(state()[1]) == 2)
Fake.down_after = None
v = atlas(built=2)
check("Atlas counts what did go in", v["last"]["plays"] == 1 and not v["halted"], (v, LOG))
first = N.load(os.path.join(DIR, "state.json"))["last"]["record"]
CLOCK[0] += N.LEASE
atlas(built=2)
check("the next batch is only the rest", len(N.load(os.path.join(DIR, "now.json"))["plays"]) == 1)
d = doctor()
v = atlas(built=2)
ann, rows = state()
check("the plays are in, song, album and artist", d["state"] == "done" and [x[:3] for x in ann] == [
    ("album", "al", 3), ("artist", "ar", 3), ("media_file", "a", 2), ("media_file", "b", 1)], (d, ann))
check("with their old dates", rows == [("a", T), ("a", T + 500), ("b", T + 900)], rows)
check("last played, the star and the rating stay", ann[2][3:] == (LAST, 5, 1), ann)
check("nothing is passed on to ListenBrainz", not Fake.passed_on, Fake.passed_on)
check("read back, and it adds up", not v["halted"] and not v["error"] and v["total"] == 2, v)
second = v["last"]["record"]
atlas(built=3)
check("the next build finds nothing to add", not atlas(built=3)["sending"] and doctor() is None and state() == (ann, rows))
check("the login is nowhere in the files", "word" not in open(DONE).read() + "".join(open(os.path.join(DIR, f)).read() for f in os.listdir(DIR) if f.endswith(".json")))

print("When something is off")
N.save(DONE, {"id": "x", "state": "sending", "sent": 1, "of": 9})
N.save(os.path.join(DIR, "now.json"), {"id": "x", "at": CLOCK[0], "plays": [["a", T + 7000]]})
doctor()
check("Doctor restarted in the middle: that batch is left", N.load(DONE)["state"] == "stopped" and state() == (ann, rows))
N.save(os.path.join(DIR, "now.json"), {"id": "y", "at": CLOCK[0] - D.TOO_OLD, "plays": [["a", T + 7000]]})
check("an old batch isn't sent", doctor() is None and state() == (ann, rows))
check("by then Atlas hasn't planned again yet", D.TOO_OLD + 120 < N.LEASE)
N.save(os.path.join(DIR, "now.json"), {"id": "z", "at": CLOCK[0], "plays": [["a", T + 7000]]})
N.switched(DIR, False)
check("switching off takes back what wasn't sent", doctor() is None and state() == (ann, rows))
con = sqlite3.connect(DB)
con.execute("insert into scrobbles (media_file_id, user_id, submission_time) values ('b', 'u', ?)", (T + 900,))
con.commit()
st = dict(N.load(os.path.join(DIR, "state.json")), out=second)
N.save(os.path.join(DIR, "state.json"), st)
N.save(DONE, {"id": second, "state": "done"})
v = atlas(built=3)
check("a play that is there twice stops everything", v["halted"] == "a play went in twice", v)
json.dump({"user": "x", "synced": T, "rows": [[T + 9000, "Artist", "Two", "", ""]] * 1 + N.load(os.path.join(TMP, "listens.json"))["rows"]}, open(os.path.join(TMP, "listens.json"), "w"))
check("and it stays stopped over the next builds", not atlas(built=9)["sending"])
con.execute("delete from scrobbles where id = (select max(id) from scrobbles)")
con.commit()
con.close()
N.switched(DIR, True)
check("until it is switched on again", atlas(built=9)["sending"])
N.switched(DIR, False)

print("The undo")
rec = lambda i: os.path.join(DIR, i + ".json")
r = tool("--undo", rec(second), "--apply")
check("refuses while the switch is on", r.returncode == 1 and state() == (ann, rows), r.stdout + r.stderr)
json.dump({"plays_off": True}, open(os.path.join(TMP, "settings.json"), "w"))
tool("--undo", rec(second))
check("its look writes nothing", state() == (ann, rows))
r = tool("--undo", rec(second), "--apply")
r2 = tool("--undo", rec(first), "--apply")
check("puts everything back", state() == start, (state(), start, r.stdout + r.stderr + r2.stdout + r2.stderr))

if not NUMBERS:
    print("Navidrome is updated to 0.66 while a batch is out")
    os.remove(os.path.join(TMP, "settings.json"))
    shutil.rmtree(DIR)                            # nothing left of the batches above
    os.remove(DONE)
    v = atlas(built=20)
    check("a batch is handed over, with the dates as text", v["sending"], v)
    con = sqlite3.connect(DB)
    con.create_function("cut", 1, lambda v: None if v is None else {LAST: 1796119200123}[v])
    con.execute("update annotation set play_date = cut(play_date)")
    con.commit()
    con.close()
    Fake.numbers, updated = True, state()
    d = doctor()
    v = atlas(built=20)
    check("it is read back all the same", d["state"] == "done" and not v["halted"] and not v["error"] and not v["sending"], (d, v))
    third = v["last"]["record"]
    kept = N.load(rec(third))
    check("its record has both kinds", kept["done"] and kept["was"]["media_file a"][1] == LAST and kept["now"]["media_file a"][1] == 1796119200123, kept)
    json.dump({"plays_off": True}, open(os.path.join(TMP, "settings.json"), "w"))
    after = state()
    tool("--undo", rec(third), "--apply")
    check("the undo puts back milliseconds, never text", state() == updated, (state(), updated))
    con = sqlite3.connect(DB)                     # once more, as if it had been read back before the update
    con.execute("delete from annotation")
    con.executemany("insert into annotation values ('u', ?, ?, ?, ?, ?, ?)", [(i, kind, n, date, r, s) for kind, i, n, date, r, s in after[0]])
    con.execute("delete from scrobbles")
    con.executemany("insert into scrobbles (media_file_id, user_id, submission_time) values (?, 'u', ?)", after[1])
    con.commit()
    con.close()
    for k in ("media_file a", "album al", "artist ar"):
        kept["now"][k][1] = "2026-12-01 10:00:00.123456789+00:00"
        kept["was"][k][1] = "2026-11-30 10:00:00.999999999+00:00"
    N.save(rec(third), kept)
    tool("--undo", rec(third), "--apply")
    check("also from a record that is all text", [x[3] for x in state()[0]] == [1796032800999] * 3, state())

for i in range(5):
    N.backup(DB, DIR, "2099%d" % i)
check("only the last few copies are kept", len([f for f in os.listdir(DIR) if f.endswith(".db")]) == N.KEEP)
srv.shutdown()

if not NUMBERS:
    print("\nAll of it again, with milliseconds as since Navidrome 0.66")
    again = subprocess.run([sys.executable, os.path.abspath(__file__), "--numbers"], capture_output=True, text=True)
    print("\n".join(x for x in (again.stdout + again.stderr).splitlines() if not x.startswith("  ok")))
    check("it passes with those too", again.returncode == 0)
print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)

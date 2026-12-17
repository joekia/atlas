"""Each song's musical key (songkey1): Atlas's own copy of what AudioMuse worked out (server/atlas.py: songkey_tag,
songkeys_merge, songkeys_build, GET /api/songkeys), the rules of the fill-in that writes it into the song files
(doctor/atlas_beets.py), and the "It's fine" marks Doctor carries over afterwards (doctor/doctor_inbox.py).

  python3 tests/test_songkeys.py

"key" here is always the key a song is in, never an API key. A stand-in for psycopg answers as AudioMuse's Postgres
did in December 2026 (score.key is one of twelve names with sharps, score.scale is major or minor). The writing of
the tag itself needs real beets and is tested in tests/beets/songkeys.sh. Standard library only.
"""
import gzip
import http.client
import importlib.util
import json
import os
import re
import shutil
import sqlite3
import sys
import tempfile
import threading
import unicodedata

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "tests"))
from pyextract import lift  # noqa: E402

TMP = tempfile.mkdtemp(prefix="atlas-songkeys-test-")
HOME = os.path.join(TMP, "atlas")
os.makedirs(os.path.join(HOME, "app6"))
os.environ.update(ATLAS_HOME=HOME, ATLAS_DOCTOR_DIR=os.path.join(TMP, "doctor"), ATLAS_TMP=os.path.join(TMP, "tmp"),
                  ATLAS_ND_DB=os.path.join(TMP, "navidrome.db"), ATLAS_MUSIC_ROOT="/music/library")
spec = importlib.util.spec_from_file_location("atlas", os.path.join(ROOT, "server", "atlas.py"))
atlas = importlib.util.module_from_spec(spec)
try:
    spec.loader.exec_module(atlas)
except SyntaxError as e:
    print("  skipped: server/atlas.py needs a newer Python than %d.%d (%s)" % (sys.version_info[0], sys.version_info[1], e))
    sys.exit(0)
LOG = []
atlas.log = lambda *a: LOG.append(" ".join(str(x) for x in a))

PASSED, FAILED = [], []


def check(name, cond, detail=""):
    (PASSED if cond else FAILED).append(name)
    print("  %s %s%s" % ("ok  " if cond else "FAIL", name, "" if cond else "  " + str(detail)))


ROOTS = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]
ALL24 = {r + m for r in ROOTS for m in ("", "m")}

print("The short name of a key")
tag = atlas.songkey_tag
check("all 24 keys AudioMuse can name come out as 24 different short names",
      {tag(r, s) for r in ROOTS for s in ("major", "minor")} == ALL24)
check("minor ends in m, major in nothing, sharps stay",
      (tag("E", "minor"), tag("F#", "major"), tag("A#", "minor"), tag("C", "major")) == ("Em", "F#", "A#m", "C"))
check("a flat is written as its sharp, and capitals and spaces don't matter",
      (tag("Bb", "minor"), tag("eb", "Major"), tag(" Db ", " MINOR "), tag("f#", "minor")) == ("A#m", "D#", "C#m", "F#m"))
check("anything else is no key at all, never a guess",
      [tag(k, s) for k, s in (("", "minor"), (None, None), ("H", "minor"), ("E", ""), ("E", "dorian"), ("8A", "minor"),
                              ("E minor", "minor"), ("Em", "minor"), ("C##", "major"), ("Cb", "major"), ("E#", "major"))]
      == [None] * 11)


def song(n, path, nd="", mbt="", own="", own_src=""):
    return {"key": "t%d" % n, "path": "/music/library/" + path, "nd": nd, "mbtrk": mbt, "own": own, "own_src": own_src}


def tracks_of(*songs):
    return {s["key"]: s for s in songs}


print("What Atlas keeps")
merge = atlas.songkeys_merge
T = tracks_of(song(1, "A/1.flac", "nd1", "m1"), song(2, "A/2.flac", "nd2", "m2"), song(3, "B/1.flac", "nd3", "m3"),
              song(4, "B/2.flac", "", "m4"), song(5, "C/1.flac", "nd5", "m5", own="Gm"))
AM = {"nd1": ("E", "minor"), "nd2": ("F#", "major"), "nd3": ("A#", "minor"), "ndgone": ("C", "major"), "nd5": ("D", "major")}
first = merge({}, AM, T, 1000)
check("every song AudioMuse has a key for gets a row, under its song number",
      sorted(first) == ["t1", "t2", "t3", "t5"] and [first[k]["tag"] for k in ("t1", "t2", "t3", "t5")] == ["Em", "F#", "A#m", "D"], first)
check("a row says the file, Navidrome's id, the release track, the key as AudioMuse gave it, where from and since when",
      first["t1"] == {"path": "A/1.flac", "nd": "nd1", "mbt": "m1", "key": "E", "scale": "minor", "tag": "Em",
                      "src": "audiomuse", "at": 1000, "own": "", "own_src": ""}, first["t1"])
check("a song with no Navidrome id and no key of its own has no row; AudioMuse's rows for songs not here are ignored",
      "t4" not in first and all(r["nd"] != "ndgone" for r in first.values()))
check("a song's own tag is kept beside the worked-out key, and says it is the file's",
      (first["t5"]["own"], first["t5"]["own_src"], first["t5"]["tag"]) == ("Gm", "file", "D"), first["t5"])
again = merge(first, AM, T, 2000)
check("nothing changed: the same rows, with the day each key was first taken", again == first)
down = merge(first, None, T, 3000)
check("AudioMuse can't be asked: every key is kept", down == first)
empty = merge(first, {}, T, 3000)
check("AudioMuse answers with nothing (a rebuilt table): every key is kept", empty == first)
fewer = merge(first, {"nd1": ("E", "minor")}, T, 3000)
check("AudioMuse lost track of some songs: they keep theirs", fewer == first)
changed = merge(first, dict(AM, nd1=("G", "major")), T, 4000)
check("AudioMuse says another key now: that one, from today", (changed["t1"]["tag"], changed["t1"]["key"], changed["t1"]["scale"], changed["t1"]["at"]) == ("G", "G", "major", 4000)
      and changed["t2"] == first["t2"], changed["t1"])
odd = merge(first, dict(AM, nd1=("H", "minor"), nd2=("F#", "lydian")), T, 4000)
check("a key AudioMuse spells in a way Atlas doesn't know never replaces a good one", odd == first)
gone = merge(first, AM, tracks_of(T["t1"], T["t5"]), 5000)
check("songs that left the library drop out", sorted(gone) == ["t1", "t5"])
reused = merge(first, None, tracks_of(song(1, "A/1.flac", "nd1", "m1"), song(2, "Z/new.flac", "nd9", "m9")), 5000)
check("beets hands a removed song's number to a new song: it does not inherit the old key", sorted(reused) == ["t1"], reused)
renum = merge(first, None, tracks_of(song(7, "A/2.flac", "nd2", "m2")), 5000)
check("the same file under a new number keeps its key", renum == {"t7": first["t2"]}, renum)
moved = merge(first, None, tracks_of(song(3, "B (Deluxe)/1.flac", "nd3x", "m3")), 5000)
check("a file that moved is found again by its release track, and its row has the new path",
      moved["t3"]["tag"] == "A#m" and moved["t3"]["path"] == "B (Deluxe)/1.flac" and moved["t3"]["at"] == 1000, moved)
twin = merge(first, None, tracks_of(song(3, "B2/1.flac", "x", "m3"), song(8, "B3/1.flac", "y", "m3")), 5000)
check("but never when two songs here share that release track", twin == {}, twin)
shared = dict(first, t9=dict(first["t3"], path="Other/1.flac"))
twin2 = merge(shared, None, tracks_of(song(3, "B (Deluxe)/1.flac", "nd3x", "m3")), 5000)
check("and never when two kept rows share it", twin2 == {}, twin2)
written = merge(first, AM, tracks_of(song(1, "A/1.flac", "nd1", "m1", own="Em", own_src="audiomuse")), 6000)
check("once Doctor wrote the key into the file, the row says the tag is there and that it came from AudioMuse",
      (written["t1"]["own"], written["t1"]["own_src"], written["t1"]["at"]) == ("Em", "audiomuse", 1000), written)
onlyown = merge({}, None, tracks_of(song(6, "D/1.flac", "nd6", "m6", own="  Cm  ")), 7000)
check("a song with only a tag of its own has a row too, with no worked-out key",
      onlyown == {"t6": {"path": "D/1.flac", "nd": "nd6", "mbt": "m6", "key": "", "scale": "", "tag": "", "src": "", "at": 0,
                         "own": "Cm", "own_src": "file"}}, onlyown)
nfd = merge({}, {"n": ("C", "major")}, tracks_of(song(1, unicodedata.normalize("NFD", "Björk/é.flac"), "n")), 1)
check("paths are kept in one spelling of accents (NFC), as the rest of Atlas has them",
      nfd["t1"]["path"] == unicodedata.normalize("NFC", "Björk/é.flac"))

print("The file")
check("no file yet: nothing kept, and that is not an error", atlas.load_songkeys() == {})


class FakePg:
    """psycopg, as much of it as Atlas uses."""
    rows, fail, asked = [], None, []

    @classmethod
    def connect(cls, **kw):
        if cls.fail:
            raise cls.fail
        return cls()

    def __enter__(self):
        return self

    def __exit__(self, *a):
        return False

    def execute(self, sql, *a):
        FakePg.asked.append(sql)
        return self

    def fetchall(self):
        return list(FakePg.rows)


sys.modules["psycopg"] = FakePg
check("with no password file AudioMuse is not asked, and that reads as 'couldn't ask', not as 'nothing there'",
      atlas.read_audiomuse_songkeys() is None and not FakePg.asked)
open(atlas.PG_PASS_FILE, "w").write("not-a-real-password\n")
FakePg.rows = [("nd1", "E", "minor"), ("nd2", "F#", "major"), ("nd3", "A#", "minor"), (None, "C", "major"), ("nd5", "D", "major")]
got = atlas.read_audiomuse_songkeys()
check("AudioMuse's rows come back under Navidrome's song ids", got == {k: v for k, v in AM.items() if k != "ndgone"}, got)
check("the question names the two tables and puts key in quotes (a reserved word in Postgres), and asks for nothing else",
      len(FakePg.asked) == 1 and 's."key"' in FakePg.asked[0] and "track_server_map" in FakePg.asked[0] and "score" in FakePg.asked[0]
      and "embedding" not in FakePg.asked[0] and "mood" not in FakePg.asked[0], FakePg.asked)
check("the password is never logged", not any("not-a-real-password" in line for line in LOG))
rows = atlas.songkeys_build(T, now=1000)
on_disk = json.load(open(atlas.SONGKEYS_FILE, encoding="utf-8"))
check("a build writes songkeys.json: a version, a time, the rows", on_disk == {"v": 1, "at": 1000, "songs": first} and rows == first, on_disk)
check("and it reads back", atlas.load_songkeys() == first)
mt = os.path.getmtime(atlas.SONGKEYS_FILE)
os.utime(atlas.SONGKEYS_FILE, (mt - 100, mt - 100))
atlas.songkeys_build(T, now=2000)
check("a build that changes no key does not touch the file", os.path.getmtime(atlas.SONGKEYS_FILE) == mt - 100)
FakePg.fail = OSError("connection refused\nsecond line")
atlas.songkeys_build(T, now=3000)
check("AudioMuse down: the file stays as it was", os.path.getmtime(atlas.SONGKEYS_FILE) == mt - 100 and atlas.load_songkeys() == first)
check("and the log says so in one line", any("AudioMuse not reachable: connection refused" in line and "second line" not in line for line in LOG), LOG[-3:])
FakePg.fail = None
check("a build with no songs at all leaves the file alone", atlas.songkeys_build({}, now=4000) is None and atlas.load_songkeys() == first)
good = open(atlas.SONGKEYS_FILE, "rb").read()
for bad in (b"{\"v\":1,\"songs\":", b"[]", b"{\"v\":1,\"songs\":[1]}", b"{\"v\":1,\"songs\":{\"t1\":3}}"):
    open(atlas.SONGKEYS_FILE, "wb").write(bad)
    try:
        atlas.load_songkeys()
        raised = False
    except OSError:
        raised = True
    out = atlas.songkeys_build(T, now=5000)
    check("a damaged file (%s) is left alone, not started again from nothing" % bad.decode()[:18],
          raised and out is None and open(atlas.SONGKEYS_FILE, "rb").read() == bad, out)
open(atlas.SONGKEYS_FILE, "wb").write(good)
FakePg.rows = FakePg.rows[:1]
atlas.songkeys_build(tracks_of(T["t1"], T["t2"]), now=6000)
check("a song left the library: the file is written again without it, and the songs AudioMuse lost keep theirs",
      atlas.load_songkeys() == {"t1": first["t1"], "t2": first["t2"]} and json.load(open(atlas.SONGKEYS_FILE))["at"] == 6000)
open(atlas.SONGKEYS_FILE, "wb").write(good)

print("Navidrome's reading of a key tag")
val = atlas.nd_tag_value
check("the first value of the key tag, as Navidrome 0.65 keeps tags",
      val('{"genre":[{"id":"g","value":"Rock"}],"key":[{"id":"k","value":" Em "}]}', "key") == "Em")
check("no key tag, an empty one, or something that isn't Navidrome's shape is no key",
      [val(v, "key") for v in ('{"genre":[]}', '{"key":[]}', '{"key":null}', "", None, "not json", '["key"]', '{"key":"Em"}')] == [""] * 8)
con = sqlite3.connect(os.environ["ATLAS_ND_DB"])
con.execute("create table media_file (id text, path text, album_id text, mbz_recording_id text, missing int, tags text)")
con.executemany("insert into media_file values (?,?,?,?,?,?)", [
    ("nd1", "A/1.flac", "al1", "", 0, '{"key":[{"id":"k","value":"Am"}]}'),
    ("nd2", "A/2.flac", "al1", "", 0, '{"genre":[{"id":"g","value":"keyboard \\"key\\" music"}]}'),
    ("nd3", "B/1.flac", "al2", "", 1, '{"key":[{"id":"k","value":"Dm"}]}'),
    ("nd4", "B/2.flac", "al2", "", 0, None)])
con.execute("create table annotation (item_id text, item_type text, play_count int, play_date text)")
con.commit()
con.close()
nd = atlas.read_navidrome()
check("Atlas reads the key tags Navidrome has, not those of files that are gone, and still reads every song",
      nd["ok"] and nd["keys"] == {"nd1": "Am"} and sorted(nd["media"]) == ["nd1", "nd2", "nd4"], nd)

src_of = atlas.own_key_source
check("a tag is AudioMuse's only while it is still the key Doctor wrote: one corrected by hand is the file's own",
      [src_of(i) for i in ({"initial_key": "Em", "atlas_key_source": "audiomuse", "atlas_key_written": "Em"},
                           {"initial_key": "Gm", "atlas_key_source": "audiomuse", "atlas_key_written": "Em"},
                           {"initial_key": "Em"}, {"atlas_key_source": "audiomuse"})] == ["audiomuse", "", "", ""])
asrc = open(os.path.join(ROOT, "server", "atlas.py"), encoding="utf-8").read()
b = asrc[asrc.index("def _build("):asrc.index("class Handler(")]
check("a build feeds the keys and writes them, and only when Navidrome was read",
      all(x in b for x in ('"own": text(it.get("initial_key")), "own_src": own_key_source(it)', 'if not t["own"] and nd["keys"].get(ndid):'))
      and 'if nd["ok"] and nd_to_track:\n            songkeys_build(tracks)' in b)

print("GET /api/songkeys")
srv = atlas.ThreadingHTTPServer(("127.0.0.1", 0), atlas.Handler)
threading.Thread(target=srv.serve_forever, daemon=True).start()
port = srv.server_address[1]


def get(path, headers=None, method="GET"):
    c = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
    c.request(method, path, headers=headers or {})
    r = c.getresponse()
    return r.status, dict((k.lower(), v) for k, v in r.getheaders()), r.read()


code, h, body = get("/atlas/api/songkeys")
d = json.loads(body)
check("the rows under song numbers, each with the key to go by", code == 200 and d["v"] == 1 and d["at"] == 1000 and d["by"] == "t"
      and sorted(d["songs"]) == ["t1", "t2", "t3", "t5"] and d["songs"]["t1"] == dict(first["t1"], use="Em"), d)
check("a song's own tag is the one to go by when it has one", d["songs"]["t5"]["use"] == "Gm" and d["songs"]["t5"]["tag"] == "D")
code, h, body = get("/atlas/api/songkeys?by=nd")
d = json.loads(body)
check("?by=nd: the same rows under Navidrome's song ids, each saying its song", code == 200 and d["by"] == "nd"
      and sorted(d["songs"]) == ["nd1", "nd2", "nd3", "nd5"] and d["songs"]["nd3"] == dict(first["t3"], use="A#m", t="t3"), d)
code, h, body = get("/atlas/api/songkeys", {"Accept-Encoding": "gzip"})
check("gzipped when asked", code == 200 and h.get("content-encoding") == "gzip" and json.loads(gzip.decompress(body))["by"] == "t")
code2, h2, body2 = get("/atlas/api/songkeys", {"Accept-Encoding": "gzip", "If-None-Match": h["etag"]})
check("the same ETag back: 304, nothing sent", code2 == 304 and body2 == b"", (code2, h2))
code3, _, _ = get("/atlas/api/songkeys?by=nd", {"Accept-Encoding": "gzip", "If-None-Match": h["etag"]})
check("the plain answer's ETag is not good for ?by=nd", code3 == 200, code3)
code, h, body = get("/atlas/api/songkeys", method="HEAD")
check("HEAD answers", code == 200 and int(h["content-length"]) > 0)
code, h, body = get("/atlas/songkeys.json")
check("the file itself is not served", code == 404, code)
for method in ("POST", "PUT", "DELETE"):
    code, h, body = get("/atlas/api/songkeys", {"Content-Length": "0"}, method)
    check("%s changes nothing: only GET reads the keys" % method, code >= 400 and atlas.load_songkeys() == first, code)
os.remove(atlas.SONGKEYS_FILE)
code, h, body = get("/atlas/api/songkeys?by=nd")
check("before the first build: an empty answer that says so, not an error", code == 200 and json.loads(body) == {"v": 1, "at": 0, "none": True, "by": "nd", "songs": {}}, body)
open(atlas.SONGKEYS_FILE, "w").write("{")
code, h, body = get("/atlas/api/songkeys")
check("a damaged file: the same empty answer", code == 200 and json.loads(body)["none"] is True and json.loads(body)["songs"] == {}, body)
srv.shutdown()

print("The fill-in's rules (doctor/atlas_beets.py)")
helper = os.path.join(ROOT, "doctor", "atlas_beets.py")
src = open(helper, encoding="utf-8").read()
ns = {"json": json, "os": os}
exec(re.search(r"^KEY_TAGS = .*$", src, re.M).group(0), ns)
exec(re.search(r"^KEY_NAMES = .*$", src, re.M).group(0), ns)
lift(helper, ["read_songkeys", "key_tag_names"], ns)
check("the helper writes only the 24 short names Atlas makes", ns["KEY_TAGS"] == ALL24 == {tag(r, s) for r in ROOTS for s in ("major", "minor")})
names = ns["key_tag_names"]
check("a key is seen under every name a file can carry it: Vorbis, ID3 and M4A",
      names(["TITLE", "KEY", "initialkey", "Initial Key", "TKEY", "TXXX:INITIALKEY", "TXXX:Key", "----:com.apple.iTunes:initialkey",
             "----:com.apple.iTunes:KEY", "initial_key"])
      == ["KEY", "initialkey", "Initial Key", "TKEY", "TXXX:INITIALKEY", "TXXX:Key", "----:com.apple.iTunes:initialkey",
          "----:com.apple.iTunes:KEY", "initial_key"])
check("and nothing else is taken for one", names(["TITLE", "KEYWORDS", "MONKEY", "TXXX:KEYWORDS", "ACOUSTID_ID", "TKEN", "LYRICS", "key2"]) == [])
p = os.path.join(TMP, "sk.json")
read = ns["read_songkeys"]
check("no file: nothing to do", read(p) == {})
for bad in ("{", "[]", '{"v":2,"songs":{"t1":{}}}', '{"v":1,"songs":[]}', '{"v":1}', "null"):
    open(p, "w").write(bad)
    check("a file the helper can't use (%s): nothing to do, never an error" % bad[:16], read(p) == {})
open(p, "w").write(json.dumps({"v": 1, "at": 1, "songs": first}))
check("Atlas's file as Atlas writes it is read", read(p) == first)
check("the helper never does a whole-item write for the key", "try_write" not in src[src.index("def fill_key("):src.index("def cmd_songkeys_undo(")])
check("the key step comes before BPM and lyrics, in a try of its own",
      src.index("fill_keys(lib, st, save, write, a.key_limit)") < src.index('if "autobpm" in by and not a.no_bpm'))

print("\"It's fine\" marks go with a file that got a key (doctor/doctor_inbox.py)")
carried = lift(os.path.join(ROOT, "doctor", "doctor_inbox.py"), ["carried_fine"], {"json": json})["carried_fine"]
line = lambda path, old, new: json.dumps({"path": path, "tag": "Em", "at": 1, "old": old, "new": new})
ignore = {"playok:A/1.flac:1000:50", "playok:A/2.flac:2000:60", "health:12:decode", "inc:7"}
lines = [line("A/1.flac", [1000, 50], [1000, 90]), line("A/3.flac", [3000, 70], [3000, 91]), line("A/2.flac", [2000, 61], [2000, 92])]
check("a marked file that got a key keeps its mark under its new time; unmarked files and files that had changed get none",
      carried(lines, ignore) == {"playok:A/1.flac:1000:90"}, carried(lines, ignore))
check("carried once: a second pass adds nothing", carried(lines, ignore | {"playok:A/1.flac:1000:90"}) == set())
chain = [json.dumps({"path": "A/1.flac", "tag": "Em", "at": 1}), line("A/1.flac", [1000, 50], [1000, 90]), line("A/1.flac", [1000, 90], [1004, 95])]
check("a file written twice (a key taken out and put back) is followed to its last time",
      carried(chain, ignore) == {"playok:A/1.flac:1000:90", "playok:A/1.flac:1004:95"})
check("lines that are cut off or not ours are passed over", carried(["{", "", "[]", '{"path":"A/1.flac"}', json.dumps({"path": "A/1.flac", "old": [1], "new": [1, 2]})], ignore) == set())
check("a path with a colon or an accent is carried as it is",
      carried([line("É: x/1.flac", [5, 6], [5, 7])], {"playok:É: x/1.flac:5:6"}) == {"playok:É: x/1.flac:5:7"})
inbox = open(os.path.join(ROOT, "doctor", "doctor_inbox.py"), encoding="utf-8").read()
doctor = open(os.path.join(ROOT, "doctor", "library_doctor.py"), encoding="utf-8").read()
check("the mark Doctor carries is spelled the way Doctor spells one", 'return f"playok:{rel(path)}:{st[0]}:{st[1]}"' in doctor)
check("Doctor carries the marks under its action lock and asks Navidrome to scan only when keys were written",
      "with D()._action_lock:" in inbox[inbox.index("def after_backfill("):inbox.index("def run_backfill(")]
      and "D().nd_rescan_async()" in inbox[inbox.index("def after_backfill("):inbox.index("def run_backfill(")]
      and inbox.index("p.wait()", inbox.index("def run_backfill(")) < inbox.index("after_backfill()", inbox.index("def run_backfill(")))

shutil.rmtree(TMP, ignore_errors=True)
print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)

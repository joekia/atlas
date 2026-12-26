"""Finding a song by a line of its words, with Navidrome's ids (lyricfind1).

  python3 tests/test_words.py

The songs are made up, in a made-up copy of Navidrome's database. Standard library only.
"""
import http.client
import importlib.util
import json
import os
import shutil
import sqlite3
import sys
import tempfile
import threading
import time
import urllib.parse
from http.server import ThreadingHTTPServer

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "server"))
import atlas_readings  # noqa: E402
import atlas_words as W  # noqa: E402

bad = []


def check(what, ok, more=""):
    print("  %s %s%s" % ("ok  " if ok else "BAD ", what, "" if ok or more == "" else "  %s" % (more,)))
    if not ok:
        bad.append(what)


TMP = tempfile.mkdtemp(prefix="atlas-words-")
DB = os.path.join(TMP, "navidrome.db")
con = sqlite3.connect(DB)
con.execute("pragma journal_mode=wal")
con.execute("create table media_file (id text primary key, updated_at text, title text, artist text, album text, lyrics text, missing bool default 0)")


def song(id_, title, lines, artist="Someone", album="An album", missing=0, times=True, sets=None, offset=None, changed="1"):
    if sets is None:
        sets = [{"lang": "xxx", "synced": times, "line": [dict({"value": line}, **({"start": nth * 1500} if times else {})) for nth, line in enumerate(lines)]}]
        if offset is not None:
            sets[0]["offset"] = offset
    con.execute("insert or replace into media_file values (?,?,?,?,?,?,?)", (id_, changed, title, artist, album, json.dumps(sets, ensure_ascii=False), missing))
    con.commit()


song("boat", "Paper Boats", ["Paper boats on the tide", "", "Don't hold on to me", "Café lights are burning"])
song("shed", "The Shed", ["A lantern swings", "above the boatshed door"])
song("tide", "Tides", ["Boats of paper, boats of tin", "on and on"])
song("novel", "A Page", ["Paper boats, she said. " + "Paper boats went by. " * 8], times=False)
song("away", "Gone", ["Paper boats that are not here"], missing=1)
song("wait", "Machi", ["待ちぼうけの夜", "東京の空へ", "ガラスの海"])
song("kana", "Kana", ["カラスが鳴く"])
song("han", "Zhong", ["我爱你", "在这里", "等着", "你来"])
song("korea", "Han-geul", ["사랑 해요", "밤이 와"])
song("russia", "Vecher", ["Я люблю тебя", "и ничего больше"])
song("shift", "Shifted", ["Zebra one", "Zebra crossing two"], offset=500)
song("twice", "Twice", [], sets=[{"synced": False, "line": [{"value": "Quiet harbour"}]}, {"synced": True, "line": [{"start": 9000, "value": "Quiet harbour"}]}])
song("odd", "Odd", [], sets="nonsense")
song("none", "None", [], sets=[])

HOME = os.path.join(TMP, "home")
os.makedirs(HOME)
said = []
read = atlas_readings.Readings(log=lambda *a: None)
words = W.Words(DB, HOME, read, log=lambda *a: said.append(" ".join(map(str, a))))
check("before the index is there, it says so", words.search("paper boats")[0] == 503)
for _ in range(400):
    if words.songs is not None and not words.busy.locked():
        break
    time.sleep(0.05)
words.look()


def find(q):
    code, body = words.search(q)
    assert code == 200, (q, code, body)
    return body


def ids(q):
    return [r["id"] for r in find(q)["results"]]


b = find("paper boats")
check("songs with times before a page of a novel", ids("paper boats") == ["boat", "tide", "novel"], ids("paper boats"))
check("the phrase before the same words in another order", ids("boats of") == ["tide"] and ids("tide on the") == ["boat"], (ids("boats of"), ids("tide on the")))
check("words that are far apart are no find", ids("paper burning") == ["boat"] and ids("paper zebra") == [])
check("a result has all the app was promised", sorted(b["results"][0]) == sorted(["id", "title", "artist", "album", "line", "prev", "next", "at", "how", "sound"]) and b["total"] == 3 and b["q"] == "paper boats", b)
r = find("dont hold ON")["results"][0]
check("capitals and apostrophes don't count; the line, the ones around it (never an empty one) and its second",
      (r["id"], r["line"], r["prev"], r["next"], r["at"], r["how"], r["sound"]) == ("boat", "Don't hold on to me", "Paper boats on the tide", "Café lights are burning", 3.0, "words", None), r)
check("accents don't count", ids("cafe lights") == ["boat"])
check("a word that is still being typed", ids("lante") == ["shed"])
check("a word inside another is found too", ids("door") == ["shed"] and set(ids("boat")) == {"boat", "tide", "novel", "shed"} and ids("shed") == ["shed"], ids("boat"))
check("a song that is not there is not found", "away" not in ids("paper boats"))
check("a phrase across two lines is found at the first", find("swings above the")["results"][0]["line"] == "A lantern swings")
check("words without times have none", next(x for x in b["results"] if x["id"] == "novel")["at"] is None)
check("Navidrome's offset is taken off", find("zebra crossing")["results"][0]["at"] == 1.0, find("zebra crossing"))
check("words that are there twice: the ones with times", find("quiet harbour")["results"][0]["at"] == 9.0)
check("nothing found is an empty answer", find("xylophone")["results"] == [] and find("xylophone")["total"] == 0)

for q in ("machibouke", "machi bouke", "Machibouke no"):
    r = find(q)["results"]
    check("by its sound: %s" % q, [x["id"] for x in r] == ["wait"] and r[0]["how"] == "sound" and r[0]["line"] == "待ちぼうけの夜" and r[0]["sound"] == "machibouke no yoru", r)
for q in ("toukyou", "tokyo", "tōkyō"):
    check("long or short: %s" % q, ids(q) == ["wait"], find(q))
check("a sound starts where a word starts", ids("chibouke") == [] and ids("kyou") == [])
check("kana finds what is written in signs", ids("まちぼうけ") == ["wait"] and find("まち")["results"][0]["how"] == "sound")
check("hiragana and katakana are one", ids("からす") == ["kana"] and ids("がらす") == ["wait"], (ids("からす"), ids("がらす")))
check("spaces don't matter between signs", ids("사랑해요") == ["korea"] and ids("待ち ぼうけ") == ["wait"])
check("Korean by its sound, and a syllable that is half typed", ids("sarang") == ["korea"] and ids("사라") == ["korea"], find("sarang"))
check("Chinese by its signs and its sound", ids("爱你") == ["han"] and ids("wo ai ni") == ["han"] and ids("woaini") == ["han"])
check("two signs on two lines are no phrase, four are", ids("里等") == [] and ids("这里等着") == ["han"], (ids("里等"), ids("这里等着")))
check("Russian by its letters and its sound", ids("люблю") == ["russia"] and ids("lyublyu tebya") == ["russia"] and ids("nichevo") == ["russia"], (ids("lyublyu tebya"), ids("nichevo")))
check("a line in our letters comes with a find by its signs too", find("люблю")["results"][0]["sound"] == "ya lyublyu tebya", find("люблю"))

for q, code in (("", 400), ("  ", 400), ("bo", 400), ("b o", 400), ("!!!!", 400), ("東", 400), ("東京", 200), ("boa", 200), ("x" * 5000, 200)):
    check("asking for %r: %d" % (q[:6], code), words.search(q)[0] == code, words.search(q)[0])
for nth in range(60):
    song("many%d" % nth, "Many %02d" % nth, ["A common phrase indeed"])
words.look()
b = find("common phrase")
check("40 at most, and how many there are", len(b["results"]) == 40 and b["total"] == 60)

kept = json.load(open(words.file, encoding="utf-8"))
check("the readings are kept, one for each song that needs one", len(kept["songs"]) == 5, len(kept["songs"]))


class Never:
    path = read.path

    def song(self, lines):
        raise AssertionError("asked again")


again = W.Words(DB, HOME, Never(), log=lambda *a: said.append(" ".join(map(str, a))))
again.start()
check("the next start takes them from there", again.search("machibouke")[1]["total"] == 1 and not any("asked again" in s for s in said), said)
before = words.songs["boat"]
song("shed", "The Shed", ["A candle swings"], changed="2")
con.execute("update media_file set missing = 1 where id = 'tide'")
con.commit()
words.look()
check("only what changed is read again", words.songs["boat"] is before and ids("candle") == ["shed"] and ids("lantern") == [] and "tide" not in words.songs)
kept_songs = words.songs
con.execute("update media_file set missing = 1")
con.commit()
words.look()
check("a Navidrome that shows no songs changes nothing", words.songs is kept_songs)
con.execute("update media_file set missing = 0")
con.commit()

# ---------------------------------------------------------------- the server
os.environ.update(ATLAS_HOME=os.path.join(TMP, "atlas"), ATLAS_DOCTOR_DIR=os.path.join(TMP, "doctor"), ATLAS_TMP=os.path.join(TMP, "tmp"),
                  ATLAS_ND_DB=DB, ATLAS_BEETS_DB=os.path.join(TMP, "library.db"))
spec = importlib.util.spec_from_file_location("atlas", os.path.join(ROOT, "server", "atlas.py"))
atlas = importlib.util.module_from_spec(spec)
try:
    spec.loader.exec_module(atlas)
except SyntaxError as e:
    print("  skipped the server: server/atlas.py needs a newer Python than %d.%d (%s)" % (sys.version_info[0], sys.version_info[1], e))
    atlas = None
if atlas:
    os.makedirs(atlas.HOME, exist_ok=True)
    atlas.WORDS.start()
    atlas.Handler.log_message = lambda *a: None
    httpd = ThreadingHTTPServer(("127.0.0.1", 0), atlas.Handler)
    threading.Thread(target=httpd.serve_forever, daemon=True).start()

    def get(q, more=""):
        c = http.client.HTTPConnection("127.0.0.1", httpd.server_port, timeout=20)
        c.request("GET", "/atlas/api/lyrics/search?q=" + urllib.parse.quote(q) + more)
        r = c.getresponse()
        return r.status, json.loads(r.read())

    code, b = get("machi bouke", "&by=nd")
    check("GET api/lyrics/search?by=nd", code == 200 and b["results"][0]["id"] == "wait" and b["results"][0]["at"] == 0.0, b)
    check("too short is a 400 with a reason", get("b", "&by=nd")[0] == 400 and get("b", "&by=nd")[1]["error"])
    atlas._lyr.update(sig=("x",), checked=time.time() + 999, rows={7: {"k": "t7", "title": "T", "artist": "A", "album": "a1", "albumTitle": "Al", "lines": [(None, "Paper boats")],
                                                                      "norm": "paper boats", "starts": [0], "synced": False, "source": None, "url": None}})
    code, b = get("paper")
    check("without it, the page's search answers as it did", code == 200 and b == {"q": "paper", "total": 1, "results": [
        {"k": "t7", "title": "T", "artist": "A", "album": "a1", "albumTitle": "Al", "line": "Paper boats", "prev": "", "next": "", "synced": False}]}, b)
    httpd.shutdown()

con.close()
shutil.rmtree(TMP, ignore_errors=True)
print("  %d problem(s)" % len(bad) if bad else "  all good")
sys.exit(1 if bad else 0)

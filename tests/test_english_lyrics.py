"""English under foreign lyrics (english1): which songs need it, what a player is told, and the translator's helper with a model
that is made up.

  python3 tests/test_english_lyrics.py

The songs are made up. How good the real model is: docs/english-lyrics-trial.md. Standard library only.
"""
import http.client
import http.server
import importlib.util
import json
import os
import shutil
import sqlite3
import sys
import tempfile
import threading
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "server"))
import atlas_english as E  # noqa: E402

bad = []


def check(what, ok, more=""):
    print("  %s %s%s" % ("ok  " if ok else "BAD ", what, "" if ok or more == "" else "  %s" % (more,)))
    if not ok:
        bad.append(what)


TMP = tempfile.mkdtemp(prefix="atlas-english-")
SV = ["Jag är inte där", "Det regnar på min bil", "", "Vi ska gå hem nu", "Kanske", "Oh yeah", "Och du är allt för mig"]
JA = ["青い海の上で", "I love you", "君を待っている", "夜が来るまで"]
EN = ["No me, no you", "I am on the road again", "En route to the sea", "Come and see me, oh", "Du bist, he said", "La la la, que sera"]
MIX = ["I went to the shop", "And it was closed", "Yo quiero una vida sin ti", "What did you say", "Porque todo es para mi amor", "Oh no", "Y nunca estoy aquí"]


# ---------------------------------------------------------------- which songs
check("a song in Swedish, and its lines", E.sort_out(SV) == ("sv", [True, True, False, True, True, False, True]), E.sort_out(SV))
check("a song in Japanese: the English line in it is none of them", E.sort_out(JA) == ("ja", [True, False, True, True]), E.sort_out(JA))
check("a few foreign words don't make a foreign song", E.sort_out(EN)[0] == "", E.sort_out(EN))
check("half and half: only the foreign lines", E.sort_out(MIX) == ("es", [False, False, True, False, True, False, True]), E.sort_out(MIX))
check("Chinese, Russian, Ukrainian, Korean", [E.sort_out(x)[0] for x in (["我爱你", "在这里"], ["Я люблю тебя", "и ты это знаешь"], ["Я її люблю", "і ти це знаєш"], ["사랑해요", "밤이 와"])] == ["zh", "ru", "uk", "ko"])
HIDDEN = ["I like th\u0435 moon", "You w\u0435nt numb", "Th\u0435 qu\u0435stion is \u0430ll mine"]      # e and a from the Russian keyboard
check("English with Russian letters hidden in it is English", E.sort_out(HIDDEN) == ("", []) and E.sort_out(HIDDEN + ["Я люблю тебя", "и ты это знаешь"])
      == ("ru", [False] * 3 + [True] * 2), E.sort_out(HIDDEN))
check("a language that wasn't tried gets none", E.asked_for(["사랑해요", "밤이 와"])[2] is None and E.asked_for(["Ich bin nicht mit dir", "Und du bist für mich da", "Wir sind auf dem Weg", "Das ist ein Haus"])[2] is None)
check("one text, one key: gaps and doubled lines don't change it", E.asked_for(SV)[2] == E.asked_for([" " + x for x in SV] + [SV[0]])[2] != E.asked_for(SV[1:])[2])
check("more than the model can hold is left alone", E.asked_for(["夜が来る%d" % n for n in range(200)])[2] is None)


# ---------------------------------------------------------------- Atlas's part, with the search
os.environ.update(ATLAS_HOME=os.path.join(TMP, "atlas"), ATLAS_DOCTOR_DIR=os.path.join(TMP, "doctor"), ATLAS_TMP=os.path.join(TMP, "tmp"), ATLAS_ND_DB=os.path.join(TMP, "navidrome.db"))
os.makedirs(os.environ["ATLAS_HOME"])
con = sqlite3.connect(os.environ["ATLAS_ND_DB"])
con.execute("pragma journal_mode=wal")
con.execute("create table media_file (id text primary key, updated_at text, title text, artist text, album text, lyrics text, missing bool default 0)")
for id_, lines in (("sv", SV), ("sv2", SV), ("ja", JA), ("en", EN), ("mix", MIX)):
    con.execute("insert into media_file values (?,?,?,?,?,?,0)", (id_, "1", id_, "Somebody", "Album", json.dumps([{"synced": True, "line": [{"start": n * 1000, "value": x} for n, x in enumerate(lines)]}])))
con.commit()
spec = importlib.util.spec_from_file_location("atlas", os.path.join(ROOT, "server", "atlas.py"))
atlas = importlib.util.module_from_spec(spec)
try:
    spec.loader.exec_module(atlas)
except SyntaxError as e:
    print("  skipped: server/atlas.py needs a newer Python than %d.%d (%s)" % (sys.version_info[0], sys.version_info[1], e))
    sys.exit(0)
atlas.WORDS.log = atlas.ENGLISH.log = lambda *a: None
A = atlas.ENGLISH
atlas.WORDS.start()
WORK = A.dir
playing = [False]


def now():
    if playing[0] is None:
        raise OSError("nobody knows")
    return playing[0]


A.playing = now
A.look()
A.write()
want = json.load(open(A.path("want.json"), encoding="utf-8"))
check("made ahead: every foreign song once, no English one", sorted(s["of"] for s in want["songs"]) == ["es", "ja", "sv"], [s["of"] for s in want["songs"]])
check("each line once, none empty", next(s for s in want["songs"] if s["of"] == "sv")["lines"] == [x for x in SV if x])
wait = lambda lines, id_="x": A.post({"id": id_, "lines": lines})[1]
r = wait(SV)
check("not made yet: waiting, at once, nothing but nulls", r == {"of": "sv", "state": "waiting", "by": None, "lines": [None] * len(SV)}, r)
A.write()
check("  and it goes first", json.load(open(A.path("want.json"), encoding="utf-8"))["songs"][0]["of"] == "sv")
check("a song in English: none", wait(EN) == {"of": "en", "state": "none", "by": None, "lines": [None] * len(EN)}, wait(EN))
check("no lines, wrong lines", wait([])["state"] == "none" and [A.post(b)[0] for b in (None, {}, {"lines": "x"}, {"lines": [1]}, {"lines": ["x" * 501]})] == [400] * 5)
playing[0] = True
check("something plays: the translator gets no go", A.beat() is False and not os.path.exists(A.path("go")))
playing[0] = None
check("nobody can tell whether something plays: no go either", A.beat() is False and not os.path.exists(A.path("go")))
playing[0] = False
check("quiet: it may work", A.beat() and time.time() - os.path.getmtime(A.path("go")) < 5)


# ---------------------------------------------------------------- the helper, with a server that is none
FAKE = os.path.join(TMP, "fake-server")
with open(FAKE, "w") as f:
    f.write(r'''
import http.server, json, os, re, sys, time
port = int(sys.argv[sys.argv.index("--port") + 1])
mode = os.path.join(os.path.dirname(os.path.abspath(__file__)), "mode")
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_GET(self):
        self.send_response(200); self.end_headers(); self.wfile.write(b"ok")
    def do_POST(self):
        b = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        how = open(mode).read()
        lines = re.findall(r"(?m)^(\d+)\. (.*)$", b["messages"][0]["content"].split("\n\n", 1)[1])
        assert b["grammar"].count("text") >= len(lines) and b["temperature"] == 0
        told = json.dumps({n: (", " if how == "comma" else "") + "In English:  " + x for n, x in lines if not (how == "short" and n == "2")}, ensure_ascii=False)
        self.send_response(200); self.end_headers()
        for at in range(0, len(told), 9):
            self.wfile.write(b"data: " + json.dumps({"choices": [{"delta": {"content": told[at:at + 9]}, "finish_reason": None}]}).encode() + b"\n\n"); self.wfile.flush()
            if how == "slow": time.sleep(.4)
        self.wfile.write(b"data: " + json.dumps({"choices": [{"delta": {}, "finish_reason": "length" if how == "long" else "stop"}]}).encode() + b"\n\ndata: [DONE]\n\n")
http.server.ThreadingHTTPServer(("127.0.0.1", port), H).serve_forever()
''')


def mode(how):
    with open(os.path.join(TMP, "mode"), "w") as g:
        g.write(how)


free = http.server.HTTPServer(("127.0.0.1", 0), http.server.BaseHTTPRequestHandler)
port = free.server_port
free.server_close()
os.environ.update(ENGLISH_WORK=WORK, ENGLISH_SERVER=sys.executable + " " + FAKE, ENGLISH_PORT=str(port), ENGLISH_MODEL="none")
spec = importlib.util.spec_from_file_location("english_helper", os.path.join(ROOT, "english", "english.py"))
H = importlib.util.module_from_spec(spec)
spec.loader.exec_module(H)
said = []
H.log = lambda *a: said.append(" ".join(map(str, a)))
model, failed = H.Model(), {}
check("helper and Atlas mean the same languages", H.NAMES == E.NAMES)
g = H.grammar(3)
check("an answer has a field for each line and room for nothing else", g.startswith('root ::= "{" "\\"1\\": " text ", " "\\"2\\": " text ", " "\\"3\\": " text "}"\n'), g)
os.utime(A.path("go"), (1, 1))
mode("good")
check("no go: it waits, and the model isn't loaded", H.step(model, failed) is False and model.p is None and json.load(open(A.path("progress.json")))["state"] == "waiting")
A.beat()
open(A.path("hold"), "w").close()
check("hold: it waits as well", H.step(model, failed) is False and model.p is None)
os.remove(A.path("hold"))
check("one song at a time, the one somebody waits for first", H.step(model, failed) is True and [f for f in os.listdir(A.path("made"))] == [E.asked_for(SV)[2] + ".json"])
r = wait(SV)
check("made: the English for each foreign line, null for the empty one and the English one",
      r["state"] == "made" and r["by"] == "Gemma 4 E4B" and r["lines"] == ["In English: " + x if x and x != "Oh yeah" else None for x in SV], r)
check("the same song sent with other gaps and one line twice", wait([" Jag är  inte där", SV[0]] + SV[1:])["lines"][:2] == ["In English: Jag är inte där"] * 2, wait([" Jag är  inte där", SV[0]] + SV[1:]))
mode("slow")
threading.Timer(1.0, lambda: os.utime(A.path("go"), (1, 1))).start()
began = time.time()
check("something starts to play: the song under way is dropped, and the model leaves", H.step(model, failed) is False and model.p is None and time.time() - began < 8 and failed == {}, (said[-3:], failed))
A.beat()
for how in ("short", "long", "comma"):
    mode(how)
    check("an answer that isn't whole is not kept (%s)" % how, H.step(model, failed) is True and len(os.listdir(A.path("made"))) == 1)
check("after three tries it goes on with the next", list(failed.values()) == [3] and len(H.todo(failed)) == 1)
mode("good")
H.step(model, failed)
failed.clear()
H.step(model, failed)
check("all made", H.todo(failed) == [] and H.step(model, failed) is False and A.left() == 0 and A.view()["made"] == 3 and A.view()["state"] == "done", A.view())
model.used = time.time() - 200
H.step(model, failed)
check("nothing to do for two minutes: the model is out of memory", model.p is None)
check("no line of a song is in the log", not any(x and x in s for s in said for x in SV + JA + MIX))
r = wait(MIX)
check("half and half: only the foreign lines", [bool(x) for x in r["lines"]] == [False, False, True, False, True, False, True], r)
A.tell_the_search()
check("English finds only for a player that asks for them", atlas.WORDS.search("in english det regnar")[1] == {"q": "in english det regnar", "total": 0, "results": []})
b = atlas.WORDS.search("in english det regnar", True)[1]
e = b["english"]
check("the search finds the English too, in a list of its own: the line, its second, and the English",
      (b["total"], b["results"], e["total"], len(e["results"])) == (0, [], 2, 2) and [e["results"][0][k] for k in ("how", "line", "at", "english")] == ["english", SV[1], 1.0, "In English: " + SV[1]], b)
NONE = {"total": 0, "results": []}
b = atlas.WORDS.search("jag är", True)[1]
check("  what is really sung stays among the words, and is in one list only", [x["how"] for x in b["results"]] == ["words", "words"] and "english" not in b["results"][0] and b["english"] == NONE, b)
b = atlas.WORDS.search("regnar bil", True)[1]
check("  also when its words are only near each other", b["total"] == 2 and b["english"] == NONE, b)
b = atlas.WORDS.search("regnar in bil", True)[1]
check("the words near each other in the English, in any order", b["total"] == 0 and [(x["how"], x["line"]) for x in b["english"]["results"]] == [("english", SV[1])] * 2, b)
check("in Japanese signs, or with nothing found, the list is there and empty", all(atlas.WORDS.search(q, True)[1]["english"] == NONE for q in ("青い海", "xyzzy", "xyzzy plugh")))


def made_up(id_, lines, english=None, timed=True):
    one = atlas.atlas_words.Song(id_, None, id_, "Somebody", "Album", lines, [float(n) if timed else None for n in range(len(lines))])
    if english:
        one.in_english(english)
    return one


KEPT = atlas.WORDS.songs
few = [made_up("near", ["a1", "a2"], ["my poor old heart", None]), made_up("start", ["b1"], ["it is my poor hearts"]), made_up("page", ["c1"], ["my poor heart"], timed=False),
       made_up("whole", ["d1"], ["oh my poor heart"]), made_up("within", ["e1"], ["tommy poor heart"]), made_up("both", ["my poor heart"], ["my poor heart"])]
heard = made_up("heard", ["f1"], ["my poor heart"])
heard.reads("ru", [["my", "poor", "heart"]])
near_sung = made_up("near sung", ["my heart is poor"], ["my poor heart"])
atlas.WORDS.songs = {s.id: s for s in few + [heard, near_sung]}
b = atlas.WORDS.search("my poor heart", True)[1]
check("the English: whole words, then the start of a word, then near; within each, the ones with times first",
      [x["id"] for x in b["english"]["results"]] == ["heard", "near sung", "whole", "page", "start", "near"], [x["id"] for x in b["english"]["results"]])
check("  the phrase in the English goes before its sound and before words that are only near", [x["id"] for x in b["results"]] == ["both"] and b["total"] + b["english"]["total"] == 7, b["total"])
b = atlas.WORDS.search("my poor heart")[1]
check("  and without &english=1 those are found as before", [(x["id"], x["how"]) for x in b["results"]] == [("both", "words"), ("heard", "sound"), ("near sung", "words")] and "english" not in b, b)
atlas.WORDS.songs = {s.id: s for s in [made_up("sung%02d" % n, ["what love is"]) for n in range(45)] + [made_up("told%02d" % n, ["g1"], ["what love is"]) for n in range(42)]}
b = atlas.WORDS.search("love", True)[1]
check("a word that is sung everywhere doesn't push the English out: 40 of each, all of them counted",
      (b["total"], len(b["results"]), b["english"]["total"], len(b["english"]["results"])) == (45, 40, 42, 40), (b["total"], b["english"]["total"]))
atlas.WORDS.songs = KEPT
con.execute("update media_file set updated_at = '2', lyrics = ? where id = 'ja'", (json.dumps([{"synced": False, "line": [{"value": x} for x in JA[2:]]}]),))
con.commit()
atlas.WORDS.look()
A.look()
A.write()
check("changed lyrics are made again, the old ones are kept", A.left() == 1 and len(os.listdir(A.path("made"))) == 3)
con.execute("insert into media_file values ('new','3','new','Somebody','Album',?,0)", (json.dumps([{"synced": False, "line": [{"value": x} for x in ["我爱你", "在这里"]]}]),))
con.commit()
A.look()
A.write()
check("a song that has just come waits for the next look", A.left() == 1)
atlas.WORDS.looked -= 301
A.look()
A.write()
check("  and five minutes later it has its turn, without anybody searching or playing it", A.left() == 2 and "new" in atlas.WORDS.songs, A.left())
seen, atlas.WORDS.looked = A.seen, atlas.WORDS.looked - 301
A.look()
check("  with nothing new in Navidrome the songs are not gone through again", A.seen is seen and atlas.WORDS.looked > time.time() - 60)

atlas.Handler.log_message = lambda *a: None
httpd = http.server.ThreadingHTTPServer(("127.0.0.1", 0), atlas.Handler)
threading.Thread(target=httpd.serve_forever, daemon=True).start()


def ask(method, body=None):
    c = http.client.HTTPConnection("127.0.0.1", httpd.server_port, timeout=20)
    c.request(method, "/atlas/api/english", None if body is None else json.dumps(body))
    a = c.getresponse()
    return a.status, json.loads(a.read())


check("over the net", ask("POST", {"id": "sv", "lines": SV})[1]["state"] == "made" and ask("GET")[1]["languages"] == list(E.LANGUAGES) and ask("POST", [])[0] == 400)
c = http.client.HTTPConnection("127.0.0.1", httpd.server_port, timeout=20)
told = []
for more in ("", "&english=1"):
    c.request("GET", "/atlas/api/lyrics/search?by=nd&q=in%20english%20vi" + more)
    told.append(json.loads(c.getresponse().read()))
check("  the search too, with and without &english=1", [b["total"] for b in told] == [0, 0] and "english" not in told[0] and [x["id"] for x in told[1]["english"]["results"]] == ["sv", "sv2", "mix"], told)      # mix: "vi" is the start of its "vida"
httpd.shutdown()
model.stop()
con.close()
shutil.rmtree(TMP, ignore_errors=True)
print("  %d problem(s)" % len(bad) if bad else "  all good")
sys.exit(1 if bad else 0)

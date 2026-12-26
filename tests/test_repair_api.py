"""Repairing one song, Atlas's part (repair1): what a search finds is sorted out, one file is asked for, and it is said how it stands.

  python3 tests/test_repair_api.py

The songs, the people and their folders are made up; slskd is a few functions here. What Doctor does with the file:
tests/navidrome/repair.sh. Standard library only.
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
from http.server import ThreadingHTTPServer

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TMP = tempfile.mkdtemp(prefix="atlas-repair-")
HOME, DOC, MUSIC = (os.path.join(TMP, d) for d in ("atlas", "doctor", "library"))
for d in (HOME, DOC, os.path.join(MUSIC, ".doctor-repair")):
    os.makedirs(d)
DB = os.path.join(TMP, "library.db")
os.environ.update(ATLAS_HOME=HOME, ATLAS_DOCTOR_DIR=DOC, ATLAS_TMP=os.path.join(TMP, "tmp"), ATLAS_BEETS_DB=DB, ATLAS_MUSIC_ROOT=MUSIC)
spec = importlib.util.spec_from_file_location("atlas", os.path.join(ROOT, "server", "atlas.py"))
atlas = importlib.util.module_from_spec(spec)
try:
    spec.loader.exec_module(atlas)
except SyntaxError as e:
    print("  skipped: server/atlas.py needs a newer Python than %d.%d (%s)" % (sys.version_info[0], sys.version_info[1], e))
    sys.exit(0)
bad = []


def check(what, ok, more=""):
    print("  %s %s%s" % ("ok  " if ok else "BAD ", what, "" if ok or more == "" else "  %s" % (more,)))
    if not ok:
        bad.append(what)


con = sqlite3.connect(DB)
con.execute("create table items (id integer primary key, title text, artist text, album text, length real, track int, path blob, samplerate int, bitdepth int, bitrate int)")
con.executemany("insert into items values (?,?,?,?,?,?,?,?,?,?)", [
    (7, "Paper Boats (reprise)", "The Tin Kites", "Low Tide", 187.2, 3, b"Tin Kites/Low Tide/03 Paper Boats.flac", 96000, 24, 3000000),
    (8, "Любить", "Дом", "Monument", 249.0, 2, b"Dom/02.flac", 44100, 16, 900000), (9, "Odd", "X", "Y", 100.0, 1, b"x/odd.wav", 44100, 16, 900000)])
con.commit()
with open(os.path.join(DOC, "health.json"), "w") as f:
    json.dump({"files": {"Tin Kites/Low Tide/03 Paper Boats.flac": [70000000, 1, 2, "short", "Plays 2:51 of 3:07", 171.14]}}, f)


class Slskd:
    """What server/atlas.py asks slskd for."""

    def __init__(self):
        self.asked, self.over, self.answers, self.down, self.queued, self.cancelled, self.refuse, self.lost = [], False, [], [], [], [], "", False

    def call(self, method, path, body=None):
        self.asked.append((method, path))
        if self.lost:
            raise atlas.SlskdError("slskd answered 404.", 404)
        return self.answers if path.endswith("/responses") else {"isComplete": self.over}

    def start(self, q):
        self.q = q
        return {"id": "5d0c1c8e-4d7e-4c39-9d43-0c6e2f2f6a11"}

    def queue(self, user, files, sid):
        if self.refuse:
            raise atlas.SlskdError(self.refuse)
        want = json.load(open(atlas.REPAIR.file))["songs"]["7"]
        self.queued.append((user, files, want.get("asked"), want.get("size"), want.get("ext")))
        self.down = [dict(files[0], id="t1", state="Queued, Remotely", placeInQueue=4, bytesTransferred=0)]


S = Slskd()
R = atlas.REPAIR
R.slskd.update(call=S.call, start=S.start, queue=S.queue, files=lambda user, d: S.down, cancel=lambda user, f: S.cancelled.append((user, f["id"])))


def f(name, length, folder="@@a\\Music\\Tin Kites\\Low Tide (1999)", size=30000000, **more):
    return dict({"filename": folder + "\\" + name, "size": size, "length": length, "bitDepth": 16, "sampleRate": 44100}, **more)


S.answers = [
    {"username": "fast", "hasFreeUploadSlot": True, "queueLength": 0, "uploadSpeed": 9000000, "files": [
        f("03 - Paper Boats.flac", 187), f("03 - Paper Boats (Live).flac", 187), f("04 - Other Song.flac", 187), f("03 Paper Boats.mp3", 187, bitRate=320), f("cover.jpg", 0)]},
    {"username": "sharp", "hasFreeUploadSlot": True, "queueLength": 2, "files": [f("Tin Kites - Paper Boats.flac", 186, "@@b\\24", 80000000, bitDepth=24, sampleRate=96000)]},
    {"username": "waiting", "hasFreeUploadSlot": False, "queueLength": 30, "files": [f("3. paper boats.flac", 188, "@@c\\x")]},
    {"username": "short", "files": [f("03 Paper Boats.flac", 171), f("Paper Boats.flac", 0, "@@d\\y"), f("Paper Boats extended.flac", 400, "@@d\\z")]},
    {"username": "number", "hasFreeUploadSlot": True, "files": [f("03 Бумажные.flac", 187, "@@e\\q"), f("05 Бумажные.flac", 187, "@@e\\q")]},
]
code, r = R.post({"action": "search", "song": 7})
check("a search is started with the words people use", code == 200 and S.q == "the tin kites paper boats" and r["state"] == "searching", (code, r))
check("it says what there is of the song now", r["yours"] == {"plays": 171.1, "quality": "FLAC 24/96", "size": 70000000} and r["of"] == 187.2 and r["title"] == "Paper Boats (reprise)", r)
check("copies come while it still runs: the right length, the free ones and the better sound first, another script last",
      [(c["length"], c["quality"], c["free"]) for c in r["copies"]] == [(186, "FLAC 24/96", True), (187, "FLAC 16/44.1", True), (188, "FLAC 16/44.1", False), (187, "FLAC 16/44.1", True)], r["copies"])
check("the others are counted, a live take and another song are not", (r["early"], r["other"], r["unsaid"]) == (1, 1, 1), r)
check("nobody's name is in it", "fast" not in json.dumps(r) and "_user" not in json.dumps(r) and "@@" not in json.dumps(r), r)
S.over = True
r = R.view("7")[1]
check("over: found", r["state"] == "found" and len(r["copies"]) == 4)
n = len(S.asked)
check("then slskd isn't asked again", R.view()[1]["repairs"][0]["state"] == "found" and len(S.asked) == n)

for body, want in (({"action": "get", "song": 7, "copy": "nope"}, 404), ({"action": "get", "song": 8, "copy": "x"}, 404), ({"action": "put", "song": 7}, 400), ({"action": "view", "song": 7}, 400),
                   ({"action": "search", "song": "7"}, 400), ({"action": "search", "song": True}, 400), ({"action": "search", "song": 99}, 404), ({"action": "search", "song": 9}, 409), (None, 400), ([], 400)):
    code, e = R.post(body)
    check("refused: %s" % (body,), code == want and e.get("error"), (code, e))

second = r["copies"][1]["copy"]
S.refuse = "slskd isn't signed in."
code, e = R.post({"action": "get", "song": 7, "copy": second})
check("slskd says no: the reason, and the copies are still there", code == 502 and "signed in" in e["error"] and R.view("7")[1]["state"] == "found", (code, e))
S.refuse = ""
code, r = R.post({"action": "get", "song": 7, "copy": second})
check("one file is asked for, and only that one", code == 200 and [(q[0], len(q[1]), q[1][0]["filename"]) for q in S.queued] == [("fast", 1, "@@a\\Music\\Tin Kites\\Low Tide (1999)\\03 - Paper Boats.flac")], S.queued)
check("Doctor could read which one before slskd was asked", S.queued[0][2] and S.queued[0][3:] == (30000000, ".flac"), S.queued)
check("getting: its place in line", (r["state"], r["place"], r["got"], r["copy"]["copy"]) == ("getting", 4, 0, second), r)
check("no second one at the same time", R.post({"action": "get", "song": 7, "copy": second})[0] == 409 and R.post({"action": "search", "song": 7})[0] == 409)
S.down[0].update(state="InProgress", bytesTransferred=12000000, averageSpeed=2000000.5)
r = R.view("7")[1]
check("getting: how far and how fast", (r["got"], r["size"], r["speed"], r["place"]) == (12000000, 30000000, 2000000, None), r)
S.down[0]["state"] = "Completed, Rejected"
r = R.view("7")[1]
check("refused by the other side: why, and the copies to choose from again", r["state"] == "failed" and r["why"] == "The other side refused it." and len(r["copies"]) == 4, r)
check("Doctor waits for nothing now", not json.load(open(R.file))["songs"]["7"]["asked"])

R.post({"action": "get", "song": 7, "copy": second})
S.down[0]["state"] = "Completed, Succeeded"
check("it came: checking, until Doctor says more", R.view("7")[1]["state"] == "checking")
asked = json.load(open(R.file))["songs"]["7"]["asked"]


def doctor(**rec):
    with open(os.path.join(DOC, "repairs.json"), "w") as g:
        json.dump({"v": 1, "songs": {"7": dict({"asked": asked, "title": "Paper Boats", "artist": "The Tin Kites", "came": time.time()}, **rec)}}, g)


NEW = os.path.join(MUSIC, ".doctor-repair", "7-abc.flac")
open(NEW, "wb").write(b"fLaC" + bytes(range(200)))
new = {"plays": 187.0, "quality": "FLAC 16/44.1", "size": 30000000}
doctor(state="checking", file=NEW)
check("Doctor is at it", R.view("7")[1]["state"] == "checking" and R.new_file("7") is None)
doctor(state="here", file=NEW, new=new, same=None, whole=True, why=None)
r = R.view("7")[1]
check("here: what Doctor found, and that it can't tell", (r["state"], r["new"], r["same"], r["whole"], r["why"]) == ("here", new, None, True, None), r)
check("it can't be stopped any more, it is here", R.post({"action": "stop", "song": 7})[0] == 409)

httpd = ThreadingHTTPServer(("127.0.0.1", 0), atlas.Handler)
atlas.Handler.log_message = lambda *a: None
threading.Thread(target=httpd.serve_forever, daemon=True).start()


def ask(method, path, body=None, **headers):
    c = http.client.HTTPConnection("127.0.0.1", httpd.server_port, timeout=20)
    c.request(method, "/atlas/api/repair" + path, body, headers)
    a = c.getresponse()
    return a.status, a.read(), a.getheader("Content-Type")


code, raw, kind = ask("GET", "/7/new", Range="bytes=0-3")
check("the new file can be heard, a part at a time", (code, raw, kind) == (206, b"fLaC", "audio/flac"), (code, raw, kind))
check("over the net: all of them, one, none, nonsense", json.loads(ask("GET", "")[1])["repairs"][0]["song"] == 7 and json.loads(ask("GET", "?song=7")[1])["state"] == "here"
      and ask("GET", "?song=8")[0] == 404 and ask("GET", "?song=../x")[0] == 404 and ask("GET", "/8/new")[0] == 404)
check("over the net: a press, and one that is none", ask("POST", "", '{"action": "stop", "song": 7}')[0] == 409 and ask("POST", "", "{")[0] == 400)
outside = os.path.join(TMP, "secret.flac")
open(outside, "w").close()
doctor(state="here", file=outside, new=new, same=True, whole=True)
check("only a file that waits for a repair is served", ask("GET", "/7/new")[0] == 404)
httpd.shutdown()

doctor(state="in", file=NEW, new=new, until=123)
r = R.view("7")[1]
check("in: until when it can be undone", (r["state"], r["until"], r["new"]) == ("in", 123, new) and R.new_file("7") is None, r)
os.rename(R.file, R.file + ".away")
check("Doctor's word is enough when Atlas has forgotten the search", R.view("7")[1]["title"] == "Paper Boats" and R.view("7")[1]["state"] == "in")
os.rename(R.file + ".away", R.file)
doctor(state="away", file=None, new=None)
r = R.view("7")[1]
check("thrown away: the other copies can be chosen from again", r["state"] == "found" and len(r["copies"]) == 4, r)
code, r = R.post({"action": "stop", "song": 7})
check("stop forgets them", code == 200 and R.view()[1] == {"repairs": []}, (code, r))

R.post({"action": "search", "song": 7})
R.post({"action": "get", "song": 7, "copy": second})
asked = json.load(open(R.file))["songs"]["7"]["asked"]
doctor(state="away", file=None, new=None)
check("stop right after it was thrown away works too, and stops nothing", R.post({"action": "stop", "song": 7})[0] == 200 and not S.cancelled, S.cancelled)
os.remove(os.path.join(DOC, "repairs.json"))
S.over = False
R.post({"action": "search", "song": 7, "q": "tin  kites boats"})
check("other words can be searched for", S.q == "tin kites boats")
S.lost = True
check("the search was cleared on the Soulseek page: what it found stays", R.view("7")[1]["state"] == "found" and len(R.view("7")[1]["copies"]) == 4)
S.lost = False
R.post({"action": "get", "song": 7, "copy": second})
R.post({"action": "stop", "song": 7})
check("a download is stopped at slskd too", S.cancelled == [("fast", "t1")] and R.view("7")[0] == 404, S.cancelled)
songs = json.load(open(R.file))["songs"]
R.post({"action": "search", "song": 7})
songs = json.load(open(R.file))
songs["songs"]["7"]["since"] -= 2 * 86400
json.dump(songs, open(R.file, "w"))
check("what was found is forgotten after a day", R.view()[1]["repairs"] == [] and json.load(open(R.file))["songs"] == {})
R.post({"action": "search", "song": 7})
S.down = []
R.view("7")
R.post({"action": "get", "song": 7, "copy": second})
songs = json.load(open(R.file))
S.down[0]["state"] = "Completed, Succeeded"
R.view("7")
songs = json.load(open(R.file))
songs["songs"]["7"]["done_at"] -= 3600
json.dump(songs, open(R.file, "w"))
r = R.view("7")[1]
check("it came and Doctor never got it: said, not waited for forever", r["state"] == "failed" and "Doctor" in r["why"], r)
open(R.file, "w").write("{")
check("what is kept can't be read: said, and not written over", R.view()[0] == 503 and R.post({"action": "search", "song": 7})[0] == 503 and open(R.file).read() == "{")

A = atlas.atlas_repair
check("words for a search", A.words_for("Queens of the Stone Age", "A Song for the Deaf / Feel Good Hit of the Summer (reprise)") == "queens of the stone age a song for deaf"
      and A.words_for("Молчат Дома", "Lubit’ I Vypolnyat’") == "молчат дома lubit i vypolnyat", A.words_for("Queens of the Stone Age", "A Song for the Deaf / Feel Good"))
con.close()
shutil.rmtree(TMP, ignore_errors=True)
print("  %d problem(s)" % len(bad) if bad else "  all good")
sys.exit(1 if bad else 0)

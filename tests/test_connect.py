"""ATLAS Connect (connect1): which device plays what, and commands from one to another, as docs/connect.md has it.

  python3 tests/test_connect.py

The devices and their songs are made up. First the list itself, with a clock of its own, then the same through Atlas's own
server. Standard library only.
"""
import http.client
import importlib.util
import json
import os
import re
import shutil
import sys
import tempfile
import threading
import time
from http.server import ThreadingHTTPServer

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
bad = []


def check(what, ok, more=""):
    print("  %s %s%s" % ("ok  " if ok else "BAD ", what, "" if ok or more == "" else "  %s" % (more,)))
    if not ok:
        bad.append(what)


def load(name):
    spec = importlib.util.spec_from_file_location(name, os.path.join(ROOT, "server", name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


connect = load("atlas_connect")
PC, MAC, PHONE = "pc-00000001", "mac-00000001", "phone-000001"
SONG = {"id": "s2", "title": "Second", "artist": "Somebody", "album": "An Album", "albumId": "a1", "cover": "al-a1", "length": 200.5}


def says(device, **more):
    told = {"device": device, "name": device.split("-")[0], "kind": "windows", "takes": ["play", "pause", "seek", "jump", "load", "volume"], "playing": True, "at": 10,
            "song": SONG, "sound": "FLAC 24/96", "queue": {"stamp": "1", "index": 1, "of": 3}, "songs": ["s1", "s2", "s3"], "from": {"kind": "album", "id": "a1", "name": "An Album", "cover": None}}
    told.update(more)
    return told


class Clock:
    now = 1000.0

    def __call__(self):
        return self.now


print("The list of devices")
clock = Clock()
the = connect.Connect(clock)
code, told = the.listen(PC, wait=0)
check("a device Atlas doesn't know is asked who it is, at once", code == 200 and told["wants"] == ["now"] and told["devices"] == [], told)
code, told = the.post("now", says(PC))
check("it says so, with its songs", code == 200 and told == {"ok": True, "boot": the.boot, "wants": []}, told)
clock.now += 2.5
code, told = the.listen(PC, the.boot, 0, 0, 0)
pc = told["devices"][0]
check("and is on the list, with what it plays", told["wants"] == [] and pc["here"] and pc["song"] == SONG and pc["playing"] and pc["sound"] == "FLAC 24/96" and pc["from"] == {"kind": "album", "id": "a1", "name": "An Album"}, pc)
check("  how long ago it said so goes by Atlas's clock", pc["age"] == 2500 and pc["at"] == 10, pc["age"])
check("  its songs are not in the list", "songs" not in pc and pc["queue"] == {"stamp": "1", "index": 1, "of": 3})
rev = told["rev"]
the.post("now", says(PC, playing=False, at=14, songs=None))
check("a pause is news, and needs no songs again", the.listen(PC, the.boot, rev, 0, 0)[1]["rev"] > rev and the.queue(PC)[1]["songs"] == ["s1", "s2", "s3"])
check("another queue without its songs: Atlas asks for them", the.post("now", says(PC, queue={"stamp": "2", "index": 0, "of": 2}, songs=None))[1]["wants"] == ["songs"] and the.queue(PC)[0] == 404)
check("  and has them then", the.post("now", says(PC, queue={"stamp": "2", "index": 0, "of": 2}, songs=["s8", "s9"]))[1]["wants"] == [] and the.queue(PC)[1]["songs"] == ["s8", "s9"])
the.post("now", says(PC, song=None, queue=None, songs=None))
check("with nothing loaded nothing plays", the.listen(PC, the.boot, 0, 0, 0)[1]["devices"][0]["playing"] is False and the.queue(PC)[0] == 404)

print("Commands")
the.post("now", says(PC))
the.post("now", says(MAC, takes=["play", "pause"], kind="mac"))
code, told = the.post("do", {"from": MAC, "to": PC, "do": "seek", "at": 62.5})
number = told["n"]
got = the.listen(PC, the.boot, the.rev, 0, 0)[1]["commands"]
check("one goes to the device it is for", code == 200 and got == [{"n": number, "from": MAC, "do": "seek", "at": 62.5}] and the.listen(MAC, the.boot, the.rev, 0, 0)[1]["commands"] == [], got)
check("  and comes again until the device says that it has it", the.listen(PC, the.boot, the.rev, 0, 0)[1]["commands"] == got and the.listen(PC, the.boot, the.rev, number, 0)[1]["commands"] == [])
for at in (70, 71, 72):
    the.post("do", {"from": MAC, "to": PC, "do": "seek", "at": at})
the.post("do", {"from": MAC, "to": PC, "do": "pause"})
got = the.listen(PC, the.boot, the.rev, number, 0)[1]["commands"]
check("of a slider only the newest waits, the others stay in order", [(one["do"], one.get("at")) for one in got] == [("seek", 72), ("pause", None)], got)
check("numbers only go up", [one["n"] for one in got] == sorted(one["n"] for one in got) and got[0]["n"] > number)
clock.now += connect.FRESH + 1
check("one that waited too long is dropped", the.listen(PC, the.boot, the.rev, number, 0)[1]["commands"] == [])
check("one the device doesn't take is refused in words", the.post("do", {"from": PC, "to": MAC, "do": "seek", "at": 1}) == (409, {"error": "mac can't do that."}))
check("one to nobody is refused", the.post("do", {"from": PC, "to": PHONE, "do": "play"})[0] == 404)
the.post("do", {"from": MAC, "to": PC, "do": "load", "songs": ["s5", "s6"], "index": 1, "at": 33, "repeat": "all", "place": {"kind": "playlist", "id": "p1", "name": "Mine"}})
got = the.listen(PC, the.boot, the.rev, 0, 0)[1]["commands"][-1]
check("a whole queue is handed over", {k: v for k, v in got.items() if k != "n"} == {"from": MAC, "do": "load", "songs": ["s5", "s6"], "index": 1, "at": 33, "playing": True, "repeat": "all", "place": {"kind": "playlist", "id": "p1", "name": "Mine"}}, got)
time.sleep(0.01)
check("Atlas started again: its numbers go on above the old ones, so an old one never looks like a new one", connect.Connect(clock).number > the.number)
check("  and what a device had seen counts for nothing", the.listen(PC, "another", the.rev, 10 ** 9, 0)[1]["commands"] == [got])

print("Coming and going")
clock.now += connect.HERE - 1
the.listen(PC, the.boot, 0, 0, 0)
clock.now += 2
told = the.listen(PC, the.boot, 0, 0, 0)[1]
mac = [one for one in told["devices"] if one["device"] == MAC][0]
check("one that asks nothing for 45 s is away, by its name only", mac == {"device": MAC, "here": False, "name": "mac", "kind": "mac", "away": mac["away"]} and mac["away"] > 45000, mac)
check("  it takes nothing, and has no queue", the.post("do", {"from": PC, "to": MAC, "do": "play"})[0] == 404 and the.queue(MAC)[0] == 404)
check("  when it asks again it is asked what it plays", the.listen(MAC, the.boot, the.rev, 0, 0)[1]["wants"] == ["now"])
the.post("now", says(MAC))
check("  and is here again", [one["here"] for one in the.listen(MAC, the.boot, 0, 0, 0)[1]["devices"]] == [True, True])
the.post("bye", {"device": MAC})
check("bye: it is away at once", [one["here"] for one in the.listen(PC, the.boot, 0, 0, 0)[1]["devices"]] == [True, False])
clock.now += connect.KEPT + 1
the.post("now", says(PC))
check("after a week nobody speaks of it any more", [one["device"] for one in the.listen(PC, the.boot, 0, 0, 0)[1]["devices"]] == [PC])
for n in range(connect.DEVICES + 3):
    code, told = the.post("now", says("device-%04d" % n))
check("there is an end to how many there can be", code == 409 and len(the.devices) == connect.DEVICES, (code, told))
the.post("bye", {"device": "device-0003"})
check("  one that is away makes room", the.post("now", says("device-9999"))[0] == 200 and "device-0003" not in the.devices and len(the.devices) == connect.DEVICES)

print("A song of an album with several discs (connect2)")
# Navidrome's cover of a disc has a colon. Atlas refused such a report whole, and the others went on showing the song before.
the = connect.Connect(clock)
the.post("now", says(PC))
rev = the.rev
second = {"id": "s3", "title": "Third", "artist": "Somebody", "album": "Two Discs", "albumId": "a2", "cover": "dc-2Zn8mPq0:2_66f1a2b3", "length": 238.0}
code, told = the.post("now", says(PC, song=second, at=0, queue={"stamp": "1", "index": 2, "of": 3}))
check("is taken, and the others see it", code == 200 and the.rev > rev and the.listed()[0]["song"] == second, (code, told))
for what, odd in (("an address", "https://a/b.jpg"), ("a way out of a folder", "../../etc"), ("a number", 7), ("very long", "a" * 200)):
    code, told = the.post("now", says(PC, song=dict(second, title="Song with " + what, cover=odd, albumId=odd)))
    song = the.listed()[0]["song"]
    check("a cover that is %s is left out, and the song counts" % what, code == 200 and song["title"] == "Song with " + what and song["cover"] is None and song["albumId"] is None, (code, told, song))

print("The app on a device (phones1)")
the = connect.Connect(clock)
old = {"commit": "a" * 40, "written": 1798000000, "until": 1798600000, "model": "iPhone19,2", "front": True}
brings = {"brings": {"commit": "b" * 40, "written": 1798100000, "version": "0.2.0", "number": 9}, "phones": {PHONE: {"state": "waits", "why": ""}}}
the.post("now", says(PHONE, kind="iphone", app=old))
the.post("now", says(MAC, kind="mac", takes=["play", "bring"], app=brings))
the.post("now", says(PC))
of = lambda who: [one for one in the.listed() if one["device"] == who][0]
check("the others get what a device says about its app", of(PHONE)["app"] == old and of(MAC)["app"] == brings and "app" not in of(PC), the.listed())
code, told = the.post("do", {"from": PHONE, "to": MAC, "do": "bring", "path": "/etc"})
check("a phone can ask a Mac for the new one, and only that goes along", code == 200 and the.listen(MAC, the.boot, 0, 0, 0)[1]["commands"] == [{"n": told["n"], "from": PHONE, "do": "bring"}], told)
check("  not one that has no bring among what it takes", the.post("do", {"from": PHONE, "to": PC, "do": "bring"})[0] == 409)
the.post("bye", {"device": PHONE})
check("a phone that is closed still says which app it has, and nothing else", of(PHONE) == {"device": PHONE, "here": False, "name": "phone", "kind": "iphone", "away": of(PHONE)["away"], "app": old}, of(PHONE))
deep = {}
for _ in range(100000):
    deep = {"a": deep}
for what, odd in (("a word", "new"), ("a list", [old]), ("over 1 KB", {"a": "x" * 1100}), ("without an end", {"a": float("inf")}), ("a hundred thousand deep", deep), ("empty", {})):
    code, told = the.post("now", says(PHONE, kind="iphone", at=77, app=odd))
    check("an app that is %s is left out, and the rest counts" % what, code == 200 and "app" not in of(PHONE) and of(PHONE)["at"] == 77, told)
del deep

print("A name from another device, and Play there (onemix1)")
the = connect.Connect(clock)
the.post("now", says(PC, takes=["play", "load", "name"]))
the.post("now", says(PHONE, kind="iphone"))
code, told = the.post("do", {"from": PHONE, "to": PC, "do": "name", "name": "  Living\n room " + "x" * 80})
got = the.listen(PC, the.boot, the.rev, 0, 0)[1]["commands"]
check("a device is told what it is called, in one line of 60", code == 200 and got == [{"n": told["n"], "from": PHONE, "do": "name", "name": ("Living room " + "x" * 80)[:60]}], got)
check("  an empty one goes along too: the computer's own name again", the.post("do", {"from": PHONE, "to": PC, "do": "name", "name": ""})[0] == 200 and the.listen(PC, the.boot, the.rev, told["n"], 0)[1]["commands"][0]["name"] == "")
check("  none at all, or a number, is refused", [the.post("do", {"from": PHONE, "to": PC, "do": "name", **more})[0] for more in ({}, {"name": 7})] == [400, 400])
check("  an app from before it isn't told", the.post("do", {"from": PC, "to": PHONE, "do": "name", "name": "Mine"}) == (409, {"error": "phone can't do that."}))
album = {"from": PHONE, "to": PC, "do": "load", "songs": ["s5"], "index": 0, "repeat": "all", "place": None}
the.post("do", dict(album, beside=True))
the.post("do", dict(album, beside="yes"))
the.post("do", album)
check("what plays beside the sender says so, and nothing else does", [one.get("beside") for one in the.listen(PC, the.boot, the.rev, told["n"] + 1, 0)[1]["commands"]] == [True, None, None])

print("Songs for another device's queue (control1)")
the = connect.Connect(clock)
the.post("now", says(PC, takes=["play", "load", "add"]))
the.post("now", says(PHONE, kind="iphone"))
check("who takes them says so, and the others see it", [one["takes"] for one in the.listed() if one["device"] == PC] == [["play", "load", "add"]], the.listed())
adds = {"from": PHONE, "to": PC, "do": "add", "songs": ["s7", "s8"]}
sent = [the.post("do", dict(adds, **more)) for more in ({}, {"next": True}, {"next": True, "play": True, "at": 61.5, "index": 3, "place": {"kind": "album"}})]
got = the.listen(PC, the.boot, the.rev, 0, 0)[1]["commands"]
check("at the end, as the next, or the next and at once from a moment in it", [{k: v for k, v in one.items() if k not in ("n", "from", "do", "songs")} for one in got]
      == [{"next": False, "play": False, "at": 0}, {"next": True, "play": False, "at": 0}, {"next": True, "play": True, "at": 61.5}], got)
check("  with their songs, in order, and nothing else goes along", [one["songs"] for one in got] == [["s7", "s8"]] * 3 and [one["n"] for one in got] == [told["n"] for code, told in sent], got)
check("an app from before it isn't told", the.post("do", dict(adds, **{"from": PC, "to": PHONE})) == (409, {"error": "phone can't do that."}))
the.post("now", says(PC, takes=["load", "add"], playing=False, song=None, queue=None))
check("one with nothing loaded takes them too", the.post("do", adds)[0] == 200)
for what, odd in (("none at all", {"songs": []}), ("no list", {"songs": "s7"}), ("an address among them", {"songs": ["s7", "http://a/b"]}), ("too many", {"songs": ["s"] * (connect.SONGS + 1)}), ("a next that is a word", {"next": "yes"}),
                  ("a play that is a number", {"next": True, "play": 1}), ("one that plays from the end of the queue", {"play": True}), ("a time before its start", {"next": True, "play": True, "at": -1}), ("a time that is a word", {"at": "1:01"})):
    code, told = the.post("do", dict(adds, **odd))
    check("%s is refused" % what, code == 400 and told["error"], (code, told))
check("as many as a queue has go along", the.post("do", dict(adds, songs=["s"] * connect.SONGS))[0] == 200)

print("Another Daily mix (onemix1)")
told = the.listen(PC, the.boot, 0, 10 ** 15, 0)[1]
check("without one nothing is said of it", "mix" not in told, told)
rev, answer = told["rev"], []
waits = threading.Thread(target=lambda: answer.append(connect.Connect.listen(the, PC, the.boot, rev, 10 ** 15, 20)))
the.clock = time.monotonic          # a question that really stays open
for device in the.devices.values():
    device.seen = device.said_at = time.monotonic()
waits.start()
time.sleep(0.1)
the.mix_is("c7719e02b6d3aa10")
waits.join(5)
check("the open questions hear of a new one at once", bool(answer) and answer[0][1]["mix"] == "c7719e02b6d3aa10" and answer[0][1]["rev"] == rev + 1, answer)
the.clock = clock

print("What is not as it should be")
the = connect.Connect(clock)
the.post("now", says(PC))
for what, body in (("no id", says("")), ("an id with a path in it", says("../../etc")), ("a kind there isn't", says(PC, kind="toaster")), ("a time that is no number", says(PC, at="1")), ("a time without end", says(PC, at=float("inf"))),
                   ("songs that aren't the whole queue", says(PC, songs=["s1"])), ("a song that is an address", says(PC, songs=["s1", "s2", "http://a/b"])),
                   ("a place in the queue past its end", says(PC, queue={"stamp": "1", "index": 3, "of": 3})), ("a place with a list in it", says(PC, **{"from": {"kind": ["a"]}})), ("no words at all", None), ("a list", [])):
    check("%s is refused" % what, the.post("now", body)[0] == 400, the.post("now", body))
for what, body in (("a command there isn't", {"do": "format"}), ("a jump to nowhere", {"do": "seek"}), ("a volume over 100", {"do": "volume", "percent": 101}), ("half a percent", {"do": "volume", "percent": 1.5}),
                   ("true as a number", {"do": "volume", "percent": True}), ("a queue with nothing in it", {"do": "load", "songs": [], "index": 0}), ("a queue that starts past its end", {"do": "load", "songs": ["s1"], "index": 1}),
                   ("too many songs", {"do": "load", "songs": ["s"] * (connect.SONGS + 1), "index": 0})):
    check("%s is refused" % what, the.post("do", dict(body, **{"from": MAC, "to": PC}))[0] == 400)
check("nothing of that changed anything", the.listen(PC, the.boot, 0, 0, 0)[1]["commands"] == [] and the.queue(PC)[1]["songs"] == ["s1", "s2", "s3"])
the.post("now", says(PC, name="  Joey's\n PC  " + "x" * 80, takes=["play", "fly"]))
pc = the.listen(PC, the.boot, 0, 0, 0)[1]["devices"][0]
check("a name is one line of 60, and a command Atlas doesn't know can't be sent", pc["name"].startswith("Joey's PC x") and len(pc["name"]) == 60 and pc["takes"] == ["play"], pc["name"])

print("Through Atlas's own server")
TMP = tempfile.mkdtemp(prefix="atlas-connect-")
os.makedirs(os.path.join(TMP, "atlas"))
os.environ.update(ATLAS_HOME=os.path.join(TMP, "atlas"), ATLAS_TMP=os.path.join(TMP, "tmp"), ATLAS_BEETS_DB=os.path.join(TMP, "library.db"), ATLAS_MUSIC_ROOT=TMP)
try:
    atlas = load("atlas")
except SyntaxError as e:
    print("  skipped: server/atlas.py needs a newer Python than %d.%d (%s)" % (sys.version_info[0], sys.version_info[1], e))
    shutil.rmtree(TMP, True)
    sys.exit(1 if bad else 0)
said = []
atlas.log = lambda *what: said.append(what)
httpd = ThreadingHTTPServer(("127.0.0.1", 0), atlas.Handler)
httpd.daemon_threads = True
threading.Thread(target=httpd.serve_forever, daemon=True).start()


def ask(method, path, body=None, headers=None):
    con = http.client.HTTPConnection("127.0.0.1", httpd.server_address[1], timeout=40)
    con.request(method, "/atlas/api/connect" + path, None if body is None else json.dumps(body), headers or {})
    answer = con.getresponse()
    held = json.loads(answer.read())
    con.close()
    return answer.status, held


check("a device is asked who it is", ask("GET", "?device=" + PC)[1]["wants"] == ["now"])
ask("POST", "/now", says(PC))
ask("POST", "/now", says(MAC))
code, told = ask("GET", "?device=%s&wait=0" % PC)
check("two of them are on the list", code == 200 and [one["device"] for one in told["devices"]] == [PC, MAC], told)
held, waits = {}, "?device=%s&boot=%s&since=%d&after=0&wait=20" % (PC, told["boot"], told["rev"])


def wait():
    began = time.time()
    held["answer"], held["took"] = ask("GET", waits)[1], time.time() - began


listener = threading.Thread(target=wait)
listener.start()
time.sleep(0.6)
check("with nothing new the question stays open", listener.is_alive() and not held)
sent = time.time()
code, done = ask("POST", "/do", {"from": MAC, "to": PC, "do": "pause"})
listener.join(5)
check("a command answers it, in less than half a second", held.get("answer", {}).get("commands") == [{"n": done["n"], "from": MAC, "do": "pause"}] and time.time() - sent < 0.5, held)
began = time.time()
code, told = ask("GET", "?device=%s&boot=%s&since=%d&after=%d&wait=1" % (PC, told["boot"], told["rev"], done["n"]))
check("and when nothing comes, the time", code == 200 and told["commands"] == [] and 0.8 < time.time() - began < 3, time.time() - began)
check("play here: the other one's queue", ask("GET", "/queue?device=" + MAC)[1]["songs"] == ["s1", "s2", "s3"])
check("a page from elsewhere can't send commands", ask("POST", "/do", {"from": MAC, "to": PC, "do": "play"}, {"Sec-Fetch-Site": "cross-site"})[0] == 403)
check("  nor what is no JSON", ask("POST", "/now")[0] == 400)
check("numbers that are none do no harm", ask("GET", "?device=%s&since=x&after=-1&wait=0" % PC)[0] == 200 and ask("GET", "?wait=0")[0] == 400)
full = says(MAC, queue={"stamp": "9", "index": 0, "of": connect.SONGS}, songs=["abcdefghij%012d" % n for n in range(connect.SONGS)])
check("a queue of %d songs goes through" % connect.SONGS, ask("POST", "/now", full)[0] == 200 and len(ask("GET", "/queue?device=" + MAC)[1]["songs"]) == connect.SONGS)
check("nothing of it is in the log", not said, said)
httpd.shutdown()
shutil.rmtree(TMP, True)

with open(os.path.join(ROOT, "docs", "connect.md"), encoding="utf-8") as file:
    protocol = file.read()
table = {name for row in re.findall(r"^\| (`.*?) \|", protocol, re.M) for name in re.findall(r"`(\w+)`", row)} - {"do"}
check("docs/connect.md has every command, and no other", table == set(connect.COMMANDS), table ^ set(connect.COMMANDS))
check("  and the same numbers", all(words in protocol for words in ("%d seconds after its last question" % connect.HERE, "(%d at\nmost" % connect.WAIT, "waited %d seconds" % connect.FRESH, "{:,} at most".format(connect.SONGS))))

print("All good" if not bad else "%d wrong" % len(bad))
sys.exit(1 if bad else 0)

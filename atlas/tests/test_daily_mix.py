"""One Daily mix for all devices (onemix1): what Atlas keeps of it, as the top of server/atlas_mix.py has it.

  python3 tests/test_daily_mix.py

The songs are made up. First the mixes themselves, with a clock of their own, then the same through Atlas's own server. Standard
library only.
"""
import calendar
import http.client
import importlib.util
import json
import os
import shutil
import sys
import tempfile
import threading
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


mix = load("atlas_mix")
TMP = tempfile.mkdtemp(prefix="atlas-mix-")
FILE = os.path.join(TMP, "daily-mix.json")
told, said = [], []
now = [calendar.timegm((2027, 1, 2, 3, 30, 0))]
DAY = "2027-01-02"
MORNING, ANOTHER, THIRD = ["s1", "s2", "s3"], ["s9", "s8"], ["s5"]


def opened():
    return mix.Mixes(TMP, told.append, lambda *what: said.append(" ".join(map(str, what))), lambda: now[0])


def gives(the, songs, instead="", day=DAY):
    return the.post({"day": day, "songs": songs, "instead": instead})


print("The first of the day")
the = opened()
check("nobody has made one yet: that is an answer, and no error", the.view(DAY) == (200, {"day": DAY, "mark": "", "songs": []}), the.view(DAY))
code, first = gives(the, MORNING)
check("the first device brings it, in its order", code == 200 and first["songs"] == MORNING and first["mark"] and told == [first["mark"]], first)
check("  the others find it", the.view(DAY) == (200, first))
check("one that came second gets that one, and nothing changes", gives(the, ANOTHER) == (200, first) and the.view(DAY)[1] == first and len(told) == 1)
check("the same one sent twice is the same one", gives(the, MORNING) == (200, first) and len(told) == 1)

print("Get a new one")
code, second = gives(the, ANOTHER, first["mark"])
check("takes the place of the one that it names", code == 200 and second["songs"] == ANOTHER and second["mark"] != first["mark"] and the.view(DAY)[1] == second and told[-1] == second["mark"], second)
check("pressed on two at once: the quicker one's counts, for both", gives(the, THIRD, first["mark"]) == (200, second) and the.view(DAY)[1] == second)
check("the same songs in another order are another mix", mix.mark_of(DAY, ["a", "b"]) != mix.mark_of(DAY, ["b", "a"]) != mix.mark_of("2027-01-03", ["b", "a"]))
marks = set()
the.view(DAY)
threads = [threading.Thread(target=lambda n=n: marks.add(gives(the, ["t%d" % n], second["mark"])[1]["mark"])) for n in range(20)]
for one in threads:
    one.start()
for one in threads:
    one.join()
check("twenty at once end with one", marks == {the.view(DAY)[1]["mark"]}, marks)
third = the.view(DAY)[1]

print("Days")
code, next_day = gives(the, THIRD, "", "2027-01-03")
check("one that travels brings the mix of a day that hasn't begun here", code == 200 and the.view("2027-01-03")[1]["songs"] == THIRD and the.view(DAY)[1] == third)
for what, day in (("two days ahead", "2027-01-04"), ("a year ahead", "2028-01-02"), ("two days ago", "2026-12-31"), ("no day there is", "2027-02-31"), ("a way out of a folder", "../../etc/x"),
                  ("nothing", ""), ("a day without its lines", "20270102"), ("a number", 20270102), ("no word at all", None)):
    check("%s is no day it can be" % what, the.view(day)[0] == 400 and gives(the, MORNING, "", day)[0] == 400, the.view(day))
now[0] += 86400
gives(the, MORNING, "", "2027-01-04")
check("the next day it can be somewhere too, and yesterday still is", sorted(the.days) == ["2027-01-02", "2027-01-03", "2027-01-04"])
now[0] += 86400
code, late = gives(the, ANOTHER, next_day["mark"], "2027-01-03")
check("a day that is over everywhere is let go of", code == 200 and sorted(the.days) == ["2027-01-03", "2027-01-04"], sorted(the.days))

print("Atlas is started again")
held, count = the.view("2027-01-03"), len(told)
the = opened()
check("it has them still", the.view("2027-01-03") == held and held[1] == late)
check("  and says which one was kept last", told[count:] == [late["mark"]], told[count:])
check("the file has song ids and days, and nothing else", json.load(open(FILE)) == {"v": 1, "days": the.days, "last": late["mark"]} and os.listdir(TMP) == ["daily-mix.json"], os.listdir(TMP))
for what, words in (("half a file", '{"v": 1, "days": {"2027-'), ("another file", "[]"), ("a day there isn't", '{"v": 1, "days": {"2027-02-31": ["s1"]}, "last": "x"}'), ("songs that are none", '{"v": 1, "days": {"2027-01-03": ["../x"]}, "last": "x"}')):
    open(FILE, "w").write(words)
    the, count = opened(), len(told)
    check("%s is as good as none" % what, the.view("2027-01-03")[1]["mark"] == "" and the.last == "" and len(told) == count)
check("  a device brings its mix back, and it has the mark it had: the others have nothing to do", gives(the, ANOTHER, "", "2027-01-03") == held)
if os.name == "posix" and os.getuid() != 0:
    os.chmod(TMP, 0o500)
    try:
        check("a disk that takes nothing: the mix holds all the same", gives(the, THIRD, late["mark"], "2027-01-03")[1]["songs"] == THIRD and the.view("2027-01-03")[1]["songs"] == THIRD)
        gives(the, MORNING, the.view("2027-01-03")[1]["mark"], "2027-01-03")
        check("  and it is said once", len(said) == 1 and "s1" not in said[0], said)
    finally:
        os.chmod(TMP, 0o700)

print("What is not as it should be")
the, before = opened(), open(FILE).read()
for what, body in (("nothing", None), ("a list", []), ("no songs", {"songs": []}), ("songs that are a word", {"songs": "s1"}), ("a song that is an address", {"songs": ["http://a/b"]}), ("a song that is a number", {"songs": [7]}),
                   ("a song with a title", {"songs": [{"id": "s1"}]}), ("a song twice", {"songs": ["s1", "s2", "s1"]}), ("over a hundred", {"songs": ["s%d" % n for n in range(101)]}), ("no word of what it replaces", {"instead": None})):
    body = dict({"day": "2027-01-03", "songs": MORNING, "instead": ""}, **body) if isinstance(body, dict) else body
    code, answer = the.post(body)
    check("%s is refused, in words" % what, code == 400 and list(answer) == ["error"], (code, answer))
check("and nothing of it was kept", open(FILE).read() == before)
shutil.rmtree(TMP, True)

print("Through Atlas's own server")
TMP = tempfile.mkdtemp(prefix="atlas-mix-")
os.makedirs(os.path.join(TMP, "atlas"))
os.environ.update(ATLAS_HOME=os.path.join(TMP, "atlas"), ATLAS_TMP=os.path.join(TMP, "tmp"), ATLAS_BEETS_DB=os.path.join(TMP, "library.db"), ATLAS_MUSIC_ROOT=TMP)
try:
    atlas = load("atlas")
except SyntaxError as e:
    print("  skipped: server/atlas.py needs a newer Python than %d.%d (%s)" % (sys.version_info[0], sys.version_info[1], e))
    shutil.rmtree(TMP, True)
    sys.exit(1 if bad else 0)
lines = []
atlas.log = lambda *what: lines.append(what)
httpd = ThreadingHTTPServer(("127.0.0.1", 0), atlas.Handler)
httpd.daemon_threads = True
threading.Thread(target=httpd.serve_forever, daemon=True).start()
today = str(atlas.MIX.today())


def ask(method, path, body=None, headers=None):
    con = http.client.HTTPConnection("127.0.0.1", httpd.server_address[1], timeout=40)
    con.request(method, "/atlas/api/" + path, None if body is None else json.dumps(body), headers or {})
    answer = con.getresponse()
    held = json.loads(answer.read())
    con.close()
    return answer.status, held


check("none yet", ask("GET", "daily-mix?day=" + today) == (200, {"day": today, "mark": "", "songs": []}))
ask("POST", "connect/now", {"device": "pc-00000001", "name": "PC", "kind": "windows", "takes": ["load"]})
rev, boot = [ask("GET", "connect?device=pc-00000001&wait=0")[1][what] for what in ("rev", "boot")]
heard = []
waits = threading.Thread(target=lambda: heard.append(ask("GET", "connect?device=pc-00000001&boot=%s&since=%d&wait=20" % (boot, rev))))
waits.start()
code, kept = ask("POST", "daily-mix", {"day": today, "songs": ["m%d" % n for n in range(30)], "instead": ""})
waits.join(10)
check("one is given, and found by the next", code == 200 and len(kept["songs"]) == 30 and ask("GET", "daily-mix?day=" + today) == (200, kept), (code, kept))
check("  and a device with an open question hears of it", bool(heard) and heard[0][1].get("mix") == kept["mark"], heard)
check("a day there isn't is refused", ask("GET", "daily-mix?day=yesterday")[0] == 400 and ask("GET", "daily-mix")[0] == 400)
check("what is no JSON is refused", ask("POST", "daily-mix", "x" * 20000)[0] == 400)
check("a page from elsewhere can't put one there", ask("POST", "daily-mix", {"day": today, "songs": ["x"], "instead": kept["mark"]}, {"Sec-Fetch-Site": "cross-site"})[0] == 403)
check("nothing of it is in the log", not lines, lines)
httpd.shutdown()
shutil.rmtree(TMP, True)
print("\n%s" % ("All good." if not bad else "%d WRONG: %s" % (len(bad), "; ".join(bad))))
sys.exit(1 if bad else 0)

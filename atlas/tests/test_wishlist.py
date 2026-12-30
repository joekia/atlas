"""The wishlist's deepcrate hand-off (server/atlas.py: dc_sync and the functions around it), against a fake deepcrate.

  python3 tests/test_wishlist.py

The fake behaves like deepcrate 0.1.29 where it matters: one download task per "Artist - Title", reused by any later
request with that name, and deleting a task also deletes the wishlist entry with that artist and title. Doctor's
files (intake.json, inbox/history.json), the Inbox, intake and slskd's complete folder are made up in a temporary
folder.
Standard library only.
"""
import importlib.util
import json
import os
import shutil
import sys
import tempfile
import time
import urllib.error
import urllib.parse

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TMP = tempfile.mkdtemp(prefix="atlas-wishlist-test-")
os.environ.update(ATLAS_HOME=os.path.join(TMP, "atlas"), ATLAS_DOCTOR_DIR=os.path.join(TMP, "doctor"),
                  ATLAS_REVIEW_DIR=os.path.join(TMP, "review"), ATLAS_SLSKD_DONE=os.path.join(TMP, "complete"),
                  ATLAS_INTAKE_DIR=os.path.join(TMP, "intake"))
for d in ("atlas", "doctor/inbox", "review", "complete", "intake"):
    os.makedirs(os.path.join(TMP, d))
spec = importlib.util.spec_from_file_location("atlas", os.path.join(ROOT, "server", "atlas.py"))
atlas = importlib.util.module_from_spec(spec)
try:
    spec.loader.exec_module(atlas)
except SyntaxError as e:
    print("  skipped: server/atlas.py needs a newer Python than %d.%d (%s)" % (sys.version_info[0], sys.version_info[1], e))
    sys.exit(0)

PASSED, FAILED = [], []
NOW = time.time()


def check(name, cond, detail=""):
    (PASSED if cond else FAILED).append(name)
    print("  %s %s%s" % ("ok  " if cond else "FAIL", name, "" if cond else "  " + str(detail)))


def iso(t):
    return time.strftime("%Y-%m-%dT%H:%M:%S.000Z", time.gmtime(t))


class FakeDeepcrate:
    def __init__(self):
        self.wishlist, self.tasks, self.n, self.calls = {}, {}, 0, []

    def new_id(self):
        self.n += 1
        return "id%d" % self.n

    def task(self, artist, title, status, at, folder=None):
        t = {"id": self.new_id(), "wishlistKey": "%s - %s" % (artist, title), "artist": artist, "album": title,
             "status": status, "queuedAt": iso(at), "startedAt": iso(at + 5),
             "completedAt": iso(at + 60) if status == "completed" else None,
             "slskdDirectory": "@@peer\\Music\\%s" % (folder or title)}
        self.tasks[t["id"]] = t
        return t

    def hourly_run(self):
        """deepcrate's downloader: every unprocessed entry gets the task with its name, old or new."""
        for e in self.wishlist.values():
            if e["processedAt"]:
                continue
            key = "%s - %s" % (e["artist"], e["title"])
            if not any(t["wishlistKey"] == key for t in self.tasks.values()):
                self.task(e["artist"], e["title"], "pending", time.time())
            e["processedAt"] = iso(time.time())

    def call(self, conf, method, path, body=None, timeout=20):
        self.calls.append((method, path, body))
        groups = {"completed": ("completed",), "failed": ("failed",),
                  "active": ("pending", "searching", "deferred", "pending_selection", "queued", "downloading")}
        if method == "GET" and path == "/api/v1/wishlist":
            return {"entries": list(self.wishlist.values())}
        if method == "POST" and path == "/api/v1/wishlist":
            e = next((x for x in self.wishlist.values() if (x["artist"], x["title"]) == (body["artist"], body["title"])), None)
            if not e:
                e = {"id": self.new_id(), "artist": body["artist"], "title": body["title"], "addedAt": iso(time.time()),
                     "processedAt": None}
                self.wishlist[e["id"]] = e
            return {"entry": e}
        if method == "DELETE" and path.startswith("/api/v1/wishlist/"):
            if self.wishlist.pop(path.rsplit("/", 1)[1], None) is None:
                raise urllib.error.HTTPError(path, 404, "not found", {}, None)
            return {}
        if method == "GET" and path.startswith("/api/v1/downloads/"):
            kind = path.split("/")[4].split("?")[0]
            ask = dict(urllib.parse.parse_qsl(path.split("?")[1]))
            newest = [t for t in reversed(list(self.tasks.values())) if t["status"] in groups[kind]]
            return {"items": newest[int(ask["offset"]):][:int(ask["limit"])]}
        if method == "DELETE" and path == "/api/v1/downloads":
            for tid in body["ids"]:
                t = self.tasks.pop(tid, None)
                if t:
                    for eid in [i for i, e in self.wishlist.items() if (e["artist"], e["title"]) == (t["artist"], t["album"])]:
                        del self.wishlist[eid]
            return {"success": len(body["ids"]), "failed": 0, "failures": []}
        if method == "POST" and path in ("/api/v1/downloads/retry", "/api/v1/wishlist/requeue"):
            return {}
        raise AssertionError("unexpected call %s %s" % (method, path))


dc = FakeDeepcrate()
atlas.dc_conf = lambda: {"url": "http://deepcrate.test", "user": "u", "password": "p"}
atlas.dc_call = dc.call
atlas.have_index = lambda: None
atlas.log = lambda *a: None


def want(artist, title, **kw):
    item, _ = atlas.wants_add(dict(kind="album", artist=artist, title=title, **kw))
    return item["id"]


def state(wid):
    return atlas.DC["states"].get(wid) or {}


def write_doctor(passed=(), held=(), imports=(), bundles=()):
    with open(os.path.join(TMP, "doctor", "inbox", "bundles.json"), "w") as f:
        json.dump({"v": 1, "bundles": list(bundles), "apart": {}}, f)
    with open(os.path.join(TMP, "doctor", "intake.json"), "w") as f:
        json.dump({"held": {h["id"]: h for h in held}, "passed": list(passed), "files": 0, "allowed": []}, f)
    with open(os.path.join(TMP, "doctor", "inbox", "history.json"), "w") as f:
        json.dump(list(imports), f)
    atlas._trail["key"] = None


def rec(name, artist, album, when, bad=0, total=10, rid="r1"):
    r = {"id": rid, "name": name, "from": "slskd", "when": when, "total": total, "bad": bad, "files": [],
         "artist": artist, "album": album}
    if not bad:
        r["to"] = "Review"
    return r


write_doctor()

print("A clean copy of an album deepcrate already downloaded once")
old = dc.task("The Black Keys", "El Camino", "completed", NOW - 3 * 86400)
w1 = want("The Black Keys", "El Camino", why="replace", ref="a210", source="doctor")
atlas.dc_sync()
check("the old finished download isn't shown as this one", state(w1).get("state") == "waiting", state(w1))
check("the old task is deleted so deepcrate searches again", old["id"] not in dc.tasks)
check("the clean copy is in deepcrate's wishlist", any(e["title"] == "El Camino" for e in dc.wishlist.values()))
dc.hourly_run()
atlas.dc_sync()
check("deepcrate makes a new task and the wishlist shows it", state(w1).get("state") == "searching", state(w1))

print("Following a finished download through Doctor")
t1 = next(t for t in dc.tasks.values() if t["album"] == "El Camino")
t1.update(status="completed", startedAt=iso(time.time()), completedAt=iso(time.time()))
atlas.dc_sync()
check("just finished, nothing from Doctor yet: checking", state(w1).get("state") == "checking", state(w1))
write_doctor(passed=[rec("El Camino", "The Black Keys", "El Camino", NOW - 3 * 86400)])
atlas.dc_sync()
check("an intake record from the earlier download doesn't count", state(w1).get("state") == "checking", state(w1))
write_doctor(held=[rec("El Camino", "The Black Keys", "El Camino", time.time(), bad=3, total=13)])
atlas.dc_sync()
check("damaged files: held, with the count", state(w1).get("state") == "held" and "3 of 13" in state(w1).get("label", ""), state(w1))
os.makedirs(os.path.join(TMP, "review", "El Camino"))
write_doctor(passed=[rec("El Camino", "The Black Keys", "El Camino", time.time())])
atlas.dc_sync()
check("passed the check and the folder is in the Inbox", state(w1).get("state") == "inbox", state(w1))
check("  with no 'Get another copy' while it waits for you", not state(w1).get("retry"), state(w1))
shutil.rmtree(os.path.join(TMP, "review", "El Camino"))
atlas.dc_sync()
check("taken out of the Inbox without an import: dropped", state(w1).get("state") == "dropped", state(w1))
write_doctor(passed=[rec("El Camino", "The Black Keys", "El Camino", time.time())],
             imports=[{"id": "h1", "at": time.time(), "name": "El Camino", "replaced": None,
                       "albums": [{"albumId": 311, "albumartist": "The Black Keys", "album": "El Camino"}]}])
atlas.dc_sync()
item = next(w for w in atlas.load_wants() if w["id"] == w1)
check("imported: the clean copy counts as got", (item.get("got") or {}).get("album") == "a311", item.get("got"))
view = next(w for w in atlas.wants_view()["items"] if w["id"] == w1)
check("  and the wishlist lists it as got", view["have"] == "a311", view)

print("Matching by folder name when the tags differ")
w2 = want("Beach House", "Bloom", why="replace", ref="a135", source="doctor")
atlas.dc_sync()
dc.hourly_run()
t2 = next(t for t in dc.tasks.values() if t["album"] == "Bloom")
t2.update(status="completed", startedAt=iso(time.time()), completedAt=iso(time.time()), slskdDirectory="@@p\\x\\BH - Bloom [FLAC]")
os.makedirs(os.path.join(TMP, "review", "BH - Bloom [FLAC]"))
write_doctor(passed=[rec("BH - Bloom [FLAC]", "", "", time.time())])
atlas.dc_sync()
check("untagged folder found by its slskd folder name", state(w2).get("state") == "inbox", state(w2))

print("A download Doctor never saw")
w3 = want("Aphex Twin", "Xylem Tube EP")
atlas.dc_sync()
dc.hourly_run()
t3 = next(t for t in dc.tasks.values() if t["album"] == "Xylem Tube EP")
t3.update(status="completed", startedAt=iso(time.time() - 7200), completedAt=iso(time.time() - 7000))
atlas.dc_sync()
check("finished two hours ago, no files anywhere: lost, with Get another copy",
      state(w3).get("state") == "lost" and state(w3).get("retry") == "Get another copy", state(w3))
check("  and it says no files came through", "No files came through" in state(w3).get("label", ""), state(w3))


def songs(folder, n, where="complete"):
    os.makedirs(os.path.join(TMP, where, folder), exist_ok=True)
    for i in range(n):
        open(os.path.join(TMP, where, folder, "%02d Song.flac" % (i + 1)), "w").close()
    open(os.path.join(TMP, where, folder, "cover.jpg"), "w").close()


print("A download slskd kept in its complete folder")
w5 = want("your best friend jippy", "BEAT TAPE 34.")
atlas.dc_sync()
dc.hourly_run()
t5 = next(t for t in dc.tasks.values() if t["album"] == "BEAT TAPE 34.")
t5.update(status="completed", startedAt=iso(time.time() - 3600), completedAt=iso(time.time() - 60), fileCount=34,
          slskdDirectory="@@tiraj\\complete\\YJWMY91Bk\\[2020] BEAT TAPE 34")
songs("[2020] BEAT TAPE 34", 22)
atlas.dc_sync()
check("a minute after deepcrate finished: still checking (slskd may be handing it on)", state(w5).get("state") == "checking", state(w5))
t5["completedAt"] = iso(time.time() - 600)
atlas.dc_sync()
check("22 of 34 files in slskd's folder: partial, with the counts",
      state(w5).get("state") == "partial" and "22 of 34" in state(w5).get("label", ""), state(w5))
check("  only songs count, not the cover", state(w5).get("got") == 22, state(w5))
check("  with Get another copy", state(w5).get("retry") == "Get another copy", state(w5))
songs("[2020] BEAT TAPE 34", 34)
atlas.dc_sync()
check("every file there but not handed on: stuck", state(w5).get("state") == "stuck", state(w5))
shutil.rmtree(os.path.join(TMP, "complete", "[2020] BEAT TAPE 34"))
t5["completedAt"] = iso(time.time() - 7200)
songs("[2020] BEAT TAPE 34", 34, where="intake")
atlas.dc_sync()
check("sent on and waiting in intake: checking, even hours later", state(w5).get("state") == "checking", state(w5))
shutil.rmtree(os.path.join(TMP, "intake", "[2020] BEAT TAPE 34"))
songs("Some Album/[2020] BEAT TAPE 34", 34, where="intake")
atlas.dc_sync()
check("  also when it sits one level down, as a disc folder does", state(w5).get("state") == "checking", state(w5))

print("Get another copy")
msg = atlas.wants_retry({"id": w3})
item = next(w for w in atlas.load_wants() if w["id"] == w3)
check("deletes the finished task", t3["id"] not in dc.tasks)
check("and sends the item again instead of requeueing an entry deepcrate dropped", not item.get("dc"), item)
atlas.dc_sync()
check("  sent again on the next pass", any(e["title"] == "Xylem Tube EP" for e in dc.wishlist.values()))

print("It's fine: the clean copy comes off the wishlist and deepcrate stops")
w4 = want("Radiohead", "Kid A", why="replace", ref="a36", source="doctor")
atlas.dc_sync()
dc.hourly_run()
t4 = next(t for t in dc.tasks.values() if t["album"] == "Kid A")
t4["status"] = "downloading"
atlas.dc_sync()
n = atlas.wants_remove({"ref": "a36"})
check("removed by the album's ref", n == 1 and not any(w["id"] == w4 for w in atlas.load_wants()))
check("the running download is queued to stop", t4["id"] in atlas.DC_STOP, atlas.DC_STOP)
atlas.dc_sync()
check("deepcrate's task is deleted", t4["id"] not in dc.tasks)
check("and its wishlist entry", not any(e["title"] == "Kid A" for e in dc.wishlist.values()))
check("ref only matches clean copies", atlas.wants_remove({"ref": "a999"}) == 0)

print("Still need it, on a clean copy that came in")
item, already = atlas.wants_add({"kind": "album", "artist": "The Black Keys", "title": "El Camino", "why": "replace", "ref": "a210"})
check("asks for another: got and the deepcrate link are cleared", already and not item.get("got") and not item.get("dc"), item)

print("The off switch: nothing goes to deepcrate, and what it hasn't finished comes back")
w5 = want("Slowdive", "Souvlaki")
atlas.dc_sync()
dc.hourly_run()
t5 = next(t for t in dc.tasks.values() if t["album"] == "Souvlaki")
t5["status"] = "downloading"
w6 = want("Can", "Tago Mago")
atlas.dc_sync()
dc.hourly_run()
t6 = next(t for t in dc.tasks.values() if t["album"] == "Tago Mago")
t6.update(status="completed", completedAt=iso(time.time()))
os.makedirs(os.path.join(TMP, "review", "Tago Mago"))
write_doctor(passed=[rec("Tago Mago", "Can", "Tago Mago", time.time())])
atlas.dc_sync()
check("before: one is downloading, one is in the Inbox", (state(w5).get("state"), state(w6).get("state")) == ("downloading", "inbox"), (state(w5), state(w6)))
atlas.wants_deepcrate({"on": False})
check("the switch is kept in the settings file", atlas.dc_paused() and atlas.settings().get("deepcrate_off") is True)
view = {w["id"]: w for w in atlas.wants_view()["items"]}
check("the list says so at once: the unfinished one has no download line, the finished one keeps its own",
      "dl" not in view[w5] and view[w6]["dl"]["state"] == "inbox" and atlas.wants_view()["deepcrate"]["paused"] is True, view[w5])
w7 = want("Broadcast", "Tender Buttons")
atlas.dc_sync()
check("the running download is stopped and its entry is gone", t5["id"] not in dc.tasks and not any(e["title"] == "Souvlaki" for e in dc.wishlist.values()))
check("the finished download is left alone and still followed", t6["id"] in dc.tasks and state(w6).get("state") == "inbox", state(w6))
check("a new item is not sent", not any(e["title"] == "Tender Buttons" for e in dc.wishlist.values()))
by_id = {w["id"]: w for w in atlas.load_wants()}
check("the items stay on the wishlist, and the one taken back forgets it was sent", w5 in by_id and w7 in by_id and not by_id[w5].get("dc"))
check("nothing kept back shows as waiting to go", not state(w5) and not state(w7), (state(w5), state(w7)))
try:
    atlas.wants_retry({"id": w6})
    check("Get another copy is refused while it is off", False)
except ValueError as e:
    check("Get another copy is refused while it is off", "switched off" in str(e), e)
atlas.wants_deepcrate({"on": True})
atlas.dc_sync()
check("switched on again: both go to deepcrate", {"Souvlaki", "Tender Buttons"} <= {e["title"] for e in dc.wishlist.values()}
      and not atlas.dc_paused() and "deepcrate_off" not in atlas.settings())

print("The settings file is never saved over by a read that failed (settings1)")
SF = atlas.SETTINGS_FILE
with open(SF, "w", encoding="utf-8") as f:
    json.dump({"contact": "qa contact", "listenbrainz": "qa_user"}, f)
atlas.wants_deepcrate({"on": False})
s1 = json.load(open(SF, encoding="utf-8"))
check("the switch joins what was there: the username and contact stay", s1 == {"contact": "qa contact", "listenbrainz": "qa_user", "deepcrate_off": True}, s1)
check("  the one before is kept beside it", json.load(open(atlas.SETTINGS_PREV, encoding="utf-8")) == {"contact": "qa contact", "listenbrainz": "qa_user"})
with open(SF, "w", encoding="utf-8") as f:
    f.write('{"contact": "qa contact", "listenbr')
try:
    atlas.wants_deepcrate({"on": True})
    check("a file Atlas can't read is not saved over", False)
except atlas.SettingsUnreadable as e:
    check("a file Atlas can't read is not saved over", open(SF, encoding="utf-8").read() == '{"contact": "qa contact", "listenbr' and "Nothing was lost" in str(e), e)
with open(SF, "w", encoding="utf-8") as f:
    f.write("[1, 2]")
try:
    atlas.change_settings(lambda x: x.update(a=1))
    check("  nor one that isn't settings at all", False)
except atlas.SettingsUnreadable:
    check("  nor one that isn't settings at all", open(SF, encoding="utf-8").read() == "[1, 2]")
import threading as _th
with open(SF, "w", encoding="utf-8") as f:
    json.dump({"listenbrainz": "qa_user"}, f)
ths = [_th.Thread(target=atlas.change_settings, args=((lambda k: (lambda x: x.__setitem__(k, True)))("k%d" % i),)) for i in range(12)]
[t.start() for t in ths]; [t.join() for t in ths]
s2 = json.load(open(SF, encoding="utf-8"))
check("twelve changes at once: none drops another", all(s2.get("k%d" % i) for i in range(12)) and s2["listenbrainz"] == "qa_user", s2)
print("A lost username comes back from listens.json at start")
with open(SF, "w", encoding="utf-8") as f:
    json.dump({"deepcrate_off": True}, f)
LF = atlas.LISTENS_FILE
had = open(LF, encoding="utf-8").read() if os.path.exists(LF) else None
with open(LF, "w", encoding="utf-8") as f:
    json.dump({"user": "qa_user", "rows": [], "count": 0}, f)
check("healed", atlas.settings_heal() is True and json.load(open(SF, encoding="utf-8")) == {"deepcrate_off": True, "listenbrainz": "qa_user"})
check("  only once: a username there already is left alone", atlas.settings_heal() is False)
with open(SF, "w", encoding="utf-8") as f:
    json.dump({"listenbrainz": ""}, f)
check("  a username cleared on purpose (\"\") stays cleared", atlas.settings_heal() is False and json.load(open(SF, encoding="utf-8")) == {"listenbrainz": ""})
if had is None:
    os.remove(LF)
else:
    with open(LF, "w", encoding="utf-8") as f:
        f.write(had)
os.remove(SF)
atlas.wants_deepcrate({"on": True})

print("One item held: his to find himself")
dc.hourly_run()
t7 = next(t for t in dc.tasks.values() if t["album"] == "Tender Buttons")
t7["status"] = "searching"
atlas.dc_sync()
held = atlas.wants_hold({"id": w7, "on": True})
check("the hold is on the item", held.get("hold") is True and next(w for w in atlas.load_wants() if w["id"] == w7).get("hold") is True)
atlas.dc_sync()
check("deepcrate stops looking for it", t7["id"] not in dc.tasks and not any(e["title"] == "Tender Buttons" for e in dc.wishlist.values()))
check("the others are untouched", any(e["title"] == "Souvlaki" for e in dc.wishlist.values()))
check("and it has no download line", "dl" not in next(w for w in atlas.wants_view()["items"] if w["id"] == w7))
item, _ = atlas.wants_add({"kind": "album", "artist": "Stereolab", "title": "Dots and Loops", "hold": True})
atlas.dc_sync()
check("an item added as held is never sent", item.get("hold") is True and not any(e["title"] == "Dots and Loops" for e in dc.wishlist.values()))
atlas.wants_hold({"id": w7, "on": False})
atlas.dc_sync()
check("let go again: it is sent", any(e["title"] == "Tender Buttons" for e in dc.wishlist.values())
      and not next(w for w in atlas.load_wants() if w["id"] == w7).get("hold"))
try:
    atlas.wants_hold({"id": "nope", "on": True})
    check("an unknown id is refused", False)
except ValueError:
    check("an unknown id is refused", True)

print("A download deleted in the Inbox instead of imported (Joey, Dec 24): his to find, and not searched for again")
TRASH = os.path.join(TMP, ".inbox-trash")


def item_of(wid):
    return next(w for w in atlas.load_wants() if w["id"] == wid)


def seen(wid):
    return next(w for w in atlas.wants_view()["items"] if w["id"] == wid)


def came(wid, path, files=("01 - Song.flac",), at=None):
    """deepcrate finished it, Doctor's check passed it, and its folder is in the Inbox."""
    w = item_of(wid)
    dc.hourly_run()
    t = next(t for t in dc.tasks.values() if t["album"] == w["title"])
    t.update(status="completed", startedAt=iso(time.time() - 5), completedAt=iso(time.time()), slskdDirectory="@@p\\Music\\" + path)
    folder = path.split("\\")[0]
    for f in files:
        os.makedirs(os.path.dirname(os.path.join(TMP, "review", folder, f)), exist_ok=True)
        open(os.path.join(TMP, "review", folder, f), "w").close()
    return t, rec(folder, w["artist"], w.get("album") or w["title"], time.time())


def trash(folder, rel=None):
    """What Doctor does with Trash this folder, or with the bin on one file's row."""
    b = os.path.join(TRASH, "%d %s" % (len(os.listdir(TRASH)) if os.path.isdir(TRASH) else 0, folder))
    os.makedirs(b)
    src = os.path.join(TMP, "review", folder, *(rel.split("/") if rel else []))
    shutil.move(src, os.path.join(b, os.path.basename(src)))
    with open(os.path.join(b, ".batch.json"), "w") as f:
        json.dump(dict({"origin": "file", "folder": folder, "rel": rel} if rel else {"origin": "inbox", "from": src}, created=time.time(), v=1), f)
    return b, src


w8 = want("Pixies", "Surfer Rosa")
atlas.dc_sync()
t8, r8 = came(w8, "[1988] Surfer Rosa")
write_doctor(passed=[r8])
atlas.dc_sync()
check("in the Inbox, on deepcrate's list", state(w8).get("state") == "inbox" and not item_of(w8).get("hold"), state(w8))
batch, src = trash("[1988] Surfer Rosa")
atlas.dc_sync()
check("deleted: on his list at the next look", item_of(w8).get("hold") is True and item_of(w8)["dropped"]["task"] == t8["id"], item_of(w8))
check("  and its line says what happened, without the task's number", seen(w8)["dl"]["state"] == "dropped"
      and "deleted from the Inbox" in seen(w8)["dl"]["label"] and "dropped" not in seen(w8), seen(w8))
n_calls = len(dc.calls)
atlas.wants_deepcrate({"on": False})
atlas.dc_sync()
atlas.wants_deepcrate({"on": True})
atlas.dc_sync()
dc.hourly_run()
atlas.dc_sync()
check("switching deepcrate off and on doesn't have it searched again", not any(m == "POST" and b["title"] == "Surfer Rosa" for m, _, b in dc.calls[n_calls:])
      and t8["id"] in dc.tasks and item_of(w8).get("hold") is True, dc.calls[n_calls:])
shutil.move(os.path.join(batch, os.path.basename(src)), src)
shutil.rmtree(batch)
atlas.dc_sync()
check("restored from the trash: back on deepcrate's list, in the Inbox", state(w8).get("state") == "inbox"
      and not item_of(w8).get("hold") and not item_of(w8).get("dropped"), (state(w8), item_of(w8), os.listdir(os.path.join(TMP, "review"))))
trash("[1988] Surfer Rosa")
atlas.dc_sync()
saved = dict(dc.tasks)
dc.tasks.pop(t8["id"])
atlas.dc_sync()
check("  it still says so when deepcrate has forgotten the download", seen(w8)["dl"]["state"] == "dropped", seen(w8))
dc.tasks.update(saved)
atlas.wants_hold({"id": w8, "on": False})
atlas.dc_sync()
check("Send to deepcrate: the deleted download is forgotten and another copy is looked for", t8["id"] not in dc.tasks
      and any(e["title"] == "Surfer Rosa" for e in dc.wishlist.values()) and not item_of(w8).get("hold"), item_of(w8))
dc.hourly_run()
atlas.dc_sync()
check("  and it stays with deepcrate", state(w8).get("state") == "searching" and not item_of(w8).get("hold"), state(w8))

w9 = want("Geese", "A Beautiful Memory")
atlas.dc_sync()
t9, r9 = came(w9, "A Beautiful Memory (2018)")
write_doctor(passed=[r9])
atlas.dc_sync()
atlas.wants_hold({"id": w9, "on": True})
batch, src = trash("A Beautiful Memory (2018)")
atlas.dc_sync()
shutil.move(os.path.join(batch, os.path.basename(src)), src)
shutil.rmtree(batch)
atlas.dc_sync()
check("one that was his already stays his after a Restore", item_of(w9).get("hold") is True and not item_of(w9).get("dropped"), item_of(w9))
atlas.wants_hold({"id": w9, "on": False})
atlas.dc_sync()
shutil.rmtree(src)
atlas.dc_sync()
check("a folder that went without the trash: not at the first look (an import may just be written down)",
      state(w9).get("state") == "dropped" and not item_of(w9).get("hold"), item_of(w9))
atlas.dc_sync()
check("  at the second one", item_of(w9).get("hold") is True, item_of(w9))

print("Songs that came one by one and were put together in the Inbox")
def song(title, **kw):
    return atlas.wants_add(dict(kind="song", artist="Aphex Twin", title=title, album="Drukqs", **kw))[0]["id"]


s1, s2, s3, s4 = song("Btoum-Roumada"), song("Kesson Dalek"), song("#19"), song("Nanou2")
atlas.dc_sync()
_, r1 = came(s1, "Drukqs (2001)\\Disc 3", ["Disc 3/07 - Btoum\u2010Roumada.flac"])
write_doctor(passed=[r1])
atlas.dc_sync()
check("a song from a Disc 3 folder is found under its album's folder, not called lost", state(s1).get("state") == "inbox", state(s1))
_, r2 = came(s2, "Kesson", ["Aphex Twin - Drukqs - 15 - Kesson Dalek.flac"])
_, r3 = came(s3, "nineteen", ["19 - 19.flac"])
_, r4 = came(s4, "Drukqs [Warp]", ["30 Nanou2.flac"])
one = os.path.join(TMP, "review", "Aphex Twin - Drukqs")
os.makedirs(one)
for folder in ("Drukqs (2001)", "Kesson", "nineteen", "Drukqs [Warp]"):
    for root, _, fs in os.walk(os.path.join(TMP, "review", folder)):
        for f in fs:
            shutil.move(os.path.join(root, f), os.path.join(one, f))
    shutil.rmtree(os.path.join(TMP, "review", folder))
book = {"name": "Aphex Twin - Drukqs", "gone": None, "pieces": [{"name": r["name"], "at": time.time(), "files": {}} for r in (r1, r2, r3, r4)]}
write_doctor(passed=[r1, r2, r3, r4], bundles=[book])
atlas.dc_sync()
check("each song is followed into the folder they are in now", [state(x).get("state") for x in (s1, s2, s3, s4)] == ["inbox"] * 4,
      [state(x) for x in (s1, s2, s3, s4)])
trash("Aphex Twin - Drukqs", "Aphex Twin - Drukqs - 15 - Kesson Dalek.flac")
atlas.dc_sync()
check("one song deleted out of it: that one is his, the others aren't",
      [bool(item_of(x).get("hold")) for x in (s1, s2, s3, s4)] == [False, True, False, False], [item_of(x) for x in (s1, s2, s3, s4)])
open(os.path.join(one, "19 - Other.flac"), "w").close()
trash("Aphex Twin - Drukqs", "19 - Other.flac")
atlas.dc_sync()
check("  a number in a file's name isn't the song called #19", not item_of(s3).get("hold"), item_of(s3))
write_doctor(passed=[r1, r2, r3, r4], bundles=[dict(book, gone=time.time())],
             imports=[{"id": "h9", "at": time.time(), "name": "Aphex Twin - Drukqs", "replaced": None,
                       "albums": [{"albumId": 464, "albumartist": "Aphex Twin", "album": "Drukqs"}]}])
shutil.rmtree(one)
atlas.dc_sync()
check("imported as one album: every song of it says so, and the deleted one stays his",
      [state(x).get("state") for x in (s1, s2, s3, s4)] == ["imported", "dropped", "imported", "imported"] and item_of(s2).get("hold") is True,
      [state(x) for x in (s1, s2, s3, s4)])
write_doctor(passed=[r1, r2, r3, r4], bundles=[dict(book, gone=time.time()), dict(book, pieces=[{"name": "Later", "at": time.time(), "files": {}}])])
os.makedirs(one)
trash("Aphex Twin - Drukqs")
os.makedirs(one)
atlas.dc_sync()
check("the whole of it deleted: they are all his, also when a later folder has the same name",
      all(item_of(x).get("hold") for x in (s1, s2, s3, s4)), [state(x) for x in (s1, s2, s3, s4)])

print("Get all of a playlist: what it asked for stays together, up to one import (Joey, Dec 29)")
LISTS = os.path.join(TMP, "atlas", "playlists")
os.makedirs(LISTS)


def lists(**named):
    with open(os.path.join(LISTS, "apple.json"), "w") as f:
        json.dump({"source": "Apple Music", "playlists": [{"id": pid, "name": name, "items": [{"artist": a, "title": t, "album": al} for a, t, al in songs]}
                                                         for pid, (name, songs) in named.items()]}, f)
    atlas._pl_cache["sig"] = None


def told(pid):
    return next((b for b in atlas.wants_view()["bundles"] if b["id"] == "pl-" + pid), None)


def counts(pid):
    b = told(pid) or {}
    return [b.get(k) for k in ("of", "came", "coming", "failed")]


def wished(title):
    return next((w for w in atlas.load_wants() if w["title"] == title), {})


def arrives(title, folder, files=("01 - Song.flac",)):
    """The song is in the Inbox, under this folder."""
    t, r = came(wished(title)["id"], folder, files)
    ROADS.append(r)
    write_doctor(passed=ROADS)
    return t


ROADS = []
ROAD = [("Can", "Vitamin C", "Ege Bamyasi"), ("Can", "Spoon", "Ege Bamyasi"), ("Neu!", "Hallogallo", "Neu!"), ("Cluster", "Hollywood", "Zuckerzeit")]
lists(road=("Road", ROAD), night=("Night", [("Neu!", "Hallogallo", "Neu!"), ("Harmonia", "Watussi", "Musik von Harmonia")]))
check("nothing was asked for: no bundles", atlas.wants_view()["bundles"] == [])
before = atlas.wants_add({"kind": "song", "artist": "Cluster", "title": "Hollywood"})[0]["id"]
first = atlas.playlist_wish("road")
check("Get all puts the missing ones there, and counts the one that was wished for before as part of it", first["added"] == 3 and counts("road") == [4, 0, 4, 0], (first, told("road")))
check("  its name, no list in Navidrome, no folders yet", told("road")["name"] == "Road" and told("road")["nd"] is None and told("road")["keys"] == [], told("road"))
check("  a wish by itself doesn't say so", all("batch" not in w for w in atlas.wants_view()["items"]) and len(wished("Spoon")["batch"]) == 1)
again = atlas.playlist_wish("road")
check("pressed twice: the same bundle, and no song a second time", again["added"] == 0 and counts("road") == [4, 0, 4, 0]
      and len([w for w in atlas.load_wants() if w["title"] == "Spoon"]) == 1, again)
other = atlas.playlist_wish("night")
check("a song in two playlists is one wish, in both", other["added"] == 1 and counts("night") == [2, 0, 2, 0] and counts("road")[0] == 4 and set(wished("Hallogallo")["batch"]) == {"road", "night"}, wished("Hallogallo"))

atlas.dc_sync()
arrives("Vitamin C", "Ege Bamyasi (1972)")
atlas.dc_sync()
key = atlas.inbox_key("Ege Bamyasi (1972)")
check("one came: its folder by Doctor's name for it", told("road")["keys"] == [key] and counts("road") == [4, 0, 3, 0], told("road"))
check("  the wish itself doesn't name folders", all("folders" not in (w.get("dl") or {}) for w in atlas.wants_view()["items"]))
arrives("Spoon", "Ege Bamyasi (1972)", ["02 - Spoon.flac"])
arrives("Hallogallo", "Neu! - Neu!")
atlas.dc_sync()
check("two songs in one folder: one folder, two songs", told("road")["keys"] == [key, atlas.inbox_key("Neu! - Neu!")] and counts("road") == [4, 0, 1, 0], told("road"))
check("the folder of the shared song is in both", told("night")["keys"] == [atlas.inbox_key("Neu! - Neu!")] and counts("night") == [2, 0, 1, 0], told("night"))

atlas.DC_KICK.clear()
atlas.wants_view()
quiet = atlas.DC_KICK.is_set()
later = time.time() + 5
os.utime(os.path.join(TMP, "doctor", "intake.json"), (later, later))
atlas.wants_view()
check("Doctor did something since the last look: Atlas looks again at once, and only then", not quiet and atlas.DC_KICK.is_set())
os.utime(os.path.join(TMP, "doctor", "intake.json"))
atlas.DC_KICK.clear()

was = {k: atlas.DC[k] for k in ("states", "ok", "checked")}
atlas.DC.update(states={}, ok=None, checked=None)
check("Atlas has just started: it doesn't know yet, and says that", atlas.wants_view()["bundles"] is None)
atlas.DC.update(ok=False, checked=time.time())
check("  also while deepcrate doesn't answer", atlas.wants_view()["bundles"] is None)
atlas.dc_sync()
check("  after a look it is all there again", told("road")["keys"] == [key, atlas.inbox_key("Neu! - Neu!")] and counts("road") == [4, 0, 1, 0], (was, told("road")))

next(t for t in dc.tasks.values() if t["album"] == "Hollywood").update(status="failed", errorMessage="No results")
atlas.dc_sync()
check("one isn't found: it is counted as that, and the rest can go in", counts("road") == [4, 0, 0, 1] and len(told("road")["keys"]) == 2, told("road"))
write_doctor(passed=ROADS, imports=[{"id": "h20", "at": time.time(), "name": "Neu! - Neu!", "replaced": None, "albums": [{"albumId": 7, "albumartist": "Neu!", "album": "Neu!"}]}])
shutil.rmtree(os.path.join(TMP, "review", "Neu! - Neu!"))
atlas.dc_sync()
check("one of its folders was imported: it came, before the library lists it", counts("road") == [4, 1, 0, 1] and told("road")["keys"] == [key], told("road"))
trash("Ege Bamyasi (1972)", "02 - Spoon.flac")
atlas.dc_sync()
check("one song thrown out of a folder: his to find, and no longer part of it", counts("road") == [3, 1, 0, 1] and told("road")["keys"] == [key], told("road"))
atlas.wants_deepcrate({"on": False})
check("deepcrate switched off: what is here stays, what it was looking for isn't on its way", counts("road") == [2, 1, 0, 0] and told("night") is None, (told("road"), told("night")))
atlas.wants_deepcrate({"on": True})

real = atlas.have_index
atlas.have_index = lambda: {"at": {atlas.fold("Can") + "|" + atlas.norm_title("Vitamin C"): "t1"}, "rec": {}, "t": {}, "rg": {}, "alb": {}, "nd": {}}
atlas.dc_sync()
check("the song came another way meanwhile: it came, and its folder is still in the bundle", counts("road")[:2] == [3, 2] and told("road")["keys"] == [key], told("road"))
trash("Ege Bamyasi (1972)")
atlas.dc_sync()
check("  with that folder gone nothing is left to import: no bundle", told("road") is None and not wished("Vitamin C").get("hold"), told("road"))
atlas.have_index = real

lists(night=("Late at night", [("Neu!", "Hallogallo", "Neu!"), ("Harmonia", "Watussi", "Musik von Harmonia")]))
dc.hourly_run()
atlas.dc_sync()
check("the playlist has another name since", told("night")["name"] == "Late at night", told("night"))
with open(os.path.join(TMP, "atlas", "nd-playlists.json"), "w") as f:
    json.dump({"playlists": [{"key": "night", "since": "s", "songs": []}]}, f)
with open(os.path.join(TMP, "doctor", "nd-playlists.json"), "w") as f:
    json.dump({"playlists": {"night": {"since": "s", "id": "nd-9", "name": "Late at night"}}}, f)
check("  imported: Navidrome's id of it, for its cover", told("night")["nd"] == "nd-9", told("night"))
with open(os.path.join(TMP, "doctor", "nd-playlists.json"), "w") as f:
    json.dump({"playlists": {"night": {"since": "s", "id": "nd-9", "gone": "x"}}}, f)
check("  deleted in Navidrome: none", told("night")["nd"] is None, told("night"))
lists()
check("  gone altogether: it goes on under the last name it had", told("night") and told("night")["name"] == "Night", told("night"))

lists(road=("Road", ROAD), day=("Day", [("Faust", "Krautrock", "Faust IV"), ("Cluster", "Hollywood", "Zuckerzeit")]))
undone = atlas.playlist_wish("day")
check("a third list, with a song that is in the first", undone["added"] == 1 and set(wished("Hollywood")["batch"]) == {"road", "day"}, wished("Hollywood"))
atlas.wants_remove({"ids": undone["ids"]}, undo=True)
check("undone: its own songs go, the song that was there stays without its mark, the first list is as it was", told("day") is None and not wished("Krautrock")
      and wished("Hollywood")["id"] == before and set(wished("Hollywood")["batch"]) == {"road"}, wished("Hollywood"))
atlas.wants_remove({"id": wished("Hallogallo")["id"]})
check("a song taken off by hand leaves it, and the rest stays together", set(wished("Watussi")["batch"]) == {"night"} and counts("night")[0] == 1, told("night"))
many = [("Tangerine Dream", "Part %d" % n, "Tapes") for n in range(200)]
lists(big=("Big", many))
check("200 songs at once", atlas.playlist_wish("big")["added"] == 200 and counts("big") == [200, 0, 200, 0], told("big"))
atlas.wants_remove({"ids": [w["id"] for w in atlas.load_wants() if w["artist"] == "Tangerine Dream"]}, undo=True)
check("  and undone again", told("big") is None and not any("big" in (w.get("batch") or {}) for w in atlas.load_wants()))

ROADS = []
write_doctor()
lists(love=("Love", [("X", "Song 2", "Love"), ("X", "Bonus Two", "Love")]))
atlas.playlist_wish("love")
atlas.dc_sync()
arrives("Song 2", "two", ["02.flac"])
arrives("Bonus Two", "two", ["07.flac"])
atlas.dc_sync()
write_doctor(passed=ROADS, imports=[{"id": "h", "at": time.time() + 1, "name": "two", "replaced": None, "stayed": ["Bonus Two"],
                                     "albums": [{"albumId": 7, "albumartist": "X", "album": "Love"}]}])
atlas.dc_sync()
check("a merge left one of two songs behind: that one still waits in the Inbox", counts("love") == [2, 1, 0, 0] and told("love")["keys"] == [atlas.inbox_key("two")], told("love"))
lists(a=("A", [("Y", "Shared", "Z"), ("Y", "Only A", "Z")]), b=("B", [("Y", "Shared", "Z"), ("Y", "Only B", "Z")]))
undone, _ = atlas.playlist_wish("a"), atlas.playlist_wish("b")
atlas.wants_remove({"ids": undone["ids"]}, undo=True)
check("Undo of one playlist leaves the song that another one asked for too", counts("b") == [2, 0, 2, 0] and told("a") is None and not wished("Only A"), (told("a"), told("b")))

many = [dc.task("Somebody", "Old %d" % n, "completed", time.time() - 9e6) for n in range(1100)]
known = atlas.dc_tasks(atlas.dc_conf())
check("deepcrate has more than 500 finished downloads: all of them are known, the oldest too", all(t["wishlistKey"] in known for t in many), len(known))
for t in many:
    del dc.tasks[t["id"]]

print("Nothing old about")
fresh = {"status": "completed", "queuedAt": iso(NOW + 100), "startedAt": iso(NOW + 100), "completedAt": iso(NOW + 200)}
sent = {"dc": {"id": "x", "sent": iso(NOW)}, "added": iso(NOW - 10)}
check("a task that finished after the item was sent is this one", not atlas.task_is_old(fresh, sent))
check("a running task is never old", not atlas.task_is_old(dict(fresh, status="downloading", queuedAt=iso(NOW - 9999)), sent))
check("a finished task is old for an item not sent yet", atlas.task_is_old(fresh, {"added": iso(NOW)}))

print("A MusicBrainz ID in the quick add")
RG, REL, REC, ART, NONE = ("6f08439c-805d-4590-952b-4bf4e8447f88", "632db411-6199-4033-aea7-7e75fdd9c65f",
                           "11111111-2222-4333-8444-555555555555", "99999999-2222-4333-8444-555555555555",
                           "00000000-2222-4333-8444-555555555555")
CREDIT = [{"name": "Lewis Del Mar", "joinphrase": ""}]
GROUP = {"id": RG, "title": "AUGUST", "first-release-date": "2020-08-21", "primary-type": "Album", "secondary-types": [], "artist-credit": CREDIT}
MB = {"release-group/" + RG: GROUP,
      "release/" + REL: {"id": REL, "title": "AUGUST", "artist-credit": CREDIT, "release-group": GROUP},
      "recording/" + REC: {"id": REC, "title": "Rosalie (CH. II)", "length": 201000, "artist-credit": CREDIT, "first-release-date": "2020-06-10",
                           "releases": [{"title": "AUGUST", "status": "Official", "date": "2020-08-21", "release-group": {"id": RG, "primary-type": "Album"}}]},
      "artist/" + ART: {"id": ART, "name": "Lewis Del Mar", "type": "Group", "country": "US", "disambiguation": "", "life-span": {"begin": "2014"}}}
asked = []


def fake_mb(url):
    key = url.split("/ws/2/", 1)[1].split("?")[0]
    asked.append(url.split("/ws/2/", 1)[1])
    if key not in MB:
        raise urllib.error.HTTPError(url, 404, "Not Found", {}, None)
    return MB[key]


atlas.mb_fetch = fake_mb


def find(q, kind="album"):
    return atlas.api_mb_search({"q": [q], "kind": [kind]})


os.makedirs(atlas.MBS_DIR, exist_ok=True)
with open(os.path.join(atlas.MBS_DIR, atlas.hashlib.sha1(RG.encode("utf-8")).hexdigest() + ".json"), "w") as f:
    f.write("[]")                               # what Atlas kept when the same text was only searched for as a name
code, r = find(RG)
check("an album's ID gives that album, whatever a name search for the same text kept", code == 200 and [(x["mbid"], x["title"], x["artist"], x["year"], x["type"]) for x in r["results"]]
      == [(RG, "AUGUST", "Lewis Del Mar", "2020", "album")], r)
code, r = find(REL)
check("a release's ID gives the album it is a pressing of", [(x["mbid"], x["title"], x["artist"]) for x in r["results"]] == [(RG, "AUGUST", "Lewis Del Mar")], r)
check("it asked for the credits with it", any(a.startswith("release/" + REL + "?inc=release-groups+artist-credits") for a in asked), asked)
code, r = find("https://musicbrainz.org/release/%s/cover-art" % REL.upper())
check("a musicbrainz.org link works too", [x["mbid"] for x in r["results"]] == [RG], r)
n = len(asked)
find(RG)
check("the answer is kept, like a search", len(asked) == n)
code, r = find(REC)
check("a song's ID under Albums says it is a song", code == 200 and r["results"] == [] and r.get("is") == "song", r)
code, r = find(REC, "song")
check("and under Songs gives the song", [(x["mbid"], x["title"], x["artist"], x["album"], x["rg"], x["length"]) for x in r["results"]]
      == [(REC, "Rosalie (CH. II)", "Lewis Del Mar", "AUGUST", RG, 201)], r)
code, r = find("https://musicbrainz.org/artist/" + ART, "album")
check("an artist's link under Albums says it is an artist", r["results"] == [] and r.get("is") == "artist", r)
code, r = find(ART, "artist")
check("and under Artists gives the artist", [(x["mbid"], x["name"], x["begin"]) for x in r["results"]] == [(ART, "Lewis Del Mar", "2014")], r)
code, r = find(NONE)
check("an ID MusicBrainz doesn't have gives nothing", code == 200 and r["results"] == [] and "is" not in r, r)
item, _ = atlas.wants_add({"kind": "album", "artist": "Lewis Del Mar", "title": "AUGUST", "mbid": RG})
code, r = find("https://musicbrainz.org/release-group/" + RG + "?x=1")
check("the row says when it is already on the wishlist", r["results"] and r["results"][0].get("wanted") == item["id"], r)


def busy(url):
    raise urllib.error.HTTPError(url, 503, "busy", {}, None)


atlas.mb_fetch = busy
code, r = find("77777777-2222-4333-8444-555555555555")
check("MusicBrainz being busy is an error, not 'no such ID'", code == 503 and "busy" in r.get("error", ""), (code, r))

shutil.rmtree(TMP, ignore_errors=True)
print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)

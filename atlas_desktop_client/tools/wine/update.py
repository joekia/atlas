"""ATLAS for Windows takes a new version of itself, in Wine, from a pretend GitHub: one that is not built yet, one that does not
start, one that does, and one that starts and never gets as far as a page that works, after which the one before comes back. The
programs are ATLAS as it is, but for two things nas-try-windows.sh changed in them: where they look for updates, and whose
signature they believe. The page of the last one was kept from saying that it works. Called by update.sh.

What it can't show: Windows' own tar.exe, which tar.c stands in for, and what a virus scanner makes of a new program."""
import glob
import hashlib
import http.server
import json
import os
import shutil
import subprocess
import sys
import threading
import time
import urllib.parse
import zipfile

sys.path.insert(0, "/tools/wine")
from page import Page

os.chdir("/wine/updates")
log = open("/wine/out/update.log", "w")
wrong = 0
user = next(one for one in glob.glob(os.environ["WINEPREFIX"] + "/drive_c/users/*") if os.path.basename(one) != "Public")
PROGRAM = os.environ["PROGRAM_NAME"]
place = f"{user}/AppData/Local/Programs/{PROGRAM.removesuffix('.exe')}/{PROGRAM}"
# What this one takes, and what the one beside it takes.
CHANNELS = [("local.atlas.desktop", "updates"), ("local.atlas.canary", "canary")]
(ID, BRANCH), OTHER = CHANNELS if PROGRAM == "ATLAS.exe" else CHANNELS[::-1]
CALLED = "Update" if PROGRAM == "ATLAS.exe" else "Canary"
files = {}
asked_for = []
sum_of = lambda held: hashlib.sha256(held).hexdigest()


def is_(what, so, found=""):
    global wrong
    wrong += not so
    print("ok   " if so else "WRONG", what if so else f"{what}: {found}", flush=True)


class GitHub(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        asked = urllib.parse.urlparse(self.path)
        branch = urllib.parse.parse_qs(asked.query).get("ref", [""])[0]
        name = asked.path.removeprefix("/repos/joekia/atlas/contents/")
        asked_for.append(name)
        held = files.get((branch, name))
        if self.headers["Authorization"] != "Bearer github_pat_11AB_x":
            held = None
        mark = held and f'"{sum_of(held)}"'
        self.send_response(404 if held is None else 304 if self.headers["If-None-Match"] == mark else 200)
        body = held if held and self.headers["If-None-Match"] != mark else b""
        if mark:
            self.send_header("ETag", mark)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


def publish(number, native, program=None, instead={}, to=(ID, BRANCH)):
    """`instead`: files that take the place of a page's. The pages of an update are the ones its app was built with."""
    pages = {}
    for path in glob.glob("/ui/**", recursive=True):
        if os.path.isfile(path):
            name = os.path.relpath(path, "/ui")
            held = open(instead.get(name, path), "rb").read()
            pages[name] = sum_of(held)
            files[(to[1], f"files/{sum_of(held)}")] = held
    built = None
    if program:
        with zipfile.ZipFile("new.zip", "w", zipfile.ZIP_STORED) as pack:
            pack.write(program, PROGRAM)
        held = open("new.zip", "rb").read()
        built = {"branch": "windows-build", "path": f"ATLAS-windows-{number}.zip", "sha256": sum_of(held)}
        files[("windows-build", built["path"])] = held
    words = json.dumps({"app": to[0], "format": 1, "number": number, "made": "2026-12-26T12:00:00-05:00", "commit": "abc1234",
                        "title": f"Update {number}", "version": f"9.{number}.0", "native": native, "pages": pages, "mac": None, "windows": built})
    open("said", "w").write(words)
    subprocess.run(["openssl", "pkeyutl", "-sign", "-rawin", "-inkey", "key.pem", "-in", "said", "-out", "signed"], check=True)
    files[(to[1], "update.json")] = json.dumps({"update": words, "signature": open("signed", "rb").read().hex()}).encode()


threading.Thread(target=http.server.ThreadingHTTPServer(("127.0.0.1", 4580), GitHub).serve_forever, daemon=True).start()
os.makedirs(os.path.dirname(place))
shutil.copy("old.exe", place)
same = lambda one, other: sum_of(open(one, "rb").read()) == sum_of(open(other, "rb").read())
call = lambda name, given="{}": page.js(f"window.__TAURI__.core.invoke('{name}', {given})")
READY = "typeof byId === 'function' && document.readyState === 'complete' && byId('sign-in').checkVisibility()"


def comes_to(state, seconds=60):
    """Until the updates stand like that. Gives back how they stand then."""
    until = time.time() + seconds
    while time.time() < until:
        told = call("update")
        if told["state"] == state:
            break
        time.sleep(0.3)
    return told


def is_gone(seconds=40):
    """No ATLAS runs, nor a browser of one."""
    until = time.time() + seconds
    while time.time() < until:
        if subprocess.run(["pgrep", "-f", r"ATLAS( Canary)?\.exe"], capture_output=True).returncode:
            return True
        time.sleep(0.3)
    return False


is_("the two are not the same program", not same("old.exe", "new.exe"))
publish(1, "trial-new")
publish(9, "trial-new", to=OTHER)
app = subprocess.Popen(["wine", place], stdout=log, stderr=log)
page = Page()
is_("ATLAS opens from its folder", page.wait(READY, 60))
call("update_key", "{ key: 'github_pat_11AB_x' }")
told = comes_to("building")
is_("it knows of a new version that is not built yet", told["state"] == "building" and told["newest"]["number"] == 1, told)

publish(2, "trial-new", "broken.exe")
call("update_check")
told = comes_to("trouble")
is_("one that does not start is not taken, and Settings says so", told["state"] == "trouble" and "does not start on this PC" in (told["why"] or ""), told)
is_("and ATLAS is still the one it was", same(place, "old.exe"))

publish(3, "trial-new", "new.exe")
call("update_check")
told = comes_to("app")
is_("the next one is fetched, unpacked and tried, and waits for ATLAS to close", told["state"] == "app", told)
is_("until then nothing has changed place", same(place, "old.exe"))
is_("the note says that it is there, and which one", page.wait("byId('bar-update').classList.contains('is-on')", 5) and page.js("byId('bar-update-new').textContent") == f"9.3.0 · {CALLED} 3", page.js("byId('bar-update').textContent"))
page.js("byId('bar-update-open').click()")
is_("its panel opens", page.wait("byId('ask').open && document.querySelector('.update-icon').naturalWidth > 0", 5) and page.js("document.querySelector('.update-new').textContent") == f"9.3.0 · {CALLED} 3")
time.sleep(1)
page.shot("/wine/out/update-panel.png")
try:
    page.js("void document.querySelector('.ask-update button').click()")
except EOFError:
    pass
try:
    app.wait(40)
except subprocess.TimeoutExpired:
    pass
is_("Update closes it", app.poll() is not None)
is_("the new one is in its place", same(place, "new.exe"))
kept = [one for one in glob.glob(f"{user}/AppData/Roaming/{ID}/updates/**", recursive=True) if os.path.isfile(one) and os.path.getsize(one) == os.path.getsize("old.exe")]
is_("and the old one is kept, as the way back", any(same(one, "old.exe") for one in kept), kept)
page = Page()
is_("the new one opens by itself", page.wait(READY, 60))
told = comes_to("current")
is_("it still has the key for GitHub, and nothing is new to it", told["state"] == "current" and told["newest"]["number"] == 3, told)
is_("it knows its own number, and says nothing about an update", told["running"] == 3 and told["ready"] is None and not page.js("byId('bar-update').classList.contains('is-on')"), told)
time.sleep(3)
page.shot("/wine/out/update-new.png")
try:
    page.js("void window.__TAURI__.core.invoke('window_key', { name: 'close' })")
except EOFError:
    pass
is_gone()
app = subprocess.Popen(["wine", place], stdout=log, stderr=log)
page = Page()
is_("and it opens again the next time", page.wait(READY, 60) and same(place, "new.exe"))

# ---- One that starts, and never says that it works
first_runs = f"{user}/AppData/Roaming/{ID}/updates/app/first-runs.json"


def starts():
    try:
        return json.load(open(first_runs))
    except OSError:
        return None


is_("a version that works is no longer watched", starts() is None, starts())
# Its pages are the ones it was built with. With others that work it would take those, and stay.
publish(4, "trial-bad", "bad.exe", {"updates.js": "bad.js"})
call("update_check")
told = comes_to("app")
is_("the next version is ready too", told["state"] == "app", told)
try:
    page.js("void window.__TAURI__.core.invoke('update_restart')")
except EOFError:
    pass
app.wait(40)
page = Page()
is_("it opens, for the first time", page.wait(READY, 60) and same(place, "bad.exe"))
time.sleep(6)
is_("its page does not say that it works, and that is written down", starts() == {"native": "trial-bad", "starts": 1}, starts())
try:
    page.js("void window.__TAURI__.core.invoke('window_key', { name: 'close' })")
except EOFError:
    pass
is_("it is closed", is_gone())
app = subprocess.Popen(["wine", place], stdout=log, stderr=log)
page = Page()
is_("it opens for the second time", page.wait(READY, 60) and same(place, "bad.exe") and starts() == {"native": "trial-bad", "starts": 2}, starts())
# This time it is not closed: it breaks off, and leaves its browser behind.
app.kill()
app.wait(20)
time.sleep(2)
app = subprocess.Popen(["wine", place], stdout=log, stderr=log)
try:
    app.wait(40)
except subprocess.TimeoutExpired:
    pass
is_("opened for the third time it ends by itself", app.poll() == 0, app.poll())
is_("the one before is back in its place", same(place, "new.exe"))
page = Page()
is_("and opens by itself", page.wait(READY, 60))
told = comes_to("current")
is_("it has its key, and knows of the version that it left", told["state"] == "current" and told["newest"]["number"] == 4, told)
time.sleep(3)
is_("it is not watched", starts() is None, starts())
call("update_check")
time.sleep(3)
fetched = asked_for.count("ATLAS-windows-4.zip")
is_("the version that did not work is not fetched again", fetched == 1 and call("update")["state"] == "current", fetched)
publish(5, "trial-mended", "old.exe")
call("update_check")
told = comes_to("app")
is_("but the one after it is", told["state"] == "app" and "ATLAS-windows-5.zip" in asked_for, told)
try:
    page.js("void window.__TAURI__.core.invoke('window_key', { name: 'close' })")
except EOFError:
    pass
is_("and it is put in place when ATLAS is closed, which stays closed", is_gone() and same(place, "old.exe"))
print("--", "all as it should be" if not wrong else f"{wrong} wrong")
sys.exit(bool(wrong))

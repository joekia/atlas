"""ATLAS for Windows takes a new version of itself, in Wine, from a pretend GitHub: one that is not built yet, one that does not
start, and one that does. Both programs are ATLAS as it is, but for two things nas-try-windows.sh changed in them: where they
look for updates, and whose signature they believe. Called by update.sh.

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
place = f"{user}/AppData/Local/Programs/ATLAS/ATLAS.exe"
files = {}
sum_of = lambda held: hashlib.sha256(held).hexdigest()


def is_(what, so, found=""):
    global wrong
    wrong += not so
    print("ok   " if so else "WRONG", what if so else f"{what}: {found}", flush=True)


class GitHub(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        asked = urllib.parse.urlparse(self.path)
        branch = urllib.parse.parse_qs(asked.query).get("ref", [""])[0]
        held = files.get((branch, asked.path.removeprefix("/repos/joekia/atlas/contents/")))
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


def publish(number, native, program=None):
    pages = {}
    for path in glob.glob("/ui/**", recursive=True):
        if os.path.isfile(path):
            held = open(path, "rb").read()
            pages[os.path.relpath(path, "/ui")] = sum_of(held)
            files[("updates", f"files/{sum_of(held)}")] = held
    built = None
    if program:
        with zipfile.ZipFile("new.zip", "w", zipfile.ZIP_STORED) as pack:
            pack.write(program, "ATLAS.exe")
        held = open("new.zip", "rb").read()
        built = {"branch": "windows-build", "path": f"ATLAS-windows-{number}.zip", "sha256": sum_of(held)}
        files[("windows-build", built["path"])] = held
    words = json.dumps({"app": "local.atlas.desktop", "format": 1, "number": number, "made": "2026-12-26T12:00:00-05:00", "commit": "abc1234",
                        "title": f"Update {number}", "native": native, "pages": pages, "mac": None, "windows": built})
    open("said", "w").write(words)
    subprocess.run(["openssl", "pkeyutl", "-sign", "-rawin", "-inkey", "key.pem", "-in", "said", "-out", "signed"], check=True)
    files[("updates", "update.json")] = json.dumps({"update": words, "signature": open("signed", "rb").read().hex()}).encode()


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


is_("the two are not the same program", not same("old.exe", "new.exe"))
publish(1, "trial-new")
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
try:
    page.js("void window.__TAURI__.core.invoke('update_restart')")
except EOFError:
    pass
try:
    app.wait(40)
except subprocess.TimeoutExpired:
    pass
is_("Restart closes it", app.poll() is not None)
is_("the new one is in its place", same(place, "new.exe"))
kept = [one for one in glob.glob(f"{user}/AppData/Roaming/local.atlas.desktop/updates/**", recursive=True) if os.path.isfile(one) and os.path.getsize(one) == os.path.getsize("old.exe")]
is_("and the old one is kept, as the way back", any(same(one, "old.exe") for one in kept), kept)
page = Page()
is_("the new one opens by itself", page.wait(READY, 60))
told = comes_to("current")
is_("it still has the key for GitHub, and nothing is new to it", told["state"] == "current" and told["newest"]["number"] == 3, told)
time.sleep(3)
page.shot("/wine/out/update-new.png")
try:
    page.js("void window.__TAURI__.core.invoke('window_key', { name: 'close' })")
except EOFError:
    pass
time.sleep(4)
app = subprocess.Popen(["wine", place], stdout=log, stderr=log)
page = Page()
is_("and it opens again the next time", page.wait(READY, 60) and same(place, "new.exe"))
try:
    page.js("void window.__TAURI__.core.invoke('window_key', { name: 'close' })")
except EOFError:
    pass
try:
    app.wait(20)
except subprocess.TimeoutExpired:
    app.kill()
print("--", "all as it should be" if not wrong else f"{wrong} wrong")
sys.exit(bool(wrong))

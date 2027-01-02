"""Walks through ATLAS for Windows as it really runs, in Wine: signs in to a throwaway Navidrome, plays, presses the keys of its
window, opens it twice. Leaves pictures in /wine/out. Called by walk.sh.

What it can't show, because Wine has none of it: Windows' panel for what plays, its places on the screen, the taskbar, and how
fast it is."""
import os
import subprocess
import sys
import time

sys.path.insert(0, "/tools/wine")
from page import Page

os.chdir("/wine/app")
log = open("/wine/out/walk.log", "w")
wrong = 0


def start():
    return subprocess.Popen(["wine", os.environ["PROGRAM_NAME"]], stdout=log, stderr=log)


def is_(what, so, found=""):
    global wrong
    wrong += not so
    print("ok   " if so else "WRONG", what if so else f"{what}: {found}", flush=True)


def ends(what, seconds=20):
    try:
        return what.wait(seconds)
    except subprocess.TimeoutExpired:
        return None


READY = "typeof byId === 'function' && typeof newsIsOpen === 'function' && document.readyState === 'complete'"
app = start()
page = Page()
shot = lambda name: page.shot(f"/wine/out/walk-{name}.png")
text = lambda name: page.js(f"byId('{name}').textContent")
call = lambda name, given="{}": page.js(f"window.__TAURI__.core.invoke('{name}', {given})")
size = lambda: page.js("[innerWidth, innerHeight]")


def key(name):
    code = {"F11": 122}[name]
    for kind in ("keyDown", "keyUp"):
        page.ask("Input.dispatchKeyEvent", type=kind, key=name, code=name, windowsVirtualKeyCode=code)


def hand(*does):
    """The pointer of the pretend screen itself, which Windows gives to whichever window lies there. `page.click` is the page's alone."""
    subprocess.run(["xdotool", *map(str, does)], check=True)


def close():
    try:
        page.js("void window.__TAURI__.core.invoke('window_key', { name: 'close' })")
    except EOFError:
        pass


# ---- Opening and signing in
is_("ATLAS opens on its sign-in", page.wait(f"{READY} && byId('sign-in').checkVisibility()", 60))
is_("Windows' keys stand in the top row", page.wait("byId('window-keys').checkVisibility()"))
is_("it says that Windows' Credential Manager keeps the password", "Credential Manager" in text("kept-in"), text("kept-in"))
is_("it is the first run since Windows was started", call("first_run") is True)
shot("1-sign-in")
for field, words in (("#address", "http://127.0.0.1:4533"), ("#user", "admin"), ("#password", "testpass")):
    page.write(field, words)
page.click("#sign-in-go")
is_("it signs in", page.wait("byId('library').checkVisibility()", 30), text("sign-in-said"))
time.sleep(6)
page.js("newsIsOpen() && shutNews()")
time.sleep(1.5)
shot("2-home")

# ---- The library, and the window
page.click("#go-library")
is_("the library has its covers", page.wait("[...document.querySelectorAll('#view img.cover')].filter((one) => one.complete && one.naturalWidth > 1).length > 5"))
time.sleep(1)
shot("3-library")
bars = page.js("[...document.querySelectorAll('*')].filter((one) => one.offsetWidth - one.clientWidth > 8 && one.scrollHeight > one.clientHeight + 1 && /auto|scroll/.test(getComputedStyle(one).overflowY)).map((one) => one.id || one.className)")
is_("scroll bars lie over the page, as on the Mac, and take no room from it", bars == [], bars)
opened = size()
page.click("#window-enlarge")
is_("the key enlarges the window", page.wait("innerWidth === 1600") and call("window_keys")["large"], size())
shot("4-large")
page.click("#window-enlarge")
is_("and gives it back its size", page.wait(f"innerWidth === {opened[0]} && innerHeight === {opened[1]}"), size())
is_("the window in front has bright keys", not page.js("byId('window-keys').classList.contains('is-behind')"))
hand("mousemove", *page.js("(() => { const { x, y, width, height } = byId('window-enlarge').getBoundingClientRect(); return [screenX + x + width / 2, screenY + y + height / 2].map(Math.round); })()"))
is_("Windows has the pointer over the key that enlarges, and says so", page.wait("byId('window-enlarge').classList.contains('is-pointed')", 5))
hand("click", 1)
is_("a press of the hand there enlarges it too", page.wait("innerWidth === 1600"), size())
hand("mousemove", 700, 600)
is_("and it knows when the pointer has left", page.wait("!byId('window-enlarge').classList.contains('is-pointed')", 5))
page.click("#window-enlarge")
page.wait(f"innerWidth === {opened[0]}")
key("F11")
is_("F11 takes the whole screen", page.wait("innerHeight === 1000") and call("window_keys")["whole"], size())
key("F11")
is_("and gives it back", page.wait(f"innerHeight === {opened[1]}") and not call("window_keys")["whole"], size())

page.js("window.STAYS = true")
hand("key", "F5")
time.sleep(2)
is_("F5 does not load the page anew", page.js("window.STAYS === true"))

# ---- Playing, through exclusive mode
page.write("#search", "Long Way Round")
page.click("#search-go")
is_("the search finds the album's songs", page.wait("[...document.querySelectorAll('#view .track-title')].length > 1"), page.js("document.querySelector('#view').innerText.slice(0, 200)"))
play = lambda name: page.js(f"[...document.querySelectorAll('#view .track-title')].find((one) => one.textContent === '{name}').click()")
at = lambda: text("time-at")
play("First Light")
is_("a song plays, and the bar says that it is bit-perfect", page.wait("byId('mode').textContent === 'Bit-perfect'", 15), f"{text('readout')} | {text('mode')} | {text('engine-readout')}")
print("      ", text("readout"), "|", text("engine-readout"))
shot("5-playing")
page.click("#play")
time.sleep(1.5)
stood = at()
time.sleep(2)
is_("a pause stands still", at() == stood, f"{stood}, then {at()}")
page.click("#play")
time.sleep(3)
is_("and it goes on, bit-perfect as before", at() != stood and text("mode") == "Bit-perfect", f"{at()} | {text('mode')} | {text('engine-readout')}")

# The keys under its picture in the taskbar. Wine has no taskbar: a press is what Windows would send for one.
name = os.environ["PROGRAM_NAME"].removesuffix(".exe")
under = lambda place: subprocess.run(["wine", "/tmp/taskbar.exe", name, str(place)]).returncode
is_("Play in the taskbar makes it stand", under(1) == 0 and page.wait("!isGoing()", 5), at())
is_("and go on", under(1) == 0 and page.wait("isGoing()", 5), at())
now = page.js("current().title")
is_("Next goes to the song after it", under(2) == 0 and page.wait(f"current().title !== '{now}'", 5), page.js("current().title"))
is_("and Previous comes back", under(0) == 0 and page.wait(f"current().title === '{now}'", 5), page.js("current().title"))
call("sound_alone", "{ on: false }")
play("Second Wind")
is_("with exclusive mode off it says that Windows mixes", page.wait("/Second Wind/.test(byId('bar').textContent) && byId('mode').textContent !== 'Bit-perfect' && /is off in Settings/.test(byId('engine-readout').textContent)", 15), f"{text('mode')} | {text('engine-readout')}")
print("      ", text("readout"), "|", text("engine-readout"))
call("sound_alone", "{ on: true }")
page.click("#go-settings")
is_("Settings has the switch for exclusive mode", page.wait("byId('set-sound-alone').checkVisibility()"))
page.js("byId('set-sound-alone').scrollIntoView({ block: 'center' })")
time.sleep(1)
shot("6-settings")

# ---- The headphones and the backup. There is no Atlas here, so a backup can't run: what is tried is Windows' part of it.
heads = call("headphones")
is_("the headphones can be corrected for the output that Windows names", bool(heads["output"]) and heads["on"] is None and len(heads["can"]) == 2, heads)
is_("a choice is kept, and None takes it back", call("headphones_pick", "{ to: 'airpods-max' }")["on"] == "airpods-max" and call("headphones_pick", "{ to: null }")["on"] is None)
there = lambda: subprocess.run(["xdotool", "search", "--onlyvisible", "--name", "Choose where the backup goes"], capture_output=True, text=True).stdout.split()
is_("the key for it can be pressed", page.wait("!byId('backup-folder').disabled"))
page.js("tauri.core.invoke('backup_pick').then((told) => (window.PICKED = JSON.stringify(told)), (why) => (window.PICKED = 'refused: ' + why)); true")
asks = next((True for _ in range(20) if there() or time.sleep(0.5)), False)
is_("the key opens Windows' own panel for a folder", asks, [page.js("window.PICKED || 'still open'"), subprocess.run("for w in $(xdotool search --onlyvisible --name .); do xdotool getwindowname $w; done", shell=True, capture_output=True, text=True).stdout.split("\n")])
subprocess.run(["import", "-window", "root", "/wine/out/walk-6-panel.png"])
for window in there():
    subprocess.run(["xdotool", "windowfocus", "--sync", window, "key", "Escape"])
is_("closed without a folder nothing is chosen, and nothing is wrong", page.wait("!byId('set-backup-now').querySelector('.is-wrong')") and not there() and call("backup")["folder"] is None, call("backup"))
told = call("backup_folder", "{ path: 'C:\\\\windows\\\\temp' }")
is_("a folder has the name of its drive and what is free there", told["folder"]["here"] and told["folder"]["free_bytes"] > 1e6 and "C:" in told["folder"]["name"], told["folder"])
page.js("backupDoes()")
time.sleep(1)
page.js("byId('set-backup-folder').scrollIntoView({ block: 'center' })")
time.sleep(1)
shot("6-backup")
call("backup_folder", "{ path: null }")

# ---- A speaker of the house, over AirPlay: a pretend one, on this network that leads nowhere
page.js("byId('toggle-devices').click()")
is_("a speaker that takes AirPlay comes into Devices by itself", page.wait("byId('devices').innerText.includes('Pretend Kitchen')", 12), page.js("byId('devices').innerText"))
page.click("#next")
page.wait("/First Light/.test(byId('bar').textContent) && playingAt() > 2", 20)
was, name = at(), text("engine-readout")
page.js("window.PLACES = []; window.LOOKS = setInterval(() => PLACES.push([performance.now() / 1000, playingAt()]), 50)")
page.js("[...document.querySelectorAll('#devices .device-take')].find((key) => key.textContent.includes('Pretend Kitchen'))?.click()")
is_("a press on it, and its own loudness is there", page.wait("document.querySelector('.device-loud input')?.value === '35'"), page.js("byId('devices').innerText"))
is_("the song that plays goes on over there, and the bar doesn't call it bit-perfect", page.wait("byId('engine-readout').textContent.includes('AirPlay')", 12) and text("mode") != "Bit-perfect",
    f"{was}, then {at()} | {text('mode')} | {name}, then {text('engine-readout')} | {page.js('soundTold.said')}")
time.sleep(4)
page.js("clearInterval(LOOKS)")
# How far the place that is shown strays from the clock: nothing jumps, and nothing stands.
OFF = "(() => { const off = PLACES.map(([when, at]) => at - when); return Math.max(...off) - Math.min(...off); })()"
SEEN = "PLACES.filter(([, at], nth) => !nth || at !== PLACES[nth - 1][1]).map(([when, at]) => `${(when - PLACES[0][0]).toFixed(2)}: ${at.toFixed(2)}`).join(', ')"
is_("its place went on all the while", float(page.js(OFF)) < 0.6, f"it strayed {page.js(OFF)} s: {page.js(SEEN)}")
print("      ", text("readout"), "|", text("engine-readout"))
shot("6-airplay")
page.click("#play")
time.sleep(1)
stood = at()
time.sleep(2)
is_("a pause stands still there too", at() == stood, f"{stood}, then {at()}")
page.click("#play")
time.sleep(3)

# Joey, Dec 30, 2026, of the Mac: "Switching tabs (i.e., from album to playlist) causes a disconnect and immediate switch to playing
# through Macbook Speakers". Here every page is opened while the speaker plays, the settings too, and the speakers are looked for
# once more meanwhile. Then another song is played from a page.
OVER_THERE = "byId('engine-readout').textContent.includes('AirPlay')"
page.js("window.PLACES = []; window.ASTRAY = []; window.LOOKS = setInterval(() => (PLACES.push([performance.now() / 1000, playingAt()]), " + OVER_THERE + " || ASTRAY.push(here.kind)), 50)")
tabs = page.js("[...byId('top').querySelectorAll('nav button')].filter((key) => key.checkVisibility()).map((key) => key.id)")
for tab in tabs:
    page.js(f"byId('{tab}').click()")
    time.sleep(1.2)
page.js("go({ kind: 'history' })")
time.sleep(1.2)
page.js("openSettings()")
looked = page.wait("window.__TAURI__.core.invoke('sound_out').then((told) => told.looks)", 40)
time.sleep(3)
page.js("closeSettings()")
time.sleep(1)
page.js("clearInterval(LOOKS)")
is_("the speaker plays on while every page is opened, and the speakers are looked for again", len(tabs) > 4 and looked and page.js("ASTRAY.length") == 0 and float(page.js(OFF)) < 0.6,
    f"{tabs} | looked: {looked} | {page.js('ASTRAY.join()')} | it strayed {page.js(OFF)} s | {text('engine-readout')}")
page.write("#search", "Long Way Round")
page.click("#search-go")
page.wait("[...document.querySelectorAll('#view .track-title')].length > 1")
play("Second Wind")
is_("a song that is played from another page goes to the speaker too", page.wait("/Second Wind/.test(byId('bar').textContent) && playingAt() > 2 && " + OVER_THERE, 20), f"{at()} | {text('engine-readout')}")
page.js("byId('devices').checkVisibility() || byId('toggle-devices').click()")
page.wait("[...document.querySelectorAll('#devices .device-take')].some((key) => key.textContent.includes('What the system plays through'))")
page.js("window.PLACES = []; window.LOOKS = setInterval(() => PLACES.push([performance.now() / 1000, playingAt()]), 50)")
page.js("[...document.querySelectorAll('#devices .device-take')].find((key) => key.textContent.includes('What the system plays through'))?.click()")
is_("a press brings the same song back to this PC", page.wait("!byId('engine-readout').textContent.includes('AirPlay')", 12), text("engine-readout"))
time.sleep(2)
page.js("clearInterval(LOOKS)")
is_("and its place went on all the while", float(page.js(OFF)) < 0.6, f"it strayed {page.js(OFF)} s: {page.js(SEEN)}")
page.js("byId('toggle-devices').click()")
page.write("#search", "Long Way Round")
page.click("#search-go")
page.wait("[...document.querySelectorAll('#view .track-title')].length > 1")
play("First Light")
is_("and the next song stays on this PC", page.wait("/First Light/.test(byId('bar').textContent) && playingAt() > 2 && !byId('engine-readout').textContent.includes('AirPlay')", 20), f"{at()} | {text('engine-readout')}")
play("Second Wind")
page.wait("/Second Wind/.test(byId('bar').textContent) && playingAt() > 1")

# ---- The mini player
page.click("#toggle-pop")
time.sleep(4)
mini = Page("mini")
is_("the mini player opens with the song", mini.wait("/Second Wind/.test(document.getElementById('mini-song').textContent)"), mini.js("document.body.textContent.trim()"))
mini.shot("/wine/out/walk-7-mini.png")
SIDES = "[innerWidth, innerHeight, outerWidth, outerHeight, screenX, screenY]"
there = mini.js("[1600 - screenX - innerWidth, 1000 - screenY - innerHeight]")
is_("in the bottom right corner of the screen", there == [24, 24], [there, mini.js(SIDES)])
# The page is all of the window. What is more would be a white frame.
subprocess.run(["import", "-window", "root", "/wine/out/walk-7-mini-around.png"])
there = subprocess.run(["xdotool", "search", "--onlyvisible", "--name", "ATLAS mini player", "getwindowgeometry", "--shell"], capture_output=True, text=True).stdout
is_("with no frame around it", mini.js(SIDES)[:4] == [380, 104, 380, 104] and "WIDTH=380\nHEIGHT=104\n" in there, [mini.js(SIDES), there])
mini.js("document.getElementById('mini-turn').click()")
time.sleep(1.5)
is_("nor in its other form", mini.js(SIDES)[:4] == [300, 416, 300, 416] and mini.js("[1600 - screenX - innerWidth, 1000 - screenY - innerHeight]") == [24, 24], mini.js(SIDES))
mini.js("document.getElementById('mini-turn').click()")
time.sleep(1.5)
# The design refresh: both windows open anew in the other look, and back again, while the song plays on.
IN_LOOK = "document.readyState === 'complete' && typeof refreshOn !== 'undefined' && refreshOn === %s && [...document.styleSheets].some((one) => one.href?.includes('refresh/look.css')) === %s"
was = float(page.js("playingAt()"))
page.js("setTimeout(() => setRefresh(true)); true")
time.sleep(1)
is_("the new look comes on in the large window", page.wait(f"{IN_LOOK % ('true', 'true')} && byId('library').checkVisibility()", 30))
is_("and in the mini player by itself", mini.wait(IN_LOOK % ("true", "true"), 15), mini.js("document.head.innerHTML"))
is_("the song played on all the while", page.wait(f"/Second Wind/.test(byId('bar').textContent) && playing.goes && playingAt() > {was}", 15), [was, page.js("[byId('bar').innerText, playing.goes, playingAt()]")])
# Its pages, in the web view of Windows itself: nothing beside the window, nothing under the player bar's keys, and the tabs in
# one row. The first press may only end the opening.
FITS = """(() => {
  const tabs = [...document.querySelectorAll('.wish-tabs .past-view')].filter((one) => one.checkVisibility()).map((one) => Math.round(one.getBoundingClientRect().top));
  const bar = byId('bar').getBoundingClientRect();
  return document.documentElement.scrollWidth <= innerWidth && bar.bottom <= innerHeight && bar.right <= innerWidth && new Set(tabs).size < 2;
})()"""
for at, name in enumerate(["library", "playlists", "favorites", "inbox", "settings"]):
    page.js(f"byId('go-{name}').click()")
    if at == 0:
        time.sleep(4)
        page.js(f"byId('go-{name}').click()")
    time.sleep(2.5)
    is_(f"in the new look {name} fits its window", page.js(FITS), page.js("[document.documentElement.scrollWidth, innerWidth, [...document.querySelectorAll('.wish-tabs .past-view')].map((one) => one.getBoundingClientRect().top)]"))
    shot(f"7-new-look-{name}")
page.js("byId('go-settings').click()")
page.js("setTimeout(() => setRefresh(false)); true")
time.sleep(1)
is_("and it goes again in both", page.wait(f"{IN_LOOK % ('false', 'false')} && byId('library').checkVisibility()", 30) and mini.wait(IN_LOOK % ("false", "false"), 15))
close()
time.sleep(2)
is_("closing the large window leaves the mini player there", app.poll() is None and mini.js("true"))
second = start()
is_("opening ATLAS again ends by itself", ends(second) == 0, second.returncode)
is_("and brings the large window back", page.wait("document.visibilityState === 'visible'", 10))
mini.js("setTimeout(() => document.getElementById('mini-close').click()); true")
time.sleep(2)

# ---- Closing, and opening again
STANDS = "[screenX, screenY, innerWidth, innerHeight]"
stood = page.js(STANDS)
page.click("#window-enlarge")
page.wait("innerWidth === 1600")
close()
is_("the key closes ATLAS", ends(app) is not None)
time.sleep(3)
app = start()
page = Page()
is_("opened again it is still signed in", page.wait(f"{READY} && byId('library').checkVisibility()", 60))
is_("and has the song that played last", page.wait("/Second Wind/.test(byId('bar').textContent)", 15), page.js("byId('bar').innerText"))
is_("it knows that it ran before, and the map's opening does not play", call("first_run") is False)
shot("8-again")
is_("its window is as large as it was left", page.wait("innerWidth === 1600"), size())
page.click("#window-enlarge")
is_("and goes back to the size and the place it had", page.wait(f"String({STANDS}) === '{','.join(map(str, stood))}'"), [stood, page.js(STANDS)])
close()
ends(app)

# ---- After a start of the computer
subprocess.run(["wineserver", "-k"])
subprocess.run(["wineserver", "-w"])
app = start()
page = Page()
is_("when Windows was started anew it is the first run again", page.wait(READY, 60) and call("first_run") is True)
close()
ends(app)
print("--", "all as it should be" if not wrong else f"{wrong} wrong")
sys.exit(bool(wrong))

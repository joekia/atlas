"""The Lab page: three drafts of the new home (app/js/lab.js), beside the current home, not instead of it.

  python3 tests/test_lab.py

What has to stay true while the drafts are out:
- lab.js is loaded everywhere the other scripts are (the page, the build's list, the NAS loader's list);
- #lab, #lab-a, #lab-b and #lab-c reach it, and the plain address still opens the current home;
- its colours are grey (the songs are the only colour), from black at the top to paper white at the end;
- the shapes are laid out, and plays counted, in the ways a real library needs (see docs/history/lab1-NOTES.md);
- it loads nothing from the internet.
Standard library only.
"""
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PASSED, FAILED = [], []


def check(name, ok, detail=""):
    (PASSED if ok else FAILED).append(name)
    print(("  ok   " if ok else "  FAIL ") + name + ("" if ok or not detail else "  -> " + str(detail)))


def read(*parts):
    return open(os.path.join(ROOT, *parts), encoding="utf-8").read()


lab, core, home, real = read("app", "js", "lab.js"), read("app", "js", "core.js"), read("app", "js", "home.js"), read("app", "js", "real.js")
page, css, build = read("app", "index.html"), read("app", "css", "atlas.css"), read("tools", "build.py")

print("\n== The Lab page is loaded wherever the others are")
tags = re.findall(r'<script src="js/(\w+)\.js"></script>', page)
check("the page loads lab.js after home.js and before main.js", "lab" in tags and tags.index("home") < tags.index("lab") < tags.index("main"), tags)
own = [x.strip().strip("'") for x in re.search(r"OWN_JS = \[([^\]]+)\]", build).group(1).split(",")]
nas = [x.strip().strip("'") for x in re.search(r"const SCRIPTS = \[([^\]]+)\]", real).group(1).split(",")]
check("the build copies it", "lab" in own, own)
check("the NAS loader's list matches the build's", nas == [n for n in own if n != "sample"], nas)
check("the page's own list matches the build's", tags == own, (tags, own))

print("\n== Addresses")
m = re.search(r"\[(/\^lab[^,]+), 'lab'\]", core)
check("core.js has a route for the Lab", bool(m))
route = re.compile(m.group(1).strip("/").replace("\\\\", "\\")) if m else None
for path, want in (("lab", None), ("lab-a", "a"), ("lab-b", "b"), ("lab-c", "c")):
    got = route.match(path) if route else None
    check("#%s opens it" % path, bool(got) and got.group(1) == want, got and got.groups())
check("#lab-d and #label do not", route is not None and not route.match("lab-d") and not route.match("label"))
check("the plain address is still the current home", "[/^(?:home)?$/, 'home']" in core and "A.pages.home = {" in home)
check("the current home links to the drafts", 'href="#lab"' in home)
check("the Lab registers itself as a page", "A.pages.lab = {" in lab and "theme: 'void'" in lab)

print("\n== Three drafts on one switch")
shapes = re.search(r"const SHAPES = \{(.*?)\n  \};", lab, re.S)
check("drafts a, b and c are named", bool(shapes) and re.findall(r"^\s+([abc]): \{ name:", shapes.group(1), re.M) == ["a", "b", "c"])
check("each has its own formation", "const P = { a: pSys, b: pGlobe, c: pField };" in lab)
check("the switch does not reload the page (the address is replaced, not navigated)", "history.replaceState(history.state, '', '#lab-' + id)" in lab)
check("reduced motion skips the opening and the drift", "intro = still ? 1 : 0" in lab and "if (A.reduced)" in lab)

print("\n== Grey, black to paper")
block = css[css.index("lab: three drafts of the new home"):]
check("the night and paper colour sets exist", "[data-time='void'] {" in block and "[data-time='paper'] {" in block)
tinted = []
for line in block.splitlines():
    if any(k in line for k in ("--bad", "--warn", "--ok")):
        continue                                    # the three status colours are allowed to be colours
    for h in re.findall(r"#([0-9A-Fa-f]{6})\b", line):
        r, g, b = int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16)
        if max(r, g, b) - min(r, g, b) > 12:
            tinted.append("#" + h)
check("every colour in the Lab's styles is a grey", not tinted, tinted)
ink = re.search(r"const INK = \[(\d+), (\d+), (\d+)\], GROUND = '#([0-9A-Fa-f]{6})'", lab)
check("the canvas ink and ground are greys", bool(ink) and len({ink.group(1), ink.group(2), ink.group(3)}) == 1 and len({ink.group(4)[0:2], ink.group(4)[2:4], ink.group(4)[4:6]}) == 1)
check("songs keep their genre colours", "const famPal = db.families.map(([, hex]) => hexRgb(hex));" in lab)

print("\n== Holds up with a real library (lab2)")
# A real sound map is long, thin and bunched up, most songs are recent, and Navidrome's play count is mostly zero.
check("the big shapes lay songs out by the map's two widest directions, spread out",
      "const spread = (vals) =>" in lab and "Math.atan2(mv[i], mu[i])" in lab and "fx[i] = mu[i] * XW" in lab
      and "Math.atan2(gz[i], gx[i])" not in lab)
check("a busy decade gets a wider band", "inRing.map((r) => Math.sqrt(r.length))" in lab)
check("plays come from the listening history where it knows more", "plays: playsOf," in lab
      and "Math.max(t.plays || 0, heard.by.get(t) || 0)" in lab)
check("sizes and heights go by the logarithm of plays", "Math.log1p(pl[i]) / Math.log1p(maxPlays)" in lab
      and "tracks[i].plays / maxPlays" not in lab)
check("the week is counted back from the newest listen, for the pick and for the song's facts",
      lab.count("from = weekStart()") == 2 and "S.now - 7 * DAY" not in lab)
check("the log says so when Doctor can't be reached", "if (D && D.offline) p('doctor', 'not answering');" in lab)

print("\n== Nothing from the internet")
check("lab.js names no outside address", not re.search(r"https?://", lab))
check("the Lab's styles name no outside address", not re.search(r"https?://|url\(", block))

print()
print("%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)

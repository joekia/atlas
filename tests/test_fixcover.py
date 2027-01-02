"""fixcover and fixanimcover ask instead of guessing (scripts/fixcover.py, cover_upgrade.py, animated_cover.py).

  python3 tests/test_fixcover.py

An album and its deluxe edition share most of a name but not a cover. `fixanimcover portal` used to do both of
Joey's Balu Brigada albums ("Portal" and "Portal (The Otherside)") and gave both the same animated cover, because
the name matched both and the Apple lookup dropped the text in brackets. Now the command asks which album, and
which Apple Music edition. Here the library is two folders in a temp dir, Apple Music and the Cover Art Archive are
stood in for, and the answers are typed by the test. Nothing is fetched. Standard library only.
"""
import contextlib
import importlib.util
import io
import json
import os
import shutil
import subprocess
import sys
import tempfile
import types

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
for name in ("requests", "am_hls_fix"):
    if name == "am_hls_fix" or importlib.util.find_spec(name) is None:
        stub = types.ModuleType(name)
        stub.Session = lambda: types.SimpleNamespace(headers={})
        sys.modules[name] = stub


def load(name):
    spec = importlib.util.spec_from_file_location(name, os.path.join(ROOT, "scripts", name + ".py"))
    mod = importlib.util.module_from_spec(spec)
    sys.modules[name] = mod
    spec.loader.exec_module(mod)
    return mod


ac = load("animated_cover")
fc = load("fixcover")
cu = load("cover_upgrade")

PASSED, FAILED = [], []


def check(name, cond, detail=""):
    (PASSED if cond else FAILED).append(name)
    print("  %s %s%s" % ("ok  " if cond else "FAIL", name, "" if cond else "  " + str(detail)[:600]))


# ---------- a made-up Apple Music, Cover Art Archive and library ----------
JPG = b"\xff\xd8\xff"
REG, DLX = "111", "222"
CATALOG = {      # in the order Apple lists them: the deluxe edition first, which is how both albums got its cover
    DLX: {"name": "Portal (The Otherside)", "artistName": "Balu Brigada", "releaseDate": "2026-12-04", "trackCount": 16, "moves": True},
    REG: {"name": "Portal", "artistName": "Balu Brigada", "releaseDate": "2025-08-29", "trackCount": 12, "moves": True},
    "900": {"name": "Solo", "artistName": "One Edition", "releaseDate": "2020-01-01", "trackCount": 9, "moves": True},
    "801": {"name": "Weezer (Blue Album)", "artistName": "Weezer", "releaseDate": "1994-05-10", "trackCount": 10, "moves": False},
    "802": {"name": "Weezer (Green Album)", "artistName": "Weezer", "releaseDate": "2001-05-15", "trackCount": 10, "moves": True},
    "701": {"name": "Mirror", "artistName": "Twice Named", "releaseDate": "1990-03-01", "trackCount": 9, "moves": True},
    "702": {"name": "Mirror (Second Album)", "artistName": "Twice Named", "releaseDate": "2001-09-01", "trackCount": 11, "moves": True},
}
CAA = {}                                 # url -> bytes the Cover Art Archive answers with
ASKED = []                               # what was asked of Apple and the archive


def search_albums(sf, term):
    ASKED.append(("search", sf, term))
    return [{"id": i, "attributes": dict(a)} for i, a in CATALOG.items() if sf == "us" or a.get("sf") == sf]


def amp_get(path, params=None):
    ASKED.append(("get", path, dict(params or {})))
    out = []
    for i in (params or {}).get("ids", "").split(","):
        a = CATALOG[i]
        at = dict(a, url="https://music.apple.com/us/album/x/" + i,
                  artwork={"url": "https://art.example/%s/{w}x{h}.{f}" % i, "width": a.get("side", 4000), "height": a.get("side", 4000)})
        if a["moves"]:
            at["editorialVideo"] = {"motionDetailSquare": {"video": "https://video.example/%s.m3u8" % i, "previewFrame": {"url": "https://film.example/%s" % i}}}
        out.append({"id": i, "attributes": at})
    return {"data": out}


class Answer:
    def __init__(self, status, content=b""):
        self.status_code, self.content = status, content

    def raise_for_status(self):
        if self.status_code >= 400:
            raise RuntimeError("HTTP %d" % self.status_code)


def http_get(url, **kw):
    ASKED.append(("http", url))
    if url.startswith("https://art.example/"):
        return Answer(200, JPG + b" apple " + url.split("/")[3].encode())
    return Answer(200, CAA[url]) if url in CAA else Answer(404)


ac.search_albums, ac.amp_get, ac.session.get = search_albums, amp_get, http_get
ac.get_token = lambda refresh=False: "TOKEN-FOR-TESTS"
ac.time = types.SimpleNamespace(sleep=lambda s: None, time=lambda: 0)
ac.log = lambda msg: LOG.append(msg)
LOG = []
RUNS = []                                # how cover_upgrade.py was started


def fake_run(cmd, **kw):
    RUNS.append((cmd, kw.get("env") or {}))
    if "--animated" in cmd:              # stands in for the encode: an animated WebP's first bytes, named by its source
        folder, apple = cmd[cmd.index("--path") + 1], cmd[cmd.index("--apple-id") + 1]
        with open(os.path.join(folder, "cover.webp"), "wb") as f:
            f.write(b"RIFF\x00\x00\x00\x00WEBPVP8X\x0a\x00\x00\x00\x02 from " + apple.encode())
    return types.SimpleNamespace(returncode=0, stdout="", stderr="")


fc.subprocess = types.SimpleNamespace(run=fake_run)
TMP = tempfile.mkdtemp(prefix="fixcover-test-")
LIB = []


def album(i, artist, name, year, songs, mbid="", rg="", disambig=""):
    d = os.path.join(TMP, "%s - %s" % (artist, name))
    os.makedirs(d)
    for n in range(songs):
        open(os.path.join(d, "%02d song.flac" % (n + 1)), "wb").close()
    LIB.append({"id": str(i), "path": d, "albumartist": artist, "album": name, "year": str(year), "albumdisambig": disambig,
                "mb_albumid": mbid, "mb_releasegroupid": rg})
    return d


def reset():
    global LIB
    for al in LIB:
        shutil.rmtree(al["path"], ignore_errors=True)
    LIB = []
    del ASKED[:], RUNS[:], LOG[:]
    CAA.clear()
    return (album(400, "Balu Brigada", "Portal", 2025, 12, mbid="00000001-1111-4222-8333-444444444444", rg="00000011-1111-4222-8333-444444444444"),
            album(403, "Balu Brigada", "Portal (The Otherside)", 2025, 16, mbid="00000002-1111-4222-8333-444444444444", rg="00000011-1111-4222-8333-444444444444"))


def find(query):
    if query.startswith("id:"):
        return [al for al in LIB if al["id"] == query[3:]]
    return [al for al in LIB if query.lower() in (al["album"] + " " + al["albumartist"]).lower()]


fc.library_albums = find


def run(args, typed=(), terminal=True):
    """Run the command as the wrapper would; returns (exit code, what it printed, the questions it asked)."""
    answers, asked = list(typed), []

    def typing(question):
        asked.append(question)
        print(question, end="")
        if not answers:
            raise EOFError
        print(answers[0])
        return answers.pop(0)

    fc.input, fc.CAN_ASK = typing, terminal
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        code = fc.main(list(args))
    return code, out.getvalue(), asked


def files(d):
    return sorted(n for n in os.listdir(d) if not n.endswith(".flac"))


def read(d, name):
    with open(os.path.join(d, name), "rb") as f:
        return f.read()


print("\n== Which album in the library")
reg, dlx = reset()
code, out, asked = run(["portal"], typed=["2", ""])
check("a name that matches two albums lists both, with their songs, covers and number, and asks which one",
      "2 albums match 'portal'" in out and "1  Balu Brigada · Portal · 2025 · 12 songs · id:400" in out
      and "2  Balu Brigada · Portal (The Otherside) · 2025 · 16 songs · id:403" in out and "still: none · animated: none" in out
      and asked and asked[0].startswith("\nWhich one?"), out)
check("only the album picked gets a cover: its own edition's, with the other folder untouched",
      code == 0 and files(dlx) == ["cover.jpg"] and read(dlx, "cover.jpg").endswith(b" apple " + DLX.encode()) and files(reg) == [],
      (code, files(reg), files(dlx), out))

reg, dlx = reset()
code, out, asked = run(["portal"], typed=["a", "", ""])
check("a does them one after the other, and each gets the cover of its own edition",
      code == 0 and read(reg, "cover.jpg").endswith(b" apple " + REG.encode()) and read(dlx, "cover.jpg").endswith(b" apple " + DLX.encode())
      and len(asked) == 3 and "\nNow:" in out, (code, asked, out))

reg, dlx = reset()
code, out, asked = run(["portal"], typed=[""])
check("Enter at the first question cancels: nothing asked of Apple, nothing written",
      code == 3 and "Cancelled, nothing changed." in out and not ASKED and files(reg) == files(dlx) == [], (code, ASKED, out))

reg, dlx = reset()
code, out, asked = run(["portal"], typed=["7", "x", "1", "s"])
check("an answer that isn't a choice is asked again", code == 3 and out.count("That isn't one of the choices.") == 2
      and len(asked) == 4 and files(reg) == [], (code, asked, out))

reg, dlx = reset()
code, out, asked = run(["portal"], terminal=False)
check("with no terminal to ask in, two matches are listed, nothing changes, and it says how to name one",
      code == 3 and not asked and not ASKED and "fixcover id:400" in out and files(reg) == files(dlx) == [], (code, out))

reg, dlx = reset()
code, out, asked = run(["id:403"], terminal=False)
check("id:403 names one album; with no terminal it takes the edition Apple names exactly like it",
      code == 0 and not asked and read(dlx, "cover.jpg").endswith(b" apple " + DLX.encode()) and files(reg) == []
      and "No terminal to ask in: taking 1." in out, (code, out))

reg, dlx = reset()
code, out, asked = run(["-c", "portal"])
check("-c shows what every match has and stops: no question, nothing asked of Apple, nothing written",
      code == 3 and not asked and not ASKED and out.count("still: none · animated: none") == 2 and files(reg) == files(dlx) == [], (code, out))

code, out, asked = run(["no such album"])
check("a name nothing matches says so", code == 3 and "No album matches 'no such album'." in out, out)
code, out, asked = run([])
check("no name prints how to use it", code == 1 and out.startswith("usage: fixcover"), out)

print("\n== Which edition on Apple Music")
reg, dlx = reset()
code, out, asked = run(["id:400"], typed=[""])
lines = out.splitlines()
check("the editions are listed closest first, with year, songs and a link, and Enter takes the closest",
      code == 0 and any(l.strip().startswith("1  Portal · Balu Brigada · 2025 · 12 songs") and l.endswith("<- closest match") for l in lines)
      and any(l.strip().startswith("2  Portal (The Otherside) · Balu Brigada · 2026 · 16 songs") for l in lines)
      and "https://music.apple.com/us/album/x/" + REG in out and read(reg, "cover.jpg").endswith(b" apple " + REG.encode()), out)
check("Apple is searched without the text in brackets too, so the other edition is always in the list",
      ("search", "us", "Balu Brigada Portal") in ASKED, [a for a in ASKED if a[0] == "search"])

reg, dlx = reset()
code, out, asked = run(["id:403"], typed=[""])
check("the deluxe album lists the deluxe edition first, though beets gives it the year of the plain one (2025)",
      code == 0 and "1  Portal (The Otherside) · Balu Brigada · 2026 · 16 songs    <- closest match" in out
      and "2  Portal · Balu Brigada · 2025 · 12 songs" in out and read(dlx, "cover.jpg").endswith(b" apple " + DLX.encode()), out)

reg, dlx = reset()
code, out, asked = run(["id:400"], typed=["2"])
check("a number takes that edition instead (the deluxe cover on the regular album, if that's what is wanted)",
      code == 0 and read(reg, "cover.jpg").endswith(b" apple " + DLX.encode()), out)

reg, dlx = reset()
code, out, asked = run(["id:400"], typed=["s"])
check("s skips the album: nothing written", code == 3 and files(reg) == [], (code, out))

reg, dlx = reset()
CAA["https://coverartarchive.org/release/00000001-1111-4222-8333-444444444444/front-1200"] = JPG + b" musicbrainz reg"
code, out, asked = run(["id:400"], typed=["3"])
check("when there is a choice, MusicBrainz's cover for this exact release is one of them",
      code == 0 and "3  MusicBrainz's cover, from the Cover Art Archive, 1200 px" in out
      and read(reg, "cover.jpg") == JPG + b" musicbrainz reg", out)

reset()
solo = album(500, "One Edition", "Solo", 2020, 9)
code, out, asked = run(["solo"])
check("one album and one edition: no questions at all", code == 0 and not asked and read(solo, "cover.jpg").endswith(b" apple 900"), (asked, out))

reset()
lost = album(501, "Nobody Known", "Missing From Apple", 2019, 8, mbid="00000003-1111-4222-8333-444444444444", rg="00000013-1111-4222-8333-444444444444")
CAA["https://coverartarchive.org/release-group/00000013-1111-4222-8333-444444444444/front-1200"] = JPG + b" musicbrainz group"
code, out, asked = run(["missing from apple"])
check("Apple doesn't have it: the Cover Art Archive is used as before (the release, then any release of the album)",
      code == 0 and not asked and read(lost, "cover.jpg") == JPG + b" musicbrainz group" and "not this exact release" in out, out)
del CAA["https://coverartarchive.org/release-group/00000013-1111-4222-8333-444444444444/front-1200"]
os.remove(os.path.join(lost, "cover.jpg"))
code, out, asked = run(["missing from apple"])
check("nothing anywhere: it says so and writes nothing", code == 3 and "No cover found" in out and files(lost) == [], out)

reset()
mirror = album(700, "Twice Named", "Mirror", 2001, 11)
code, out, asked = run(["mirror"], terminal=False)
check("a bare name with only its year to go on: listed, but with no terminal nothing is taken",
      code == 3 and "Nothing changed for it: there is no terminal to ask which one in." in out and files(mirror) == [], out)
code, out, asked = run(["mirror"], typed=[""])
check("in a terminal the list is in the import hook's order: the edition from the album's year first, and Enter takes it",
      code == 0 and "1  Mirror (Second Album) · Twice Named · 2001 · 11 songs    <- closest match" in out
      and "2  Mirror · Twice Named · 1990 · 9 songs" in out and read(mirror, "cover.jpg").endswith(b" apple 702"), out)

reset()
spotify = album(502, "Nobody Known", "From Spotify", 2019, 8, mbid="4aawyAB9vmqN3uQ7FjRGTy", rg="00000013-1111-4222-8333-444444444444")
code, out, asked = run(["from spotify"])
check("Spotify's number for an album isn't sent to the archive, only MusicBrainz's",
      [a[1] for a in ASKED if a[0] == "http"] == ["https://coverartarchive.org/release-group/00000013-1111-4222-8333-444444444444/front-1200"] and files(spotify) == [], ASKED)

reset()
solo = album(500, "One Edition", "Solo", 2020, 9)
CATALOG["900"]["side"] = 5200
run(["solo"])
check("a cover is as large as Apple has it, up to 4000 px", ("http", "https://art.example/900/4000x4000.jpg") in ASKED, ASKED)
CATALOG["900"]["side"] = 2400
run(["-f", "solo"])
check("  and never asked for larger than that", ("http", "https://art.example/900/2400x2400.jpg") in ASKED, ASKED)

print("\n== A still cover that's already there")
reg, dlx = reset()
with open(os.path.join(reg, "cover.jpg"), "wb") as f:
    f.write(JPG + b" the old one")
code, out, asked = run(["id:400"])
check("without -f it is left alone, Apple isn't asked, and the command to replace it is shown",
      code == 3 and not ASKED and read(reg, "cover.jpg") == JPG + b" the old one" and "fixcover -f id:400" in out, out)
code, out, asked = run(["-f", "id:400"], typed=["1"])
check("-f replaces it and keeps the old one beside it as cover.jpg.old",
      code == 0 and read(reg, "cover.jpg").endswith(b" apple " + REG.encode()) and read(reg, "cover.jpg.old") == JPG + b" the old one"
      and files(reg) == ["cover.jpg", "cover.jpg.old"], (files(reg), out))

print("\n== fixanimcover")
reg, dlx = reset()
code, out, asked = run(["--animated", "portal"], typed=["a", "", ""])
cmds = [c for c, _ in RUNS]
check("each album is encoded from its own edition: the folder, the Apple id and the storefront go to cover_upgrade.py",
      code == 0 and len(cmds) == 2 and all(c[1].endswith("cover_upgrade.py") and "--animated" in c for c in cmds)
      and [(c[c.index("--path") + 1], c[c.index("--apple-id") + 1], c[c.index("--storefront") + 1]) for c in cmds] == [(reg, REG, "us"), (dlx, DLX, "us")]
      and read(reg, "cover.webp").endswith(b" from " + REG.encode()) and read(dlx, "cover.webp").endswith(b" from " + DLX.encode()), (cmds, out))
check("it is encoded as fixanimcover always has, with the token the catalogue was read with",
      all(c[-7:] == ["--force", "--max-size", "1080", "--fps", "24", "--quality", "80"] for c in cmds)
      and all(env.get("AM_TOKEN") == "TOKEN-FOR-TESTS" for _, env in RUNS), cmds)
check("afterwards it shows what the album has now", "\nNow:" in out and out.count("animated: cover.webp, 0.0 MB") == 2, out)

reg, dlx = reset()
code, out, asked = run(["--animated", "id:403"], typed=["2"])
check("the other edition's animated cover can be chosen on purpose", code == 0 and read(dlx, "cover.webp").endswith(b" from " + REG.encode()), out)

reset()
blue = album(600, "Weezer", "Weezer (Blue Album)", 1994, 10)
code, out, asked = run(["--animated", "weezer"], typed=[""])
check("when the album's own edition has no animated cover, it says so, and Enter doesn't take another edition's",
      code == 3 and "No animated cover on Apple Music: Weezer (Blue Album)" in out and "Only one edition has a cover, and it may not be this album:" in out
      and "Enter for 1" not in out and not RUNS and files(blue) == [], out)
code, out, asked = run(["--animated", "weezer"], terminal=False)
check("and with no terminal it is never taken", code == 3 and not RUNS and "Nothing changed for it" in out, out)
code, out, asked = run(["--animated", "weezer"], typed=["1"])
check("typing its number takes it all the same", code == 0 and read(blue, "cover.webp").endswith(b" from 802"), out)

reset()
CATALOG["900"]["moves"] = False
solo = album(500, "One Edition", "Solo", 2020, 9)
code, out, asked = run(["--animated", "solo"])
check("no animated cover on Apple Music at all: it says so", code == 3 and "Apple Music has no animated cover for it." in out and not RUNS, out)
CATALOG["900"]["moves"] = True

print("\n== The import hook's matching (animated_cover.py)")
reset()
check("a deluxe album that carries the plain album's year gets the deluxe edition (the year used to outweigh the name)",
      ac.find_album_id("Balu Brigada", "Portal (The Otherside)", "2025") == ("us", DLX) and ac.find_album_id("Balu Brigada", "Portal", "2025") == ("us", REG), LOG)
check("a disambiguation counts like text in brackets: the Blue Album, though the year is the Green Album's",
      ac.find_album_id("Weezer", "Weezer", "2001", "Blue Album") == ("us", "801"), LOG)
check("a bare name says nothing about the edition, so the year still decides, even against an album named the same",
      ac.find_album_id("Twice Named", "Mirror", "2001") == ("us", "702") and ac.find_album_id("Twice Named", "Mirror", "1990") == ("us", "701"), LOG)
check("and with the edition in the name, the name decides whatever the year",
      ac.find_album_id("Twice Named", "Mirror (Second Album)", "1990") == ("us", "702"), LOG)
del LOG[:]
check("same-named albums it can't tell apart are still skipped, not guessed",
      ac.find_album_id("Weezer", "Weezer") == (None, None) and any("ambiguous, skipping" in m for m in LOG), LOG)
check("with nothing else to go on, the year or the disambiguation decides as before", ac.find_album_id("Weezer", "Weezer", "2001") == ("us", "802")
      and ac.find_album_id("Weezer", "Weezer", None, "Blue Album") == ("us", "801"), LOG)
del ASKED[:]
ac.find_album_id("Balu Brigada", "Portal (The Otherside)", "2025")
check("the hook doesn't make the wider search; only fixcover does",
      [a[2] for a in ASKED] == ["Balu Brigada Portal (The Otherside)", "Portal (The Otherside)"], ASKED)

print("\n== The library-wide upgrade (cover_upgrade.py)")
SEARCH = {"results": {"albums": {"data": [{"id": i, "attributes": {"name": a["name"], "artistName": a["artistName"]}} for i, a in CATALOG.items()]}}}
cu.am_get = lambda url, token: json.dumps(SEARCH)
check("an album and its deluxe edition each find their own Apple album (both used to get the first one listed)",
      cu.find_album("Balu Brigada", "Portal", "T", "us") == REG and cu.find_album("Balu Brigada", "Portal (The Otherside)", "T", "us") == DLX,
      (cu.find_album("Balu Brigada", "Portal", "T", "us"), cu.find_album("Balu Brigada", "Portal (The Otherside)", "T", "us")))
check("other albums match as before, and one Apple doesn't have matches nothing",
      cu.find_album("One Edition", "Solo (Remastered)", "T", "us") == "900" and cu.find_album("Nobody Known", "Missing From Apple", "T", "us") is None)

reg, dlx = reset()
report = os.path.join(TMP, "report.csv")
DRIVER = r'''
import importlib.util, json, os, sys, types
spec = importlib.util.spec_from_file_location("cover_upgrade", sys.argv[1])
cu = importlib.util.module_from_spec(spec); spec.loader.exec_module(cu)
albums, seen = json.loads(sys.argv[2]), []
cu.find_beet = lambda: ["beet"]
cu.library_albums = lambda: iter(albums)
cu.shutil = types.SimpleNamespace(which=lambda name: "/bin/true")
cu.time = types.SimpleNamespace(sleep=lambda s: None)
cu.find_album = lambda *a: seen.append(("search",) + a[:2]) or "FOUND-BY-SEARCH"
cu.motion_sources = lambda aid, token, sf: seen.append(("motion", aid, sf)) or []
os.environ["AM_TOKEN"] = "T"
sys.argv = ["cover_upgrade.py"] + sys.argv[3:]
try:
    cu.main()
    code = 0
except SystemExit as e:
    code = str(e)
print("RESULT " + json.dumps({"seen": seen, "code": code}))
'''


def upgrade(*args):
    rows = [[al["path"], al["albumartist"], al["album"]] for al in LIB]
    r = subprocess.run([sys.executable, "-c", DRIVER, os.path.join(ROOT, "scripts", "cover_upgrade.py"), json.dumps(rows), "--report", report, *args],
                       capture_output=True, text=True)
    last = [l for l in r.stdout.splitlines() if l.startswith("RESULT ")]
    return (json.loads(last[-1][7:]) if last else {"seen": None, "code": r.stderr[-400:]}), r.stdout


res, out = upgrade("--animated", "--path", dlx, "--apple-id", "6832484725", "--storefront", "tw", "--force")
check("--path does that one folder, and --apple-id is used as given, in its storefront, with no search",
      res["code"] == 0 and res["seen"] == [["motion", "6832484725", "tw"]] and "1 albums" in out and "Portal (The Otherside)" in out, (res, out))
res, out = upgrade("--animated", "--only", "portal")
check("without them it works as before: every album the name matches, each searched for",
      res["code"] == 0 and [s[0] for s in res["seen"]].count("search") == 2 and "2 albums" in out, (res, out))
res, out = upgrade("--animated", "--only", "portal", "--apple-id", "6832484725")
check("one Apple album for several library albums is refused before anything is done",
      "needs --path" in str(res["code"]) and res["seen"] == [], (res, out))

print("\n== The two commands in /mnt/Main/apps/navidrome (scripts/fixcover.sh, fixanimcover.sh)")
calls = os.path.join(TMP, "docker-calls.txt")
# docker is stood in for by a shell function (a temp folder may not allow running files): it notes how it was called.
DOCKER = ('docker() { { for a in "$@"; do printf "[%s]" "$a"; done; echo; } >> "$CALLS"; '
          'case "$*" in *fixcover.py*) return "${PY_EXIT:-0}";; esac; return 0; }; . "$WRAPPER"')


def wrapper(name, args, py_exit):
    if os.path.exists(calls):
        os.remove(calls)
    env = dict(os.environ, CALLS=calls, PY_EXIT=str(py_exit), WRAPPER=os.path.join(ROOT, "scripts", name))
    r = subprocess.run(["sh", "-c", DOCKER, name] + args, env=env, stdin=subprocess.DEVNULL, capture_output=True, text=True)
    return r.returncode, open(calls).read().splitlines() if os.path.exists(calls) else []


code, got = wrapper("fixcover.sh", ["-f", "portal (the otherside)"], 0)
check("fixcover hands its words to fixcover.py in the beets container, as typed, with a way to answer its questions",
      code == 0 and got and got[0] == "[exec][-i][-u][beetle][-e][BEETSDIR=/config/beets][ix-navidrome-beets-1][/venv/bin/python3]"
      "[/config/beets/scripts/fixcover.py][-f][portal (the otherside)]", got)
check("and has Navidrome redo its artwork once a cover changed",
      len(got) == 2 and got[1] == "[exec][-i][ix-navidrome-navidrome-1][navidrome][artwork][reprocess][--all]", got)
code, got = wrapper("fixcover.sh", ["portal"], 3)
check("nothing changed (cancelled, skipped, check only): Navidrome is left alone", code == 3 and len(got) == 1, (code, got))
code, got = wrapper("fixanimcover.sh", ["-c", "portal"], 0)
check("fixanimcover is the same command with --animated in front",
      got and got[0].endswith("[/config/beets/scripts/fixcover.py][--animated][-c][portal]") and len(got) == 2, got)

shutil.rmtree(TMP, ignore_errors=True)
print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)

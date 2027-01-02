"""Who gets Joey's contact address: MusicBrainz, and nobody else (Joey, Dec 22: "Take it out"). Every place in
server/atlas.py and doctor/library_doctor.py that asks someone something is run with a pretend network that only notes
the name it was given.

  python3 tests/test_contact.py

Standard library only, and nothing is fetched. The photos need Pillow and are skipped without it.
"""
import importlib.util
import json
import os
import re
import shutil
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request
from urllib.parse import quote

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "tests"))
from pyextract import lift  # noqa: E402
TMP = tempfile.mkdtemp(prefix="atlas-contact-test-")
HOME = os.path.join(TMP, "atlas")
os.makedirs(HOME)
os.environ.update(ATLAS_HOME=HOME, ATLAS_DOCTOR_DIR=os.path.join(TMP, "doctor"), ATLAS_TMP=os.path.join(TMP, "tmp"))
sys.dont_write_bytecode = True
MAIL = "me@example.org"
MBID = "11111111-2222-3333-4444-555555555555"
bad = []


def check(what, ok, got=""):
    print("  %s %s%s" % ("ok  " if ok else "BAD ", what, "" if ok else "  %s" % (got,)))
    if not ok:
        bad.append(what)


seen = []


def note(req, timeout=None):
    seen.append((req.full_url, req.get_header("User-agent") or ""))
    raise urllib.error.HTTPError(req.full_url, 404, "pretend", {}, None)


class Door:
    open = staticmethod(note)


def told(fn, *a):
    """The names given out while fn runs."""
    del seen[:]
    try:
        fn(*a)
    except Exception:
        pass
    return [ua for _, ua in seen]


real, urllib.request.urlopen = urllib.request.urlopen, note
print("Atlas")
spec = importlib.util.spec_from_file_location("atlas", os.path.join(ROOT, "server", "atlas.py"))
atlas = importlib.util.module_from_spec(spec)
try:
    spec.loader.exec_module(atlas)
except SyntaxError as e:
    print("  skipped: server/atlas.py needs a newer Python than %d.%d (%s)" % (sys.version_info[0], sys.version_info[1], e))
    atlas = None
if atlas:
    with open(atlas.SETTINGS_FILE, "w") as f:
        json.dump({"contact": MAIL}, f)
    atlas.refresh_ua()
    atlas.time.sleep, atlas.log, slept = lambda s: None, lambda *a: None, time.sleep
    atlas.DC_OPEN = atlas.SLSKD_OPEN = Door
    atlas.slskd_conf, atlas.slskd_url = lambda: {"key": "pretend"}, lambda conf: "http://127.0.0.1:9"
    for what, fn, a in (("a release", atlas.mb_fetch, (atlas.MB_URL % MBID if "%s" in atlas.MB_URL else atlas.MB_WS + "/release/" + MBID,)),
                        ("a search", atlas.mb_lookup, ("recording", "x")), ("new releases", atlas.rel_fetch, ("x", 0))):
        got = told(fn, *a)
        check("MusicBrainz is told who to contact: " + what, got and all(MAIL in ua for ua in got), got)
    places = [("Wikidata, for photos and logos", atlas.wikidata_images, (["Q1"],)), ("Wikidata, for connections", atlas.wd_get, ({"ids": "Q1"},)),
              ("Deezer", atlas.deezer_artist_picture, ("A", "B")), ("ListenBrainz", atlas.lb_get, ("user/x/listen-count",)),
              ("ListenBrainz, for the best known songs", lambda: atlas.http_get(atlas.LB_API + "popularity/top-recordings-for-artist/" + MBID, token="t"), ()),
              ("the Cover Art Archive", atlas.caa_front, (MBID,)),
              ("deepcrate", atlas.dc_call, ({"url": "http://127.0.0.1:9", "user": "u", "password": "p"}, "GET", "/x")), ("slskd", atlas.slskd_call, ("GET", "/x"))]
    try:
        import PIL  # noqa: F401
        places += [("a photo", atlas.photo_thumb, ("https://upload.wikimedia.org/a.jpg", {})), ("a small picture", atlas.remote_thumb, ("https://example.org/a.jpg", {}))]
    except ImportError:
        print("  skipped: the photos (no Pillow here)")
    for what, fn, a in places:
        got = told(fn, *a)
        check("only Atlas's name goes to " + what, got and all(ua.startswith("AtlasMusicCompanion/") and "@" not in ua for ua in got), got)
    check("an address that only looks like MusicBrainz's gets the plain name", all("@" not in atlas.ua_for(u) for u in (
        "https://musicbrainz.org.example.org/ws/2/x", "https://example.org/?u=https://musicbrainz.org/ws/2/x", "https://coverartarchive.org/release/x")))
    looks = atlas.atlas_looks
    got = told(looks.cover_video, looks.Apple(), "A", "B", [b""])
    check("Apple Music, asked for the video of a cover, gets no contact", got and all(ua == looks.BROWSER and "@" not in ua for ua in got), got)
    row = {"id": "a1", "title": "A", "front": "us", "apple": "1", "count": 1, "songs": [["t1", "S", 1, 1, 9]]}
    got = told(lambda: atlas.atlas_credits.refresh(HOME, lambda: [row], log=lambda *a: None, pause=0))
    check("nor when it is asked who made a song", got and all(ua == looks.BROWSER and "@" not in ua for ua in got), got)
    atlas.time.sleep = slept
    code = open(os.path.join(ROOT, "server", "atlas.py"), encoding="utf-8").read()
    check("no request names UA itself: ua_for decides", not re.search(r'"User-Agent":\s*UA\b', code))

print("Doctor")
os.environ["BEETSDIR"] = TMP
with open(os.path.join(HOME, "settings.json"), "w") as f:
    json.dump({"contact": MAIL}, f)
doctor = os.path.join(ROOT, "doctor", "library_doctor.py")
ns = {"os": os, "json": json, "re": re, "time": time, "urllib": urllib, "quote": quote, "DOCTOR_VERSION": "0", "MB_UA": "LibraryDoctor/0 (plain)",
      "_ua": {"t": 0.0, "v": ""}, "_mb": {"last": 0.0}, "MB_WS": "https://musicbrainz.org/ws/2", "CAA": "https://coverartarchive.org", "credit": lambda ac: ""}
lift(doctor, ["mb_ua", "mb_fetch", "caa_fetch"], ns)
got = told(ns["mb_fetch"], MBID)
check("MusicBrainz is told who to contact", got and all(MAIL in ua for ua in got), got)
got = told(ns["caa_fetch"], MBID, MBID, 500)
check("only Doctor's name goes to the Cover Art Archive", len(got) == 2 and all(ua == "LibraryDoctor/0 (plain)" for ua in got), got)
check("nothing else in Doctor asks for the name with the address in it", len(re.findall(r"mb_ua\(\)", open(doctor, encoding="utf-8").read())) == 2)
for name in ("doctor_album.py", "album_beets.py"):      # an album's settings: what Apple and the archive get is in tests/test_album.py
    code = open(os.path.join(ROOT, "doctor", name), encoding="utf-8").read()
    check("%s doesn't know the address, and asks nobody by itself" % name, not re.search(r"mb_ua|contact|User-Agent|urlopen|requests|https?://", code.replace("beets' own", "")), re.findall(r".*(?:mb_ua|contact|User-Agent|urlopen|requests|https?://).*", code))

urllib.request.urlopen = real
shutil.rmtree(TMP, ignore_errors=True)
if bad:
    print("%d wrong" % len(bad))
    sys.exit(1)
print("All good")

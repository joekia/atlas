"""What doctor/doctor_album.py decides without beets, Navidrome or pictures: which album is meant, whether Navidrome has read a file, what a
row of changes says, which cover counts, which addresses it answers, and who is asked outside for what.

  python3 tests/test_album.py

Real beets and real files are tests/beets/album_names.sh, album_cover.sh and album_stop.sh, and a real Navidrome is tests/navidrome/album.sh; all from
tools/nas-check.sh. Standard library only.
"""
import importlib.util
import io
import json
import os
import shutil
import sys
import tempfile
import types
from contextlib import redirect_stdout

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TMP = tempfile.mkdtemp(prefix="doctor-album-test-")
bad = []


def check(what, ok, got=""):
    print("  %s %s%s" % ("ok  " if ok else "BAD ", what, "" if ok else "  %s" % (got,)))
    if not ok:
        bad.append(what)


def load(name, folder):
    spec = importlib.util.spec_from_file_location(name, os.path.join(ROOT, folder, name + ".py"))
    mod = importlib.util.module_from_spec(spec)
    sys.modules[name] = mod
    spec.loader.exec_module(mod)
    return mod


al = load("doctor_album", "doctor")
doctor = types.SimpleNamespace(DATA_DIR=TMP, nd_matches=lambda path, rels: any(path.lstrip("/") == r or path.endswith("/" + r) for r in rels), nd_on=lambda: True)
al.D = lambda: doctor

print("Which album")
known = {"Kites/(1999) Low Tide/01 Alpha.flac": (1, 7)}
check("a song by its path", al.placed("Kites/(1999) Low Tide/01 Alpha.flac", known) == (1, 7))
check("Navidrome's folder may start higher", al.placed("/music/library/Kites/(1999) Low Tide/01 Alpha.flac", known) == (1, 7))
check("the same name elsewhere isn't it", al.placed("Kites/(2001) Low Tide/01 Alpha.flac", known) is None and al.placed("", known) is None)
check("é written in two ways is one letter", al.placed("Caf\u0065\u0301/a.flac", {al.nfc("Caf\u00e9/a.flac"): 1}) == 1)
for what, answer, why, code in (("nothing there", [], "gone", 404), ("only songs that are missing", [{"id": "s", "path": "x", "missing": True}], "gone", 404)):
    al.nd_songs = lambda answer=answer, **_: answer
    try:
        al.find("abc")
        got = None
    except al.No as e:
        got = (e.why, e.code)
    check("Navidrome has %s" % what, got == (why, code), got)
check("a number that can't be one isn't asked about", al.get("..%2f", "")[0] == 404 and al.get("a b", "")[1]["why"] == "gone", al.get("a b", ""))

print("Whether Navidrome has read a file")
song = lambda at, path="Kites/a.flac", **more: dict(more, path=path, updatedAt=at)
MS = 1798858344668                                  # 2027-01-02T02:52:24.668Z
NS = MS * 1000000 + 123456
check("the time of the file, to the millisecond", al.as_read(song("2027-01-02T02:52:24.668Z"), "Kites/a.flac", NS))
check("a zero at the end is left out by Navidrome", al.as_read(song("2027-01-02T02:52:24.67Z"), "Kites/a.flac", (MS + 2) * 1000000))
check("another zone is the same moment", al.as_read(song("2027-01-01T21:52:24.668123-05:00"), "Kites/a.flac", NS) and not al.as_read(song("2027-01-02T02:52:24.668-05:00"), "Kites/a.flac", (MS + 18000001) * 1000000))
check("a file that was written since", not al.as_read(song("2027-01-02T02:52:24.667Z"), "Kites/a.flac", NS) and not al.as_read(song("2027-01-02T02:52:20Z"), "Kites/a.flac", NS))
check("whole seconds, as older ones had them", al.as_read(song("2027-01-02T02:52:24Z"), "Kites/a.flac", NS))
check("where it was before doesn't count, nor a missing one, nor none", not al.as_read(song("2027-01-02T02:52:24.668Z", "Old/a.flac"), "Kites/a.flac", NS)
      and not al.as_read(song("2027-01-02T02:52:24.668Z", missing=True), "Kites/a.flac", NS) and not al.as_read(None, "Kites/a.flac", NS) and not al.as_read(song(None), "Kites/a.flac", NS))

print("In words")
check("a list, a number, nothing", (al.said(["Rock", "Folk"]), al.said(1999), al.said(0), al.said(""), al.said(None)) == ("Rock; Folk", "1999", None, None, None))
check("empty and not there are the same", not al.differ("", None) and not al.differ(0, None) and not al.differ([], "") and al.differ("a", None) and al.differ("a", "A"))
check("a typed name is one line", al.one_line("  New\n name \x07 ") == "New name")
check("one song, two songs", al.plural(1, "song") == "1 song" and al.plural(2, "song") == "2 songs")

print("Which picture Navidrome takes")
doctor.cover_files = lambda d: [d + "/" + n for n in ("album.jpg", "cover.jpg", "cover.png", "cover.webp", "folder.jpg", "Front.PNG")]
got = [os.path.basename(c) for c in al.covers("/x")]
check("cover.webp, cover.jpg, another cover, folder, front; no other name", got == ["cover.webp", "cover.jpg", "cover.png", "folder.jpg", "Front.PNG"], got)
head = b"RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0" + b"\x02\0\0\0" + (1079).to_bytes(3, "little") * 2
frame = b"ANMF" + (16).to_bytes(4, "little") + b"\0" * 12 + (40).to_bytes(3, "little") + b"\0"
with open(TMP + "/a.webp", "wb") as f:
    f.write(head + frame * 25)
sys.modules.setdefault("PIL", types.ModuleType("PIL"))
sys.modules["PIL"].Image = getattr(sys.modules["PIL"], "Image", None)
check("a moving one says how large it is and how long it takes", al.look_at(TMP + "/a.webp") == {"side": 1080, "moves": True, "seconds": 1.0}, al.look_at(TMP + "/a.webp"))

print("Who is asked outside, and for what")


class Session:
    """A pretend network that notes what it was sent."""
    headers, sent = {}, []

    def get(self, url, params=None, headers=None, **_):
        self.sent.append((url, dict(params or {}), {**self.headers, **(headers or {})}))
        if "/search" in url:
            return Answer({"results": {"albums": {"data": [{"id": "1", "attributes": {"name": "Low Tide", "artistName": "Kites", "releaseDate": "1999-01-01", "trackCount": 4}}]}}})
        if "/albums" in url:
            return Answer({"data": [{"id": "1", "attributes": {"name": "Low Tide", "artwork": {"url": "https://is1-ssl.mzstatic.com/{w}x{h}.{f}", "width": 3000, "height": 3000}}}]})
        return Answer({})


class Answer:
    status_code, content = 200, b"\xff\xd8\xff a picture"

    def __init__(self, body):
        self.json, self.raise_for_status, self.close, self.iter_content = lambda: body, lambda: None, lambda: None, lambda n: iter([self.content])


sys.modules["requests"] = types.SimpleNamespace(Session=Session)
sys.modules["am_hls_fix"] = types.ModuleType("am_hls_fix")
ac = load("animated_cover", "scripts")
load("cover_upgrade", "scripts")
load("fixcover", "scripts")
ac.get_token, ac.time = lambda refresh=False: "TOKEN-FOR-TESTS", types.SimpleNamespace(sleep=lambda s: None, time=lambda: 0)
MBID = "11111111-2222-3333-4444-555555555555"
facts = {"id": "1", "path": "", "albumartist": "Kites", "album": "Low Tide", "year": "1999", "albumdisambig": "bought in Paris", "mb_albumid": MBID, "mb_releasegroupid": MBID, "songs": 4}
os.makedirs(TMP + "/pics")
out = io.StringIO()
with redirect_stdout(out):
    al.look_outside({"al": dict(facts), "pics": TMP + "/pics", "mark": "x"})
sent = Session.sent
lines = [json.loads(x) for x in out.getvalue().splitlines() if x.startswith("{")]
check("both were asked, and both had something", [x["find"]["source"] for x in lines if x.get("find")] == ["Apple Music", "MusicBrainz"] and lines[-1]["ok"], lines)
check("nobody gets the contact address", sent and all(s[2].get("User-Agent") == ac.UA and "@" not in json.dumps(s) for s in sent), sent)
terms = {s[1]["term"] for s in sent if "term" in s[1]}
check("Apple gets the artist's and the album's name, and its own number", terms == {"Kites Low Tide", "Low Tide"} and [s[1]["ids"] for s in sent if "ids" in s[1]] == ["1"], terms)
check("the archive gets MusicBrainz's number", [s[0] for s in sent if "coverartarchive" in s[0]] == ["https://coverartarchive.org/release/%s/front-500" % MBID, "https://coverartarchive.org/release/%s/front" % MBID], sent)
del sent[:]
with redirect_stdout(io.StringIO()):
    al.look_outside({"al": dict(facts, mb_albumid="4aawyAB9vmqN3uQ7FjRGTy", mb_releasegroupid=""), "pics": TMP + "/pics", "mark": "x"})
check("  and never Spotify's", not [s for s in sent if "coverartarchive" in s[0]], sent)

shutil.rmtree(TMP, ignore_errors=True)
if bad:
    print("%d wrong" % len(bad))
    sys.exit(1)
print("All good")

"""What artists' pages are dressed in (looks1): server/atlas_looks.py against a pretend Apple Music and Wikimedia, and
GET /api/looks and /looks/<file> in server/atlas.py, asked over HTTP.

  python3 tests/test_looks.py

Standard library only; what needs Pillow is skipped without it. Nothing is fetched.
"""
import base64
import http.client
import importlib.util
import io
import json
import os
import shutil
import struct
import sys
import tempfile
import threading
import urllib.error
import urllib.parse

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TMP = tempfile.mkdtemp(prefix="atlas-looks-test-")
HOME = os.path.join(TMP, "atlas")
os.makedirs(os.path.join(HOME, "app6"))
os.makedirs(os.path.join(HOME, "mb"))
os.environ.update(ATLAS_HOME=HOME, ATLAS_DOCTOR_DIR=os.path.join(TMP, "doctor"), ATLAS_TMP=os.path.join(TMP, "tmp"))
sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("atlas", os.path.join(ROOT, "server", "atlas.py"))
atlas = importlib.util.module_from_spec(spec)
try:
    spec.loader.exec_module(atlas)
except SyntaxError as e:
    print("  skipped: server/atlas.py needs a newer Python than %d.%d (%s)" % (sys.version_info[0], sys.version_info[1], e))
    sys.exit(0)
looks = atlas.atlas_looks
try:
    from PIL import Image, ImageDraw
except ImportError:
    Image = None

bad = []


def check(what, ok):
    print("  %s %s" % ("ok  " if ok else "BAD ", what))
    if not ok:
        bad.append(what)


# ---------------------------------------------------------------- a video in fragments, made here

def fragments(kind=b"avc1", start=2, late=240000):
    """Two fragments of three and two pictures, whose times begin late, the way Apple's do. A picture is its number,
    four times over."""
    B, u = looks.box, lambda *n: struct.pack(">%dI" % len(n), *n)
    matrix = u(0x10000, 0, 0, 0, 0x10000, 0, 0, 0, 0x40000000)
    entry = B(kind, bytes(24) + struct.pack(">HH", 1920, 1080) + bytes(50) + B(b"avcC", b"\x01\x64\x00\x28\xff"))
    stbl = B(b"stbl", B(b"stsd", u(0, 1), entry), B(b"stts", u(0, 0)), B(b"stsc", u(0, 0)), B(b"stsz", u(0, 0, 0)), B(b"stco", u(0, 0)))
    minf = B(b"minf", B(b"vmhd", u(1, 0, 0)), B(b"dinf", B(b"dref", u(0, 1), B(b"url ", u(1)))), stbl)
    mdia = B(b"mdia", B(b"mdhd", u(0, 0, 0, 24000, 0), struct.pack(">HH", 0x55C4, 0)), B(b"hdlr", u(0, 0), b"vide", bytes(13)), minf)
    tkhd = B(b"tkhd", u(3, 0, 0, 1, 0, 0), bytes(16), matrix, u(1920 << 16, 1080 << 16))
    moov = B(b"moov", B(b"mvhd", u(0, 0, 0, 24000, 0, 0x10000), bytes(12), matrix, bytes(24), u(2)), B(b"trak", tkhd, mdia),
             B(b"mvex", B(b"trex", u(0, 1, 1, 0, 0, 0))))
    out, n = B(b"ftyp", b"iso5", u(0), b"iso5"), 0
    out += moov
    for count in (3, 2):
        pictures = [bytes([n + i]) * 4 * (n + i + 1) for i in range(count)]
        shifts = [start * 1000, 3000, 1000][:count]

        def traf(place):
            rows = b"".join(u(len(p), 0x2000000 if i == 0 else 0x1010000) + u(shifts[i]) for i, p in enumerate(pictures))
            return B(b"moof", B(b"mfhd", u(0, 1)), B(b"traf", B(b"tfhd", u(0x20008, 1, 1000)), B(b"tfdt", u(0, late + n * 1000)),
                                                    B(b"trun", u(0xE01, count), struct.pack(">i", place), rows)))
        moof = traf(len(traf(0)) + 8)
        out += moof + B(b"mdat", *pictures)
        n += count
    return out


def tables(b):
    """The pictures an ordinary MP4 lists: their bytes in order, whether each stands alone, and its shown time."""
    def dig(path, a=0, z=None):
        for k, x, y in looks.boxes(b, a, z):
            if k == path[0]:
                return b[x:y] if len(path) == 1 else dig(path[1:], x, y)
        return None
    at = [b"moov", b"trak", b"mdia", b"minf", b"stbl"]
    get = lambda k, width: [struct.unpack(">%dI" % width, dig(at + [k])[8 + i * 4 * width:8 + (i + 1) * 4 * width]) for i in range(struct.unpack(">I", dig(at + [k])[4:8])[0])]
    n = struct.unpack(">I", dig(at + [b"stsz"])[8:12])[0]
    sizes = struct.unpack(">%dI" % n, dig(at + [b"stsz"])[12:])
    keys = {k for k, in get(b"stss", 1)}
    shifts = [v for count, v in get(b"ctts", 2) for _ in range(count)]
    groups, places, out = get(b"stsc", 3), [p for p, in get(b"stco", 1)], []
    for i, p in enumerate(places):
        count = [g[1] for g in groups if g[0] <= i + 1][-1]
        for _ in range(count):
            out.append((b[p:p + sizes[len(out)]], len(out) + 1 in keys, len(out) * 1000 + shifts[len(out)]))
            p += sizes[len(out) - 1]
    edit = dig([b"moov", b"trak", b"edts", b"elst"])
    return out, struct.unpack(">Ii", edit[8:16]) if edit else None


print("A video in fragments becomes an ordinary one")
raw = fragments()
done, w, h, seconds = looks.whole(raw)
rows, edit = tables(done)
check("the size, and the length without the late start", (w, h, seconds) == (1920, 1080, round(5000 / 24000, 2)))
check("the index is in front of the pictures", [k for k, _, _ in looks.boxes(done)] == [b"ftyp", b"moov", b"mdat"])
check("every picture is there, in order, byte for byte", [r[0] for r in rows] == [bytes([n]) * 4 * (n + 1) for n in range(5)])
check("the ones that stand alone are marked", [r[1] for r in rows] == [True, False, False, True, False])
check("showing starts at the first picture shown", min(r[2] for r in rows) == edit[1] == 1000 and edit[0] == 5000)
for what, data in (("another kind of video", fragments(b"av01")), ("a locked video", fragments(b"encv")), ("half a file", raw[:-9]), ("no video at all", b"<html>no</html>" * 9)):
    try:
        looks.whole(data)
        check(what + " is refused", False)
    except (ValueError, StopIteration, struct.error):
        check(what + " is refused", True)

check("HEVC goes the same way", [r[0] for r in tables(looks.whole(fragments(b"hvc1"))[0])[0]] == [r[0] for r in rows])

# ---------------------------------------------------------------- pretend servers

part = lambda d: base64.urlsafe_b64encode(json.dumps(d).encode()).decode().rstrip("=")
TOKEN = part({"alg": "ES256", "typ": "JWT", "kid": "x"}) + "." + part({"exp": 4102444800, "iss": "pretend"}) + "." + "s" * 40
STALE = part({"alg": "ES256", "typ": "JWT", "kid": "x"}) + "." + part({"exp": 1000, "iss": "pretend"}) + "." + "s" * 40


def drawing(mode, size, ground, ink, box):
    im = Image.new(mode, size, ground)
    ImageDraw.Draw(im).rectangle(box, fill=ink)
    out = io.BytesIO()
    im.save(out, "PNG")
    return out.getvalue()


def art(name, w, h):
    return {"url": "https://is1-ssl.mzstatic.com/image/thumb/Features/%s.png/{w}x{h}bb.{f}" % name, "width": w, "height": h}


ARTISTS = {
    "11": {"name": "Tall Houses", "artwork": art("face", 3000, 3000),
           "editorialVideo": {"motionArtistWide16x9": {"video": "https://mvod.itunes.apple.com/tall/master.m3u8", "previewFrame": art("first", 3840, 2160)}},
           "editorialArtwork": {"musicContentColorLogoTrimmed": art("mark", 2880, 700), "bannerUber": art("banner", 4320, 1080)}},
    "22": {"name": "Mira Vale", "editorialArtwork": {"storeFlowcase": art("withname", 4320, 1080), "subscriptionHero": art("hero", 4320, 1080)}},
    "33": {"name": "Oskar Lind", "artwork": {**art("sleeve", 3000, 3000), "url": "https://is1-ssl.mzstatic.com/image/thumb/Music211/sleeve.jpg/{w}x{h}bb.jpg"}},
    "44": {"name": "Hue", "artwork": art("face2", 2000, 2000)},
}
ALBUMS = {"44": ["Another Record"], "45": ["Night Bus", "Day Bus"]}
FOUND = {"Hue": ["44", "45"]}
ARTISTS["45"] = {"name": "hue", "artwork": art("face3", 2000, 2000)}
calls, trouble = [], {"apple": None, "file": None}
cover = lambda name, where, look: {"id": where, "attributes": {"name": name, "editorialVideo": {"motionDetailSquare": {
    "video": "https://mvod.itunes.apple.com/cover/%s/master.m3u8" % where, "previewFrame": art("square-%s" % look, 3840, 3840)}}}}
COVERS = {("us", "Tall Houses First"): [cover("First (Live)", "live", "theirs"), {"id": "5", "attributes": {"name": "First"}}, cover("First", "first", "theirs")],
          ("tw", "Tall Houses First"): [cover("First", "first", "theirs"), cover("First (Deluxe)", "deluxe", "ours")],
          ("us", "Tall Houses Second"): [cover("Second", "locked", "ours")], ("us", "Tall Houses Third"): [cover("Third", "third", "theirs")]}


def pretend(url, headers=None, timeout=60, most=None):
    p = urllib.parse.urlsplit(url)
    q = dict(urllib.parse.parse_qsl(p.query))
    calls.append((p.hostname, p.path, q, headers or {}))
    gone = lambda code: urllib.error.HTTPError(url, code, "no", {}, None)
    if p.hostname == "music.apple.com":
        return ("<script src='/assets/index-1.js'></script>" if p.path == "/us/browse" else "a='%s';b='%s'" % (STALE, TOKEN)).encode()
    if p.hostname == "amp-api.music.apple.com":
        if trouble["apple"]:
            raise gone(trouble["apple"])
        if (headers or {}).get("Authorization") != "Bearer " + TOKEN:
            raise gone(401)
        bits = p.path.split("/")
        if bits[-1] == "search" and q.get("types") == "albums":
            return json.dumps({"results": {"albums": {"data": COVERS.get((bits[3], q["term"]), [])}}}).encode()
        if bits[-1] == "search":
            data = [{"id": i, "attributes": {"name": ARTISTS[i]["name"]}} for i in FOUND.get(q["term"], [])] if bits[3] == "us" else []
            return json.dumps({"results": {"artists": {"data": data}} if data else {}}).encode()
        if bits[-1] == "albums":
            return json.dumps({"data": [{"attributes": {"name": n}} for n in ALBUMS.get(bits[-2], [])]}).encode()
        if bits[-1] not in ARTISTS:
            raise gone(404)
        return json.dumps({"data": [{"attributes": ARTISTS[bits[-1]]}]}).encode()
    if p.path == "/tall/master.m3u8":
        row = '#EXT-X-STREAM-INF:AVERAGE-BANDWIDTH=9,BANDWIDTH=%d,CODECS="%s",RESOLUTION=%s\n%s.m3u8\n'
        return ("#EXTM3U\n" + row % (900, "avc1.64001f", "1280x720", "small") + row % (5000, "avc1.640028", "1920x1080", "rich") + row % (4000, "avc1.640028", "1920x1080", "right")
                + row % (3000, "hvc1.2.2", "1920x1080", "other") + row % (9000, "avc1.640033", "3840x2160", "huge")).encode()
    if p.path == "/tall/right.m3u8":
        return b'#EXTM3U\n#EXT-X-MAP:URI="film.mp4",BYTERANGE="800@0"\n#EXTINF:1,\n#EXT-X-BYTERANGE:9@800\nfilm.mp4\n#EXTINF:1,\n#EXT-X-BYTERANGE:9@809\nfilm.mp4\n'
    if p.path == "/tall/film.mp4":
        return raw
    if p.path.startswith("/cover/"):
        row = '#EXT-X-STREAM-INF:BANDWIDTH=%d,CODECS="%s",RESOLUTION=%s,VIDEO-RANGE=%s\n%s.m3u8\n'
        if p.path.endswith("master.m3u8"):
            return ("#EXTM3U\n" + row % (9000, "avc1.640020", "1080x1080", "SDR", "plain") + row % (7000, "hvc1.2.2", "2160x2160", "SDR", "low")
                    + row % (29000, "hvc1.2.2", "2160x2160", "SDR", "best") + row % (40000, "hvc1.2.2", "2160x2160", "PQ", "bright")).encode()
        if p.path.endswith(".m3u8"):
            return b"#EXTM3U\n#EXTINF:1,\n" + p.path.rsplit("/", 1)[1][:-5].encode() + b".mp4\n"
        if trouble["file"]:
            raise gone(trouble["file"])
        return fragments(b"encv") if "locked" in p.path and "best" in p.path else fragments(b"hvc1") if "best" in p.path else raw
    if "square-" in p.path:
        return drawing("RGB", (200, 200), "#204060" if "ours" in p.path else "#e0c020", "#cc3311", (20, 20, 120, 120))
    if "mark.png" in p.path:
        return drawing("RGBA", (900, 300), (0, 0, 0, 0), (250, 250, 250, 255), (100, 50, 799, 249))
    if p.path.endswith("Hue_sign.svg"):
        return drawing("RGB", (900, 900), "white", "black", (300, 100, 599, 799))
    if p.hostname == "commons.wikimedia.org" and p.path.endswith("Lind_logo.svg"):
        return drawing("RGB", (900, 300), "white", "black", (100, 50, 799, 249))
    if p.hostname == "commons.wikimedia.org" or p.hostname.endswith("mzstatic.com"):
        size = (1920, 1080) if "first" in p.path else (3240, 810) if "hero" in p.path else (1600, 1200)
        return drawing("RGB", size, "#336699", "#cc3311", (10, 10, 400, 400))
    raise gone(404)


print("Apple Music, asked the way its own page does")
apple = looks.Apple(pretend, pause=0)
check("the token is found in the page's script, and one that has run out is passed over", apple._token() == TOKEN)
check("an artist's page is read", apple.artist("us", "11")["name"] == "Tall Houses" and apple.artist("us", "99") is None)
check("the token is asked for once and used again", sum(c[1] == "/us/browse" for c in calls) == 2)
check("a namesake is not taken: the one with Joey's album is", apple.find("Hue", ["Night Bus"]) == ("us", "45"))
check("and nobody when no album is the same", apple.find("Hue", ["Something Else"]) is None)
trouble["apple"] = 500
try:
    apple.artist("us", "11")
    check("a server in trouble is not \"no such artist\"", False)
except looks.Gone as e:
    check("a server in trouble is not \"no such artist\"", "500" in str(e) and TOKEN not in str(e))
trouble["apple"] = None
link = lambda u: {"url": {"resource": u}}
check("MusicBrainz's links to Apple are read, old and new, each once", looks.apple_ids({"relations": [
    link("https://music.apple.com/us/artist/349736311"), link("https://itunes.apple.com/us/artist/id349736311"), link("https://music.apple.com/gb/artist/some-name/77"),
    link("https://music.apple.com/us/album/12"), link("https://example.com/artist/5")]}) == ["349736311", "77"])
check("files come only from Apple and Wikimedia", looks.allowed("https://is1-ssl.mzstatic.com/a.jpg") and not looks.allowed("http://is1-ssl.mzstatic.com/a.jpg")
      and not looks.allowed("https://mzstatic.com.example.org/a.jpg") and not looks.allowed("https://127.0.0.1/a.jpg"))

if Image:
    print("Logos")
    size = lambda got: Image.open(io.BytesIO(got[0])).convert("RGBA")
    one = size(looks.logo(drawing("RGBA", (900, 300), (0, 0, 0, 0), (10, 10, 10, 255), (100, 50, 799, 249))))
    check("a black one is made white and its empty edges go", one.size == (700, 200) and one.getpixel((350, 100)) == (255, 255, 255, 255))
    one = size(looks.logo(drawing("RGB", (900, 300), "white", "black", (100, 50, 799, 249))))
    check("a white ground goes too", one.size == (700, 200) and one.getpixel((350, 100)) == (255, 255, 255, 255))
    one = size(looks.logo(drawing("RGBA", (900, 300), (0, 0, 0, 0), (250, 180, 20, 255), (100, 50, 799, 249))))
    check("one in colour keeps it", one.getpixel((350, 100))[:3] == (250, 180, 20))
    one = size(looks.logo(drawing("RGBA", (900, 300), (0, 0, 0, 0), (140, 0, 0, 255), (100, 50, 799, 249))))
    check("one in a colour too dark to read is made white", one.getpixel((350, 100))[:3] == (255, 255, 255))
    im = Image.linear_gradient("L").resize((900, 300)).convert("RGB")
    out = io.BytesIO()
    im.save(out, "PNG")
    check("one on a picture is left out", looks.logo(out.getvalue()) is None)

    print("The video of an album's cover (0.6.43)")
    mine = [looks.tiny(Image.open(io.BytesIO(drawing("RGB", (90, 90), g, "#cc3311", (9, 9, 54, 54))))) for g in ("#f0f0f0", "#22405e")]
    del calls[:]
    got = looks.cover_video(apple, "Tall Houses", "First", mine)
    where = [c[1] for c in calls if c[0] == "mvod.itunes.apple.com"]
    check("the picture decides which album, in whichever store it is", got == looks.whole(fragments(b"hvc1"))[0] and where and all("/deluxe/" in p for p in where))
    check("the best one there is that isn't HDR, and only that file", where == ["/cover/deluxe/" + f for f in ("master.m3u8", "best.m3u8", "best.mp4")])
    check("each picture is looked at once, though two stores have it", sum("square-theirs" in c[1] for c in calls) == 2)
    check("only the names are sent", [c[2]["term"] for c in calls if c[1].endswith("/search")] == ["Tall Houses First"] * 2 and not any("@" in str(c[3]) for c in calls))
    check("one that can't be taken apart: the H.264 one instead", looks.cover_video(apple, "Tall Houses", "Second", mine) == done)
    check("nothing that looks like it: none", looks.cover_video(apple, "Tall Houses", "Third", mine) is None and looks.cover_video(apple, "Nobody", "Nothing", mine) is None)
    trouble["file"] = 503
    try:
        looks.cover_video(apple, "Tall Houses", "First", mine)
        check("a file that can't be had now is tried again later", False)
    except looks.Gone:
        check("a file that can't be had now is tried again later", True)
    trouble["file"] = None

    print("The looks of a library")
    said = []
    # The last build, and MusicBrainz's kept answers.
    ids = {n: "%08d-0000-4000-8000-000000000000" % n for n in (1, 2, 3, 4, 5, 6)}
    names = {1: "Tall Houses", 2: "Mira Vale", 3: "Oskar Lind", 4: "Hue", 5: "Ines Duarte", 6: "Guest Only"}
    links = {1: "11", 2: "22", 3: "33"}
    row = lambda key, title, n, nd: [key, title, names[n], ids[n], 2000, 0, 0, "", "", "", [], "", "", nd]
    lib = {"albums": [row("a1", "First", 1, "nd1"), row("a2", "Second", 1, "nd2"), row("a3", "Third", 2, "nd3"), row("a4", "Fourth", 3, "nd4"), row("a5", "Night Bus", 4, "nd5"),
                      row("a6", "Sixth", 5, "nd6")],
           "artists": [[ids[n], names[n], 0, 9, 0, None, [], ""] for n in ids]}
    json.dump(lib, open(os.path.join(HOME, "lib.json"), "w"))
    json.dump({ids[5]: {"f": "z.webp", "url": "https://commons.wikimedia.org/wiki/File:Ines_Logo.png"}, ids[3]: {"f": "x.webp", "url": "https://commons.wikimedia.org/wiki/File:Oskar_Lind_%282019%29.jpg"}, ids[2]: {"f": "y.webp", "src": "Deezer"}}, open(os.path.join(HOME, "photos.json"), "w"))
    for n in ids:
        rels = [link("https://music.apple.com/us/artist/" + links[n])] if n in links else []
        rels += [{"type": "wikidata", **link("https://www.wikidata.org/wiki/Q%d" % n)}]
        json.dump({"relations": rels}, open(os.path.join(HOME, "mb", "artist-%s.json" % ids[n]), "w"))
    rows = {r["name"]: r for r in atlas.looks_artists()}
    check("every artist with an album of their own, with link, item and photo", sorted(rows) == ["Hue", "Ines Duarte", "Mira Vale", "Oskar Lind", "Tall Houses"]
          and rows["Tall Houses"]["links"] == ["11"] and rows["Oskar Lind"]["photo"] == "Oskar Lind (2019).jpg" and rows["Hue"]["item"] == "Q4" and rows["Mira Vale"]["photo"] == "")
    asked = []
    marks = lambda items: asked.append(sorted(items)) or {"Q3": "Lind logo.svg", "Q4": "Hue sign.svg"}
    clock = [1000000]
    run = lambda: looks.refresh(HOME, atlas.looks_artists, marks, log=lambda *a: said.append(" ".join(map(str, a))), get=pretend, ua="Pretend/1 ( me@example.org )", pause=0, now=lambda: clock[0])
    del calls[:]
    run()
    kept = looks.load(HOME)
    look = lambda n: {k: v for k, v in kept[ids[n]].items() if k in looks.PARTS}
    film = kept[ids[1]]["video"]
    check("a video, its first picture and the logo", (film["w"], film["h"]) == (1920, 1080) and kept[ids[1]]["still"]["kind"] == "wide" and kept[ids[1]]["logo"]["by"] == "Apple Music")
    check("a photo of the artist beside the video, whose first picture may show nobody", kept[ids[1]]["photo"]["by"] == "Apple Music" and kept[ids[1]]["photo"]["f"] != kept[ids[1]]["still"]["f"]
          and any("face.png" in c[1] for c in calls) and [n for n in (2, 3, 4) if "photo" in kept[ids[n]]] == [])
    check("the video is H.264, 1080 lines, at the lowest rate", any(c[1] == "/tall/right.m3u8" for c in calls) and open(os.path.join(HOME, "looks", film["f"]), "rb").read() == done)
    check("a wide picture without the name drawn on it", any("hero.png" in c[1] for c in calls) and not any("withname" in c[1] for c in calls) and kept[ids[2]]["still"]["kind"] == "wide")
    check("an album's cover is no photo: Wikimedia's is taken, and its logo", kept[ids[3]]["still"]["by"] == "Wikimedia Commons" and kept[ids[3]]["still"]["kind"] == "photo" and kept[ids[3]]["logo"]["by"] == "Wikimedia Commons")
    check("without a link the artist is found by album", kept[ids[4]]["apple"] == "45" and kept[ids[4]]["still"]["kind"] == "photo")
    check("a sign without the name is no logo here", any("Hue_sign" in c[1] for c in calls) and "logo" not in kept[ids[4]])
    check("a \"photo\" that is a logo is no photo: that artist has nothing", look(5) == {} and not any("Ines" in c[1] for c in calls))
    check("no contact goes to Apple, and Wikimedia gets it", not any("example.org" in str(c[3]) for c in calls if "wikimedia" not in c[0]) and any("example.org" in str(c[3]) for c in calls if "wikimedia" in c[0]))
    check("logos are asked of Wikidata once, for everyone together", asked == [["Q1", "Q2", "Q3", "Q4", "Q5"]])
    check("the token is nowhere on disk or in the log", not any(TOKEN in open(os.path.join(d, f), "rb").read().decode("latin1") for d, _, fs in os.walk(HOME) for f in fs) and TOKEN not in str(said))
    del calls[:]
    run()
    check("a second time asks nobody anything", not calls)
    # As it was kept before there were photos beside a video.
    older = json.load(open(os.path.join(HOME, "looks.json")))
    for one in older["artists"].values():
        one.pop("pv")
        one.pop("photo", None)
    os.remove(os.path.join(HOME, "looks", kept[ids[1]]["photo"]["f"]))
    json.dump(older, open(os.path.join(HOME, "looks.json"), "w"))
    run()
    fetched = [c[1] for c in calls if c[0].endswith("mzstatic.com") or c[1].endswith(".mp4")]
    check("an artist with a video from before gets their photo, and nothing else is fetched", all({**one, "pv": looks.PHOTO_V} == kept[i] for i, one in looks.load(HOME).items()) and len(fetched) == 1 and "face.png" in fetched[0]
          and len([c for c in calls if "/artists/" in c[1]]) == 1)
    del calls[:]
    run()
    check("and that once", not calls)
    # Artists whose photo at Apple is only a sign.
    beside, keeper, apple = looks.BESIDE, looks.Keeper(os.path.join(HOME, "looks"), pretend, lambda *a: None, "Pretend/1"), looks.Apple(pretend, 0)
    tall = {"id": ids[1], "name": "Tall Houses", "albums": ["First"], "links": ["11"], "photo": "Tall Houses live.jpg"}
    seen = {}
    for how in ("commons", "none"):
        looks.BESIDE = {"11": how}
        seen[how] = looks.look_of(keeper, apple, tall, {})
    looks.BESIDE = {"11": "commons"}
    seen["nobody's"] = looks.look_of(keeper, apple, {**tall, "photo": ""}, {})
    looks.BESIDE = beside
    check("one whose photo at Apple is a sign has Wikimedia's, or none", seen["commons"][0]["photo"]["by"] == "Wikimedia Commons" and "photo" not in seen["none"][0] and "photo" not in seen["nobody's"][0]
          and all(look["video"] == film and look["still"]["by"] == "Apple Music" and not sad for look, sad in seen.values()))
    os.remove(os.path.join(HOME, "looks", seen["commons"][0]["photo"]["f"]))
    del calls[:]
    clock[0] += 15 * 86400
    run()
    check("two weeks on the pages are read again and no file is fetched twice", any(c[0] == "amp-api.music.apple.com" for c in calls) and not any(c[0].endswith("mzstatic.com") or c[1].endswith(".mp4") for c in calls))
    clock[0] += 15 * 86400
    trouble["apple"] = 503
    before = looks.load(HOME)
    run()
    after = looks.load(HOME)
    check("when Apple doesn't answer, everything stays and is tried again the next day", all({**before[i], "next": 0} == {**after[i], "next": 0} for i in before) and after[ids[1]]["next"] == clock[0] + 86400)
    trouble["apple"] = None
    clock[0] += 2 * 86400
    was = after[ids[1]]["logo"]["f"]
    ARTISTS["11"]["editorialArtwork"]["musicContentColorLogoTrimmed"] = art("newmark.png/mark", 2880, 700)
    lib["albums"] = [r for r in lib["albums"] if r[3] != ids[2]]
    json.dump(lib, open(os.path.join(HOME, "lib.json"), "w"))
    run()
    after = looks.load(HOME)
    files = set(os.listdir(os.path.join(HOME, "looks")))
    check("a new logo takes the old one's place, and files nobody has go", after[ids[1]]["logo"]["f"] != was and was not in files and ids[2] not in after and before[ids[2]]["still"]["f"] not in files and film["f"] in files)
    open(os.path.join(HOME, "lib.json"), "w").write("{}")
    run()
    check("a library that can't be read removes nothing", looks.load(HOME) == after and set(os.listdir(os.path.join(HOME, "looks"))) == files)
    json.dump(lib, open(os.path.join(HOME, "lib.json"), "w"))
else:
    print("  skipped: no Pillow here, so no pictures")
    os.makedirs(os.path.join(HOME, "looks"), exist_ok=True)
    film = {"f": "0" * 20 + ".mp4"}
    open(os.path.join(HOME, "looks", film["f"]), "wb").write(done)

print("What a player asks for")
handler = next(v for v in vars(atlas).values() if isinstance(v, type) and issubclass(v, atlas.BaseHTTPRequestHandler) and v is not atlas.BaseHTTPRequestHandler)
srv = atlas.ThreadingHTTPServer(("127.0.0.1", 0), handler)
threading.Thread(target=srv.serve_forever, daemon=True).start()


def ask(path, method="GET", **headers):
    c = http.client.HTTPConnection("127.0.0.1", srv.server_address[1], timeout=10)
    c.request(method, "/atlas" + path, None, headers)
    r = c.getresponse()
    got = r.status, dict(r.getheaders()), r.read()
    c.close()
    return got


if Image:
    code, _, body = ask("/api/looks")
    got = json.loads(body)["artists"]
    tall = next(a for a in got if a["name"] == "Tall Houses")
    check("GET /api/looks: whose it is by Navidrome's album ids, and the files", code == 200 and tall["albums"] == ["nd1", "nd2"] and tall["video"]["f"] == film["f"] and tall["video"]["s"] == seconds
          and set(tall) == {"id", "name", "albums", "video", "still", "logo", "photo"})
    check("artists with nothing are left out, and Apple's numbers stay here", [a["name"] for a in got] == ["Hue", "Oskar Lind", "Tall Houses"] and '"apple"' not in body.decode())
path = "/looks/" + film["f"]
code, head, body = ask(path)
check("a video whole", code == 200 and body == done and head["Content-Type"] == "video/mp4" and head["Accept-Ranges"] == "bytes" and "immutable" in head["Cache-Control"])
code, head, body = ask(path, Range="bytes=0-1")
check("its first two bytes", code == 206 and body == done[:2] and head["Content-Range"] == "bytes 0-1/%d" % len(done))
code, head, body = ask(path, Range="bytes=100-")
check("from somewhere to the end", code == 206 and body == done[100:] and head["Content-Range"] == "bytes 100-%d/%d" % (len(done) - 1, len(done)))
code, head, body = ask(path, Range="bytes=-7")
check("the last seven", code == 206 and body == done[-7:])
check("past the end is refused", ask(path, Range="bytes=%d-" % len(done))[0] == 416)
code, head, body = ask(path, "HEAD")
check("HEAD says how long it is", code == 200 and head["Content-Length"] == str(len(done)) and body == b"")
open(os.path.join(HOME, "looks", "f" * 20 + ".webp.json"), "w").write("null")
check("nothing else in Atlas's folder is served", all(ask("/looks/" + p)[0] == 404 for p in ("../lib.json", "..%2Flib.json", "%2e%2e/lib.json", "f" * 20 + ".webp.json", "0.mp4", "")))
srv.shutdown()
shutil.rmtree(TMP, ignore_errors=True)
if bad:
    print("%d wrong" % len(bad))
    sys.exit(1)

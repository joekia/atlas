"""What an artist's page is dressed in: a video or a wide photo behind the name, and the artist's own logo.

Joey, Dec 21, 2026: "What bout the videos Apple Music uses?", then "Build it".

- The video, the wide pictures and most logos are what Apple Music's own artist page shows, read from the same
  catalogue the animated covers come from (scripts/animated_cover.py). It is not an official service: when it stops
  answering, what was saved stays.
- Which Apple artist is Joey's comes from the link on the artist's MusicBrainz page. Without one, a search counts only
  when Apple's artist has an album Joey has too, so a namesake is never taken.
- Logos Apple does not have, and photos, come from Wikimedia, by the artist's Wikidata item.

Everything is kept in atlas/looks/ (never in the music folders) with looks.json saying whose is what. Only the artist's
name and album titles are ever sent, with no contact in the User-Agent for Apple. Standard library and Pillow.
"""
import base64
import hashlib
import io
import json
import os
import re
import struct
import threading
import time
import unicodedata
import urllib.error
import urllib.parse
import urllib.request
from difflib import SequenceMatcher

LOOKS_V = 1                       # raise it when what is made of a picture changes: everything is then made again
PARTS = ("video", "still", "logo", "photo")      # what a look can have a file for
PHOTO_V = 2                       # raise it when BESIDE changes: the artists with a video are then looked up once more
AGAIN = 14 * 86400                # an artist is looked up again after this long
SOON = 86400                      # and after this long when something could not be fetched
FRONTS = ("us", "tw", "jp", "kr")
PAGE = "https://music.apple.com"
API = "https://amp-api.music.apple.com"
BROWSER = ("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 "
           "(KHTML, like Gecko) Version/17.0 Safari/605.1.15")
TOKEN = re.compile(r"eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{20,}")
APPLE_LINK = re.compile(r"//(?:music|itunes|geo\.music)\.apple\.com/(?:[a-z]{2}/)?artist/(?:[^/?]+/)?(?:id)?(\d+)")
HOSTS = (".mzstatic.com", ".itunes.apple.com", "commons.wikimedia.org", "upload.wikimedia.org")
MOST = 120 * 1024 * 1024          # no video or picture is bigger
NAME = re.compile(r"[0-9a-f]{20}\.(?:mp4|webp)")

# The wide pictures of an Apple artist page, the best first. "storeFlowcase" is left out: it has the name drawn on it.
WIDE = ("centeredFullscreenBackground", "subscriptionHero", "bannerUber")
# Apple artists whose own pictures are only a logo or a pattern (looked at one by one, Dec 21, 2026): the photo on
# Wikimedia instead, or Apple's square one.
PICKS = {"1053549": "commons", "657515": "commons", "6562624": "commons", "465707": "commons", "889780": "commons",
         "442122051": "photo"}
# The same for artists with a video, whose photo stands beside it (Dec 22, 2026). Apple's is only a sign or a drawing:
# Wikimedia's photo for twenty one pilots, alt-J and Pink Floyd, and none for The Rolling Stones and Still Woozy, whose
# video starts with their face. Joji's sign stays: Wikimedia's photo is 219 pixels wide.
BESIDE = {"349736311": "commons", "494311026": "commons", "487143": "commons", "1249595": "none", "1241048285": "none"}


class Gone(Exception):
    """Something could not be had now. It is tried again tomorrow."""


# ---------------------------------------------------------------- fetching

def fetch(url, headers=None, timeout=60, most=MOST):
    req = urllib.request.Request(url, headers={"User-Agent": BROWSER, **(headers or {})})
    with urllib.request.urlopen(req, timeout=timeout) as r:
        data = r.read(most + 1)
    if len(data) > most:
        raise Gone("that file is too big")
    return data


def allowed(url):
    """Pictures and videos come from Apple's and Wikimedia's own servers, whatever an answer says."""
    p = urllib.parse.urlsplit(url)
    host = p.hostname or ""
    return p.scheme == "https" and any(host == h or (h.startswith(".") and host.endswith(h)) for h in HOSTS)


def pick_token(text, now=None):
    """The first Apple Music web token in a page or script: a JWT signed ES256 that is good for another hour."""
    def part(seg):
        try:
            return json.loads(base64.urlsafe_b64decode(seg + "=" * (-len(seg) % 4)))
        except ValueError:
            return None
    for m in TOKEN.finditer(text):
        head, body = (part(seg) for seg in m.group(0).split(".")[:2])
        if isinstance(head, dict) and head.get("alg") == "ES256" and isinstance(body, dict):
            exp = body.get("exp")
            if not isinstance(exp, (int, float)) or exp > (now or time.time()) + 3600:
                return m.group(0)
    return None


class Apple:
    """Apple Music's catalogue, asked the way its own web page does. The token its page gives every visitor stays in
    memory: it is never written down or logged."""

    def __init__(self, get=fetch, pause=0.25):
        self.get, self.pause, self.token = get, pause, None

    def _token(self):
        for page in ("/us/browse", "/us/new", "/"):
            html = self.get(PAGE + page, timeout=20).decode("utf-8", "replace")
            got = pick_token(html)
            if got:
                return got
            scripts = [urllib.parse.urljoin(PAGE + "/", s) for s in re.findall(r'(?:src|href)=["\']([^"\']+\.js)["\']', html)]
            scripts = sorted((s for s in dict.fromkeys(scripts) if urllib.parse.urlsplit(s).hostname == "music.apple.com"),
                             key=lambda s: "index" not in s)
            for s in scripts[:40]:
                try:
                    got = pick_token(self.get(s, timeout=30).decode("utf-8", "replace"))
                except (urllib.error.URLError, OSError):
                    continue
                if got:
                    return got
        raise Gone("Apple Music's page gave no token")

    def ask(self, path, **params):
        """The answer, or None when there is no such thing. Anything else that goes wrong is Gone."""
        url = API + path + ("?" + urllib.parse.urlencode(params) if params else "")
        for attempt in range(3):
            try:
                self.token = self.token or self._token()
                time.sleep(self.pause)
                return json.loads(self.get(url, {"Authorization": "Bearer " + self.token, "Origin": PAGE, "Referer": PAGE + "/"}, 20))
            except urllib.error.HTTPError as e:
                if e.code in (400, 404):
                    return None
                if e.code in (401, 403) and attempt == 0:
                    self.token = None
                elif e.code == 429 and attempt < 2:
                    time.sleep(self.pause * 40 * (attempt + 1))
                else:
                    raise Gone("Apple Music answered HTTP %d" % e.code) from None
            except (urllib.error.URLError, OSError, ValueError) as e:
                raise Gone("Apple Music can't be reached (%s)" % type(e).__name__) from None
        raise Gone("Apple Music refused")

    def artist(self, front, aid):
        got = self.ask("/v1/catalog/%s/artists/%s" % (front, aid), extend="editorialVideo,editorialArtwork")
        rows = (got or {}).get("data") or []
        return rows[0].get("attributes") or {} if rows else None

    def find(self, name, albums):
        """An artist found by name: (storefront, id), only when Apple's artist has an album of Joey's too."""
        term = re.sub(r"\s+", " ", re.sub(r'[<>|:"]', " ", unicodedata.normalize("NFKC", name))).strip()
        for front in FRONTS:
            got = self.ask("/v1/catalog/%s/search" % front, term=term, types="artists", limit=5) or {}
            best = None
            for one in (((got.get("results") or {}).get("artists") or {}).get("data")) or []:
                like = alike(name, (one.get("attributes") or {}).get("name") or "")
                if like < 0.85 and name.isascii():
                    continue
                theirs = self.ask("/v1/catalog/%s/artists/%s/albums" % (front, one["id"]), limit=100) or {}
                theirs = [(a.get("attributes") or {}).get("name") or "" for a in theirs.get("data") or []]
                same = sum(any(alike(mine, other) > 0.88 for other in theirs) for mine in albums)
                if same and (like >= 0.85 or same == len(albums)) and (best is None or (same, like) > best[0]):
                    best = ((same, like), one["id"])
            if best:
                return front, best[1]
        return None


def plain(s):
    s = re.sub(r"\s*[\(\[].*?[\)\]]", "", unicodedata.normalize("NFKC", s or "").lower())
    return re.sub(r"[^\w]+", " ", re.sub(r"\s+-\s+(single|ep)$", "", s)).strip()


def alike(a, b):
    a, b = plain(a), plain(b)
    return SequenceMatcher(None, a, b).ratio() if a and b else 0


def apple_ids(mb):
    """The Apple artists a MusicBrainz artist page links to, in its order."""
    urls = [((r or {}).get("url") or {}).get("resource") or "" for r in (mb or {}).get("relations") or []]
    return list(dict.fromkeys(m.group(1) for m in map(APPLE_LINK.search, urls) if m))


# ---------------------------------------------------------------- the video

def video_file(master_url, get=fetch, width=1920, kind="avc1", best=False):
    """The address of the one file behind an HLS playlist: H.264 (every Mac and Windows plays it), as wide as `width`
    or the widest under it, at the lowest rate Apple has at that size, or with `best` at the highest. `kind` "hvc1" is
    HEVC, the only one Apple has above 1080. None in HDR is taken: a cover would shine brighter than the page."""
    rows, lines = [], get(master_url, timeout=30).decode("utf-8", "replace").splitlines()
    for line, after in zip(lines, lines[1:]):
        if line.startswith("#EXT-X-STREAM-INF:") and kind in line and after and not after.startswith("#") and not re.search("VIDEO-RANGE=(PQ|HLG)", line):
            res, rate = re.search(r"RESOLUTION=(\d+)x", line), re.search(r"[:,]BANDWIDTH=(\d+)", line)
            if res and rate and int(res.group(1)) <= width:
                rows.append((-int(res.group(1)), int(rate.group(1)) * (-1 if best else 1), urllib.parse.urljoin(master_url, after.strip())))
    if not rows:
        return None
    media = min(rows)[2]
    text = get(media, timeout=30).decode("utf-8", "replace")
    files = {line.strip() for line in text.splitlines() if line.strip() and not line.startswith("#")}
    if "#EXT-X-KEY" in text or len(files) != 1:
        return None
    return urllib.parse.urljoin(media, files.pop())


def boxes(b, a=0, z=None):
    """The boxes of an MP4 between two places: (kind, start of what is in it, end)."""
    z = len(b) if z is None else z
    while a + 8 <= z:
        n, kind = struct.unpack(">I4s", b[a:a + 8])
        head = 8
        if n == 1:
            n, head = struct.unpack(">Q", b[a + 8:a + 16])[0], 16
        elif n == 0:
            n = z - a
        if n < head or a + n > z:
            raise ValueError("a broken MP4")
        yield kind, a + head, a + n
        a += n


def box(kind, *parts):
    body = b"".join(parts)
    return struct.pack(">I4s", 8 + len(body), kind) + body


def runs(values):
    """[5, 5, 7] -> [(2, 5), (1, 7)], as stts and ctts want them."""
    out = []
    for v in values:
        if out and out[-1][1] == v:
            out[-1][0] += 1
        else:
            out.append([1, v])
    return out


def whole(b):
    """An ordinary MP4 (its index in front, one table of pictures) from one made of fragments, which is how Apple
    stores them and what not every player loops or measures well. The pictures are the same bytes. Returns the file
    and its width, height and seconds. Only what Apple sends is understood: one video track, no sound."""
    top = list(boxes(b))
    moov = next((a, z) for k, a, z in top if k == b"moov")
    inside = {k: (a, z) for k, a, z in boxes(b, *moov)}
    if sum(k == b"trak" for k, _, _ in boxes(b, *moov)) != 1 or b"mvex" not in inside:
        raise ValueError("not one track in fragments")
    trex = next((a, z) for k, a, z in boxes(b, *inside[b"mvex"]) if k == b"trex")
    preset = struct.unpack(">IIII", b[trex[0] + 8:trex[0] + 24])          # description, duration, size, flags
    sizes, lasts, shifts, keys, chunks, data = [], [], [], [], [], []
    for kind, a, z in top:
        if kind != b"moof":
            continue
        trafs = [(x, y) for k, x, y in boxes(b, a, z) if k == b"traf"]
        if len(trafs) != 1:
            raise ValueError("more than one track")
        base, given = a - 8, list(preset)
        for k, x, y in boxes(b, *trafs[0]):
            if k == b"tfhd":
                flags, at = struct.unpack(">I", b[x:x + 4])[0] & 0xFFFFFF, x + 8
                if flags & 1:
                    base, at = struct.unpack(">Q", b[at:at + 8])[0], at + 8
                for bit, which in ((2, 0), (8, 1), (0x10, 2), (0x20, 3)):
                    if flags & bit:
                        given[which], at = struct.unpack(">I", b[at:at + 4])[0], at + 4
            elif k == b"trun":
                word, count = struct.unpack(">II", b[x:x + 8])
                flags, version, at = word & 0xFFFFFF, word >> 24, x + 8
                if not flags & 1:
                    raise ValueError("pictures with no place")
                start, at = base + struct.unpack(">i", b[at:at + 4])[0], at + 4
                first = None
                if flags & 4:
                    first, at = struct.unpack(">I", b[at:at + 4])[0], at + 4
                began = start
                for n in range(count):
                    last, size, how, shift = given[1], given[2], given[3], 0
                    if flags & 0x100:
                        last, at = struct.unpack(">I", b[at:at + 4])[0], at + 4
                    if flags & 0x200:
                        size, at = struct.unpack(">I", b[at:at + 4])[0], at + 4
                    if flags & 0x400:
                        how, at = struct.unpack(">I", b[at:at + 4])[0], at + 4
                    elif n == 0 and first is not None:
                        how = first
                    if flags & 0x800:
                        shift, at = struct.unpack(">i" if version else ">I", b[at:at + 4])[0], at + 4
                    if not how & 0x10000:
                        keys.append(len(sizes) + 1)
                    sizes.append(size)
                    lasts.append(last)
                    shifts.append(shift)
                    start += size
                if at > y or start > len(b):
                    raise ValueError("a broken MP4")
                chunks.append(count)
                data.append(b[began:start])
    if not sizes or not keys or keys[0] != 1:
        raise ValueError("no pictures")
    # A shift may be below nothing in a fragment. An ordinary table counts from the first picture shown.
    least = min(shifts)
    shifts = [s - least for s in shifts]
    ticks = sum(lasts)
    seen = {}

    def remade(a, z, places):
        """What is in a box, with its length in time and its tables of pictures put right. `places` are the chunks'."""
        out = []
        for k, x, y in boxes(b, a, z):
            body = b[x:y]
            if k in (b"mvex", b"edts", b"udta", b"meta"):
                continue
            if k in (b"trak", b"mdia", b"minf"):
                body = remade(x, y, places)
            elif k in (b"mvhd", b"mdhd"):
                wide = body[0] == 1
                scale = struct.unpack(">I", body[20:24] if wide else body[12:16])[0]
                seen[k] = scale
                body = (body[:24] + struct.pack(">Q", ticks) + body[32:]) if wide else (body[:16] + struct.pack(">I", ticks) + body[20:])
            elif k == b"tkhd":
                wide = body[0] == 1
                body = (body[:28] + struct.pack(">Q", ticks) + body[36:]) if wide else (body[:20] + struct.pack(">I", ticks) + body[24:])
                seen[k] = tuple(n >> 16 for n in struct.unpack(">II", body[-8:]))
            elif k == b"hdlr" and body[8:12] != b"vide":
                raise ValueError("not a video")
            elif k == b"stbl":
                stsd = next(b[p:q] for kk, p, q in boxes(b, x, y) if kk == b"stsd")
                if stsd[12:16] not in (b"avc1", b"avc3", b"hvc1"):
                    raise ValueError("not H.264 or HEVC, or locked")
                times, moved, groups = runs(lasts), runs(shifts), []
                for n, count in enumerate(chunks):
                    if not groups or groups[-1][1] != count:
                        groups.append((n + 1, count))
                body = b"".join((
                    box(b"stsd", stsd),
                    box(b"stts", struct.pack(">II", 0, len(times)), *(struct.pack(">II", *t) for t in times)),
                    box(b"ctts", struct.pack(">II", 0, len(moved)), *(struct.pack(">II", *t) for t in moved)),
                    box(b"stss", struct.pack(">II", 0, len(keys)), struct.pack(">%dI" % len(keys), *keys)),
                    box(b"stsc", struct.pack(">II", 0, len(groups)), *(struct.pack(">III", n, count, 1) for n, count in groups)),
                    box(b"stsz", struct.pack(">III", 0, 0, len(sizes)), struct.pack(">%dI" % len(sizes), *sizes)),
                    box(b"stco", struct.pack(">II", 0, len(places)), struct.pack(">%dI" % len(places), *places))))
            out.append(box(k, body))
        # The first picture shown is not the first one stored: an edit list says where showing starts.
        return b"".join(out)

    front = box(b"ftyp", b"isom", struct.pack(">I", 0x200), b"isomiso2avc1mp41")
    length = len(front) + len(box(b"moov", remade(*moov, [0] * len(data)))) + 8
    places = []
    for part in data:
        places.append(length)
        length += len(part)
    if length >= 1 << 32 or ticks >= 1 << 32:
        raise ValueError("too long")
    index = box(b"moov", with_edit(remade(*moov, places), shifts[0]))
    if shifts[0]:
        extra = len(index) - len(box(b"moov", remade(*moov, places)))
        index = box(b"moov", with_edit(remade(*moov, [p + extra for p in places]), shifts[0]))
    if seen[b"mvhd"] != seen[b"mdhd"]:
        raise ValueError("two clocks")
    w, h = seen[b"tkhd"]
    return front + index + box(b"mdat", *data), w, h, round(ticks / seen[b"mdhd"], 2)


def with_edit(moov, start):
    """The same index with an edit list that starts showing at `start`, so a loop has no gap at its beginning."""
    if not start:
        return moov
    out = []
    for k, a, z in boxes(moov):
        body = moov[a:z]
        if k == b"trak":
            parts = [(kk, body[p:q]) for kk, p, q in boxes(body)]
            tkhd = next(p for kk, p in parts if kk == b"tkhd")
            wide = tkhd[0] == 1
            last = struct.unpack(">Q", tkhd[28:36])[0] if wide else struct.unpack(">I", tkhd[20:24])[0]
            edts = box(b"edts", box(b"elst", struct.pack(">IIIiI", 0, 1, last, start, 0x10000)))
            body = b"".join(box(kk, p) + (edts if kk == b"tkhd" else b"") for kk, p in parts)
        out.append(box(k, body))
    return b"".join(out)


# ---------------------------------------------------------------- the video of an album's cover (0.6.43)

SAME = 14                         # how far apart two pictures of one cover are at the most, of 255 (see `apart`)
COVER_MOST = 200 * 1024 * 1024    # the best video of a cover is 10 to 80 MB


def tiny(im):
    """A picture as a few dots, to be laid beside another."""
    from PIL import Image
    return im.convert("RGB").resize((24, 24), Image.BOX).tobytes()


def apart(a, b):
    """How far apart two tiny pictures are: the mean difference of their dots, 0 to 255."""
    return sum(abs(x - y) for x, y in zip(a, b)) / len(a)


def cover_videos(apple, artist, title):
    """The square videos of Apple's albums that could be this one, one storefront after the other, in each the likeliest
    name first: (playlist, its first picture)."""
    term = re.sub(r"\s+", " ", re.sub(r'[<>|:"]', " ", unicodedata.normalize("NFKC", "%s %s" % (artist, title)))).strip()
    given = set()
    for front in FRONTS:
        got = apple.ask("/v1/catalog/%s/search" % front, term=term, types="albums", limit=25, extend="editorialVideo") or {}
        found = {}
        for one in (((got.get("results") or {}).get("albums") or {}).get("data")) or []:
            facts = one.get("attributes") or {}
            for which in ("motionDetailSquare", "motionSquareVideo1x1"):
                video = (facts.get("editorialVideo") or {}).get(which) or {}
                if video.get("video") and sized(video.get("previewFrame"), 200, 200):
                    found.setdefault(video["video"], (alike(title, facts.get("name") or ""), video["previewFrame"]))
                    break
        for url in sorted(found, key=lambda url: -found[url][0]):
            if url not in given:
                given.add(url)
                yield url, found[url][1]


def cover_video(apple, artist, title, mine):
    """Apple's own video of an album's cover, at the best quality it has: the file, or None when Apple has none that
    looks like `mine`, tiny pictures out of the cover here. The picture decides, not the name: an album has editions,
    and a namesake has another cover. Gone when Apple can't be asked now."""
    try:
        for url, art in cover_videos(apple, artist, title):
            if not (allowed(url) and allowed(sized(art, 200, 200))):
                continue
            shown = tiny_file(apple.get(sized(art, 200, 200), timeout=30))
            if min(apart(shown, one) for one in mine) > SAME:
                continue
            for kind, width in (("hvc1", 2160), ("avc1", 1080)):
                file = video_file(url, apple.get, width, kind, best=True)
                try:
                    if file and allowed(file):
                        return whole(apple.get(file, timeout=300, most=COVER_MOST))[0]
                except (ValueError, StopIteration, struct.error):
                    continue               # not one this can take apart: the other kind
    except OSError as e:                   # urllib's errors are OSErrors
        raise Gone("Apple's file can't be had (%s)" % type(e).__name__) from None
    return None


def tiny_file(data):
    from PIL import Image
    with Image.open(io.BytesIO(data)) as im:
        return tiny(im)


# ---------------------------------------------------------------- pictures

def sized(art, w, h, kind="jpg"):
    """The address of an Apple picture at a size. Their addresses end in "{w}x{h}bb.jpg" or the like."""
    url = art.get("url") if isinstance(art, dict) else None
    return re.sub(r"\{w\}x\{h\}[^/]*$", "%dx%dbb.%s" % (w, h, kind), url) if isinstance(url, str) and "{w}x{h}" in url else None


def fitted(art, w, h):
    """The size of an Apple picture that fits in w by h, never larger than it is."""
    aw, ah = max(1, int(art.get("width") or w)), max(1, int(art.get("height") or h))
    by = min(1, w / aw, h / ah)
    return max(1, round(aw * by)), max(1, round(ah * by))


def still(data, w=2160, h=1440):
    """A photo as Atlas keeps it: a WebP that fits in w by h. Returns the file and its size."""
    from PIL import Image, ImageOps
    with Image.open(io.BytesIO(data)) as im:
        im = ImageOps.exif_transpose(im).convert("RGB")
        im.thumbnail((w, h), Image.LANCZOS)
        out = io.BytesIO()
        im.save(out, "WEBP", quality=84, method=5)
        return out.getvalue(), im.width, im.height


def logo(data, w=1400, h=560):
    """A logo ready to stand on a dark, coloured page: nothing behind it, no empty edges, and one too dark to be read
    there (black, a deep red) made white. A drawing on a plain ground gets the ground taken away. None when there is a
    picture behind it."""
    from PIL import Image, ImageChops, ImageStat
    with Image.open(io.BytesIO(data)) as im:
        im = im.convert("RGBA")
        im.thumbnail((2400, 2400), Image.LANCZOS)
    clear = im.getchannel("A")
    if clear.getextrema()[0] > 250:
        rgb = im.convert("RGB")
        x, y = rgb.width - 1, rgb.height - 1
        edge = [rgb.getpixel(p) for p in ((0, 0), (x, 0), (0, y), (x, y), (x // 2, 0), (x // 2, y), (0, y // 2), (x, y // 2))]
        ground = edge[0]
        if any(max(abs(a - b) for a, b in zip(one, ground)) > 14 for one in edge):
            return None
        off = ImageChops.difference(rgb, Image.new("RGB", rgb.size, ground))
        clear = ImageChops.lighter(ImageChops.lighter(off.getchannel(0), off.getchannel(1)), off.getchannel(2))
        most = clear.getextrema()[1]
        if most < 60:
            return None
        clear = clear.point([0 if v < 10 else min(255, round(v * 255 / most * 1.15)) for v in range(256)])
        im.putalpha(clear)
    found = clear.point([255 if v > 12 else 0 for v in range(256)]).getbbox()
    if not found or found[2] - found[0] < 40 or found[3] - found[1] < 12:
        return None
    im = im.crop(found)
    clear = im.getchannel("A")
    solid = clear.point([255 if v > 128 else 0 for v in range(256)])
    if not solid.getextrema()[1]:
        return None
    grey = ImageStat.Stat(im.convert("RGB").convert("HSV").getchannel("S"), solid).mean[0] < 60
    curve = [round(255 * (v / 3294.6 if v <= 10 else ((v / 255 + 0.055) / 1.055) ** 2.4)) for v in range(256)]
    light = sum(ImageStat.Stat(im.getchannel(c).point(curve), solid).mean[0] / 255 * much for c, much in (("R", .2126), ("G", .7152), ("B", .0722)))
    if light < (0.2 if grey else 0.1):
        im = Image.merge("RGBA", (Image.new("L", im.size, 255),) * 3 + (clear,))
    im.thumbnail((w, h), Image.LANCZOS)
    out = io.BytesIO()
    im.save(out, "WEBP", lossless=True, method=5, exact=False)
    return out.getvalue(), im.width, im.height


# ---------------------------------------------------------------- one artist

def choose(found, aid):
    """What Apple has for an artist: the video's playlist and first picture, the still, and the logo, as addresses. The
    first picture of a video need not show anybody, so an artist with one has their "photo" beside it."""
    video = ((found.get("editorialVideo") or {}).get("motionArtistWide16x9")
             or (found.get("editorialVideo") or {}).get("motionArtistFullscreen16x9") or {})
    art, out, pick = found.get("editorialArtwork") or {}, {}, PICKS.get(aid)
    if isinstance(video.get("video"), str):
        out["video"] = video["video"]
        if video.get("previewFrame"):
            out["still"] = (sized(video["previewFrame"], *fitted(video["previewFrame"], 1920, 1080)), "wide")
    photo = found.get("artwork") or {}
    photo = photo if photo.get("url") and "/thumb/Music" not in str(photo["url"]) else None      # that one is an album's cover
    if out.get("still"):
        if photo and pick != "commons" and aid not in BESIDE:
            out["photo"] = sized(photo, *fitted(photo, 1440, 1440))
    elif pick != "commons":
        wide = next((art[k] for k in WIDE if isinstance(art.get(k), dict)), None) if pick != "photo" else None
        if wide:
            out["still"] = (sized(wide, *fitted(wide, 3240, 1440)), "wide")
        elif photo:
            out["still"] = (sized(photo, *fitted(photo, 1440, 1440)), "photo")
    mark = art.get("musicContentColorLogoTrimmed")
    if isinstance(mark, dict):
        out["logo"] = sized(mark, *fitted(mark, 1400, 1400), kind="png")
    if out.get("still") and not out["still"][0]:
        del out["still"]
    return {k: v for k, v in out.items() if v}


class Keeper:
    """The folder of looks and its list. One artist at a time; what was fetched is never fetched again."""

    def __init__(self, folder, get=fetch, log=print, ua=None):
        self.folder, self.get, self.log, self.ua = folder, get, log, ua
        self.bytes = 0

    def keep(self, url, ending, make):
        """The file made of what is at an address: (name, facts). `make` turns the bytes into the file and its facts."""
        if not allowed(url):
            raise Gone("an address that isn't Apple's or Wikimedia's")
        name = hashlib.sha1(("%d %s" % (LOOKS_V, url)).encode()).hexdigest()[:20] + ending
        path = os.path.join(self.folder, name)
        facts = path + ".json"
        try:
            with open(facts, encoding="utf-8") as f:
                kept = json.load(f)
            if kept is None or os.path.getsize(path):
                return name if kept else None, kept
        except (OSError, ValueError):
            pass
        try:
            # Wikimedia asks programs to say who they are. Apple is told nothing.
            data = self.get(url, {"User-Agent": self.ua} if self.ua and "wikimedia.org" in url else None)
        except (urllib.error.URLError, OSError) as e:
            if getattr(e, "code", 0) in (400, 404):
                return None, None
            raise Gone("a file can't be fetched (%s)" % type(e).__name__) from None
        try:
            made = make(data)
        except Exception as e:      # a picture or video nothing can be made of: the page does without it
            self.log("looks: nothing can be made of", url[:100], type(e).__name__, e)
            made = None
        kept = made[1] if made else None
        if made:
            write(path, made[0])
            self.bytes += len(made[0])
        write(facts, json.dumps(kept).encode())
        return (name, kept) if made else (None, None)

    def picture(self, url, make, **more):
        name, facts = self.keep(url, ".webp", lambda data: (lambda m: m and (m[0], {"w": m[1], "h": m[2]}))(make(data)))
        return {"f": name, **facts, **more} if name else None

    def video(self, url):
        name, facts = self.keep(url, ".mp4", lambda data: (lambda m: (m[0], {"w": m[1], "h": m[2], "s": m[3]}))(whole(data)))
        return {"f": name, **facts} if name else None


def write(path, data):
    with open(path + ".tmp", "wb") as f:
        f.write(data)
    os.replace(path + ".tmp", path)


def commons(name, width):
    return "https://commons.wikimedia.org/wiki/Special:FilePath/%s?width=%d" % (urllib.parse.quote(name.replace(" ", "_")), width)


def look_of(keeper, apple, artist, old):
    """One artist's look: {"apple", "front", "video", "still", "logo", "photo"} and whether anything is still to be tried."""
    now, trouble = {}, None
    try:
        at = [(old["front"], old["apple"])] if old.get("apple") else [("us", one) for one in artist["links"]]
        found = None
        for front, aid in at:
            found = apple.artist(front, aid)
            if found:
                break
        if not found:
            got = apple.find(artist["name"], artist["albums"])
            if got:
                front, aid = got
                found = apple.artist(front, aid)
        chosen = choose(found, aid) if found else {}
        if found:
            now.update(apple=aid, front=front)
        if chosen.get("video"):
            url = video_file(chosen["video"], keeper.get)
            film = keeper.video(url) if url else None
            if film:
                now["video"] = film
        if chosen.get("still"):
            now["still"] = keeper.picture(chosen["still"][0], still, kind=chosen["still"][1], by="Apple Music")
        if chosen.get("logo"):
            now["logo"] = keeper.picture(chosen["logo"], logo, by="Apple Music")
        if chosen.get("photo"):
            now["photo"] = keeper.picture(chosen["photo"], still, by="Apple Music")
    except (Gone, urllib.error.URLError, OSError, KeyError, TypeError, ValueError) as e:
        trouble = "%s: %s" % (type(e).__name__, e) if not isinstance(e, Gone) else str(e)
        now = {k: v for k, v in {**old, **now}.items() if k in ("apple", "front") + PARTS}
    try:
        if not now.get("still") and artist.get("photo") and "logo" not in artist["photo"].lower():
            now["still"] = keeper.picture(commons(artist["photo"], 1920), still, kind="photo", by="Wikimedia Commons")
        if now.get("video") and BESIDE.get(now.get("apple")) == "commons" and artist.get("photo"):
            now["photo"] = keeper.picture(commons(artist["photo"], 1440), still, by="Wikimedia Commons")
        if not now.get("logo") and artist.get("mark"):
            mark = keeper.picture(commons(artist["mark"], 1200), logo, by="Wikimedia Commons")
            # A tall one is a sign without the name (Blue Öyster Cult's hook). The page needs the name.
            now["logo"] = mark if mark and mark["w"] > mark["h"] else None
    except Gone as e:
        trouble = trouble or str(e)
    if now.get("still"):            # a wide enough photo fills the page's width; a square one stands at its side
        now["still"]["kind"] = "wide" if now["still"]["w"] >= 1.7 * now["still"]["h"] else "photo"
    return {k: v for k, v in now.items() if v}, trouble


_busy = {"lock": threading.Lock(), "again": False}


def refresh(home, artists, marks=None, log=print, get=fetch, ua=None, pause=0.25, now=time.time):
    """Looks up the artists whose look is missing or old, the ones with the most songs first, and removes files nobody
    has any more. `artists` gives the list when asked: [{"id", "name", "albums", "links", "photo", "item"}], and `marks`
    the Wikimedia logo files of Wikidata items: {item: file}. The list of looks is saved after each artist, so a page
    sees each one as soon as it is there."""
    _busy["again"] = True
    if not _busy["lock"].acquire(blocking=False):
        return
    try:
        while _busy["again"]:
            _busy["again"] = False
            folder, listing = os.path.join(home, "looks"), os.path.join(home, "looks.json")
            os.makedirs(folder, exist_ok=True)
            kept, rows = load(home), artists()
            keeper, apple, done, sad = Keeper(folder, get, log, ua), Apple(get, pause), 0, 0
            due = [row for row in rows if now() >= (kept.get(row["id"]) or {}).get("next", 0) or kept[row["id"]].get("v") != LOOKS_V
                   or ("video" in kept[row["id"]] and kept[row["id"]].get("pv") != PHOTO_V)]
            files = marks([row["item"] for row in due if row.get("item")]) if due and marks else {}
            for row in due:
                look, trouble = look_of(keeper, apple, {**row, "mark": files.get(row.get("item"))}, kept.get(row["id"]) or {})
                done, sad = done + 1, sad + bool(trouble)
                if trouble:
                    log("looks:", row["name"], "-", trouble)
                kept[row["id"]] = {**look, "v": LOOKS_V, "pv": PHOTO_V, "next": int(now() + (SOON if trouble else AGAIN))}
                write(listing, json.dumps({"artists": kept}, ensure_ascii=False).encode())
            ids = {row["id"] for row in rows}
            if rows:
                gone = [k for k in kept if k not in ids]
                for k in gone:
                    del kept[k]
                if gone:
                    write(listing, json.dumps({"artists": kept}, ensure_ascii=False).encode())
                used = {part["f"] for look in kept.values() for part in look.values() if isinstance(part, dict) and part.get("f")}
                for f in os.listdir(folder):
                    name = f[:-5] if f.endswith(".json") else f
                    # A note that nothing could be made of a file stays, or it would be fetched every time.
                    if name not in used and not (f.endswith(".json") and not os.path.exists(os.path.join(folder, name))):
                        os.remove(os.path.join(folder, f))
            if done:
                log("looks: %d artists looked up, %.0f MB fetched, %d to try again tomorrow; now %d videos, %d stills, %d logos, %d photos beside a video" % (
                    done, keeper.bytes / 1e6, sad, *(sum(k in look for look in kept.values()) for k in PARTS)))
    finally:
        _busy["lock"].release()


def load(home):
    try:
        with open(os.path.join(home, "looks.json"), encoding="utf-8") as f:
            got = json.load(f)["artists"]
        return got if isinstance(got, dict) else {}
    except (OSError, ValueError, KeyError, TypeError):
        return {}


def view(home, albums, names):
    """What GET /api/looks answers: each artist's look, with Navidrome's ids of their albums, which is how a player
    knows whose it is. `albums` are lib.json's rows, `names` the artists' by id."""
    mine = {}
    for row in albums:
        if len(row) > 13 and row[13]:
            mine.setdefault(row[3], []).append(row[13])
    out = []
    for aid, look in load(home).items():
        one = {k: {x: look[k][x] for x in ("f", "w", "h", "s", "kind", "by") if x in look[k]} for k in PARTS if look.get(k)}
        if one and mine.get(aid):
            out.append({"id": aid, "name": names.get(aid) or "", "albums": sorted(mine[aid]), **one})
    return {"artists": sorted(out, key=lambda one: one["name"].lower())}

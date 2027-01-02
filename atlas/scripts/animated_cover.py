#!/usr/bin/env python3
"""
animated_cover.py - fetch an album's Apple Music animated cover and save it
as an animated cover.webp in the album folder.

Usage:
  python3 animated_cover.py ALBUM_DIR "Album Artist" "Album Title"
          [--year=1994] [--disambig="blue album"] [--id=APPLE_ALBUM_ID]
          [--sf=us] [--force]

  --year      release year; used to tell same-named albums apart
  --disambig  beets albumdisambig, e.g. "blue album"; also used to tell them apart
  --id        skip searching and use this Apple Music album id (from the
              music.apple.com URL), for when the match is still wrong
  --sf        storefront for --id (default: first in AM_STOREFRONTS)
  --force     replace an existing cover.webp

Called automatically by the beets `hook` plugin after each album import.
Always exits 0 so it can never break an import.

Changes from the first version:
  * Same-named albums (Weezer's Blue/Green/Red...) no longer match whichever
    comes first: the text in brackets, the year and the disambig all count,
    and if it still can't tell the albums apart it skips instead of guessing.
  * File size is capped (AM_MAX_MB, default 25). It starts at 1080 px, 24 fps,
    quality 82 and steps down until the file fits. A 4-second test encode rules
    out settings that would clearly be too big.
"""
import base64
import json
import os
import re
import shutil
import subprocess
import sys
import time
import unicodedata
from difflib import SequenceMatcher
from urllib.parse import urljoin

import requests
import am_hls_fix

STOREFRONTS = os.environ.get("AM_STOREFRONTS", "us,tw,jp,kr").split(",")
OUT_NAME = "cover.webp"
MAX_SECONDS = int(os.environ.get("AM_MAX_SECONDS", "30"))
MAX_MB = float(os.environ.get("AM_MAX_MB", "25"))
# encode ladder: (width px, fps, quality). Tried in order until under MAX_MB.
LADDER = [(1080, 24, 82), (960, 24, 80), (864, 24, 78), (768, 24, 76), (720, 24, 72),
          (640, 20, 70), (576, 20, 66), (512, 15, 60), (448, 12, 50), (384, 12, 45)]
TOKEN_CACHE = os.path.join(os.path.dirname(os.path.abspath(__file__)), ".am_token.json")
UA = ("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 "
      "(KHTML, like Gecko) Version/17.0 Safari/605.1.15")

session = requests.Session()
session.headers["User-Agent"] = UA


def log(msg):
    print(f"[animated-cover] {msg}", flush=True)


# ---------- matching ----------
def norm(s):
    """Loose form: drops (Deluxe) [Remaster] etc. Used as the minimum bar."""
    s = unicodedata.normalize("NFKC", s or "").lower()
    s = re.sub(r"\s*[\(\[].*?[\)\]]", "", s)
    s = re.sub(r"\s+-\s+(single|ep)$", "", s)
    s = re.sub(r"[^\w]+", " ", s)
    return s.strip()


def norm_full(s):
    """Strict form: keeps the text in brackets, so 'Weezer (Blue Album)' and
    'Weezer (Green Album)' stay different."""
    s = unicodedata.normalize("NFKC", s or "").lower()
    s = re.sub(r"\s+-\s+(single|ep)$", "", s)
    s = re.sub(r"[^\w]+", " ", s)
    return s.strip()


def sim(a, b):
    return SequenceMatcher(None, norm(a), norm(b)).ratio()


def sim_full(a, b):
    return SequenceMatcher(None, norm_full(a), norm_full(b)).ratio()


DASHES = re.compile("[‐-―−]")


def clean_term(s):
    s = DASHES.sub("-", unicodedata.normalize("NFKC", s or ""))
    s = re.sub(r"[<>|:\"]", " ", s)
    return re.sub(r"\s+", " ", s).strip()


def amp_get(path, params=None):
    """GET from Apple Music's catalog API, refreshing the web token once if needed."""
    url = "https://amp-api.music.apple.com" + path
    for attempt in range(4):
        tok = get_token(refresh=(attempt == 1))
        r = session.get(url, params=params, timeout=20,
                        headers={"Authorization": f"Bearer {tok}",
                                 "Origin": "https://music.apple.com",
                                 "Referer": "https://music.apple.com/"})
        if r.status_code in (401, 403) and attempt == 0:
            continue
        if r.status_code == 429:
            time.sleep(10 * (attempt + 1))
            continue
        r.raise_for_status()
        return r.json()
    r.raise_for_status()


def search_albums(sf, term):
    data = amp_get(f"/v1/catalog/{sf}/search",
                   {"term": term, "types": "albums", "limit": 25})
    return data.get("results", {}).get("albums", {}).get("data", [])


def album_matches(artist, album, year=None, disambig=None, wide=False, names_only=False):
    """Apple Music's albums that could be this one, from the first storefront that has any, best first:
    (storefront, [(id, (score, exact, year_ok, name, artist, year, songs))]). `wide` also searches without the
    text in brackets, so an album's other editions show up (fixcover.py lets a person choose between them). `names_only`
    sends Apple the two names and not the disambiguation, which can be somebody's own words; it still helps with the order.
    The import hook takes the first when sure() says so, and fixcover.py lists them in this order."""
    full = album
    if disambig and norm_full(disambig) not in norm_full(album):
        full = f"{album} ({disambig})"
    sent = album if names_only else full
    queries = [clean_term(f"{artist} {sent}"), clean_term(f"{artist} {album}"),
               clean_term(sent)]
    if wide:
        queries.append(clean_term(artist + " " + re.sub(r"\s*[\(\[].*?[\)\]]", "", album)))

    for sf in STOREFRONTS:
        sf = sf.strip()
        cands = {}
        for q in dict.fromkeys(queries):
            try:
                results = search_albums(sf, q)
            except Exception as e:
                log(f"search failed ({sf}): {e}")
                continue
            for res in results:
                at = res.get("attributes", {})
                name = at.get("name", "")
                a = sim(album, name)
                b = sim(artist, at.get("artistName", ""))
                if a < 0.85 or b < 0.6:
                    continue
                exact = sim_full(full, name)
                ryear = (at.get("releaseDate") or "")[:4]
                year_ok = bool(year and ryear == str(year))
                score = a * 0.3 + b * 0.2 + exact * 0.5
                if year:
                    score += 0.3 if year_ok else -0.3
                cands[res["id"]] = (score, exact, year_ok, name, at.get("artistName", ""), ryear, at.get("trackCount"))
            time.sleep(0.5)

        if cands:
            # An edition named in full like the album goes first, whatever its year: beets gives a deluxe edition
            # the year of the original, which on Apple Music is the year of the plain album, and the year used to
            # outweigh the name ("Portal (The Otherside)" got "Portal"). Only when the name says which edition it
            # is (text in brackets, or a disambiguation): a bare "Weezer" says nothing, and there the year decides.
            says = norm_full(full) != norm(album)
            return sf, sorted(cands.items(), key=lambda kv: (says and kv[1][1] >= 0.95, kv[1][0]), reverse=True)
    return None, []


def sure(ranked):
    """Whether the best match can be taken without asking. Several albums can share the loose name (self-titled
    records, reissues, deluxe editions): only accept one if something actually distinguishes it."""
    exact, year_ok = ranked[0][1][1], ranked[0][1][2]
    return len({norm_full(c[3]) for _, c in ranked}) == 1 or exact >= 0.95 or year_ok


def find_album_id(artist, album, year=None, disambig=None):
    """Search Apple Music (several storefronts) for the best album match.
    Returns (None, None) rather than guess between same-named albums."""
    sf, ranked = album_matches(artist, album, year, disambig)
    if not ranked:
        return None, None
    best_id, (score, exact, year_ok, name, aname, ryear, _) = ranked[0]
    if not sure(ranked):
        others = ", ".join(f"'{c[3]}' ({c[5]})" for _, c in ranked[:4])
        log(f"ambiguous, skipping ({sf}): {others}. "
            f"Pass --year/--disambig or --id to pick one.")
        return None, None

    log(f"matched '{name}' by {aname} {ryear} ({sf}, id {best_id}, score {score:.2f})")
    return sf, best_id


# ---------- Apple Music web token ----------
# Any JSON Web Token. Apple's used to start {"alg": ...} ("eyJh"); since late Nov 2026 it starts {"typ": ...} ("eyJ0"),
# which the old pattern missed, so no album got an animated cover once the cached token ran out.
TOKEN_RE = re.compile(r'eyJ[\w-]{10,}\.[\w-]{10,}\.[\w-]{10,}')


def jwt_part(seg):
    try:
        return json.loads(base64.urlsafe_b64decode(seg + "=" * (-len(seg) % 4)))
    except Exception:
        return None


def pick_token(text):
    """The first Apple Music web token in a page or script: a JWT signed ES256 that's good for another hour."""
    for m in TOKEN_RE.finditer(text):
        head, body, _ = m.group(0).split(".", 2)
        h, b = jwt_part(head), jwt_part(body)
        if not isinstance(h, dict) or h.get("alg") != "ES256" or not isinstance(b, dict):
            continue
        if isinstance(b.get("exp"), (int, float)) and b["exp"] < time.time() + 3600:
            continue
        return m.group(0)
    return None


def scrape_token():
    if os.environ.get("AM_TOKEN"):
        return os.environ["AM_TOKEN"]
    pages = ["https://music.apple.com/us/browse", "https://music.apple.com/us/new",
             "https://music.apple.com/"]
    seen, debug = set(), []
    for page in pages:
        try:
            r = session.get(page, timeout=20)
        except Exception as e:
            debug.append(f"{page}: {e}")
            continue
        html = r.text
        debug.append(f"{page}: HTTP {r.status_code}, {len(html)} bytes")
        tok = pick_token(html)
        if tok:
            return tok
        js = re.findall(r'(?:src|href)=["\']([^"\']+\.js)["\']', html)
        queue = [urljoin("https://music.apple.com/", p) for p in js]
        queue.sort(key=lambda u: (0 if "index" in u else 1))
        while queue and len(seen) < 120:
            url = queue.pop(0)
            if url in seen:
                continue
            seen.add(url)
            try:
                body = session.get(url, timeout=30).text
            except Exception:
                continue
            tok = pick_token(body)
            if tok:
                return tok
            refs = re.findall(r'["\'`]((?:\.{1,2}/|/)?(?:assets/)?[\w~.\-/]+\.js)["\'`]', body)
            for ref in refs:
                nxt = urljoin(url, ref)
                if "music.apple.com" in nxt and nxt not in seen:
                    queue.append(nxt)
        names = ", ".join(u.rsplit("/", 1)[-1] for u in list(seen)[:5])
        debug.append(f"checked {len(seen)} scripts e.g. {names}")
        break
    raise RuntimeError("could not find Apple Music web token | " + " ; ".join(debug))


def get_token(refresh=False):
    if os.environ.get("AM_TOKEN"):
        return os.environ["AM_TOKEN"]
    if not refresh and os.path.exists(TOKEN_CACHE):
        try:
            data = json.load(open(TOKEN_CACHE))
            if time.time() - data["t"] < 7 * 86400:
                return data["token"]
        except Exception:
            pass
    tok = scrape_token()
    try:
        json.dump({"token": tok, "t": time.time()}, open(TOKEN_CACHE, "w"))
    except Exception:
        pass
    return tok


def get_motion_url(sf, album_id):
    data = amp_get(f"/v1/catalog/{sf}/albums/{album_id}", {"extend": "editorialVideo"})
    attrs = data["data"][0].get("attributes", {})
    ev = attrs.get("editorialVideo") or {}
    for key in ("motionDetailSquare", "motionSquareVideo1x1"):
        if ev.get(key, {}).get("video"):
            return ev[key]["video"]
    return None


# ---------- HLS -> animated webp ----------
def pick_variant(master_url, size):
    """Choose an H.264 variant close to the output size from the HLS master playlist."""
    try:
        text = session.get(master_url, timeout=20).text
    except Exception:
        return master_url
    lines = text.splitlines()
    variants = []
    for i, line in enumerate(lines):
        if line.startswith("#EXT-X-STREAM-INF:") and i + 1 < len(lines):
            attrs = line.split(":", 1)[1]
            bw = int(re.search(r"BANDWIDTH=(\d+)", attrs).group(1)) if "BANDWIDTH=" in attrs else 0
            res = re.search(r"RESOLUTION=(\d+)x(\d+)", attrs)
            w = int(res.group(1)) if res else 0
            avc = "avc1" in attrs
            uri = lines[i + 1].strip()
            if uri and not uri.startswith("#"):
                variants.append((avc, w, bw, urljoin(master_url, uri)))
    if not variants:
        return master_url
    big_enough = [v for v in variants if v[1] >= size]
    pool = big_enough or variants
    pool.sort(key=lambda v: (not v[0], v[1] if big_enough else -v[1], -v[2]))
    return pool[0][3]


def encode(src, out_path, size, fps, quality, seconds=None):
    cmd = ["ffmpeg", "-nostdin", "-y", "-loglevel", "error", "-i", src,
           "-t", str(seconds or MAX_SECONDS), "-an",
           "-vf", f"fps={fps},scale=min({size}\\,iw):-2:flags=lanczos",
           "-c:v", "libwebp_anim", "-lossless", "0", "-loop", "0",
           "-quality", str(quality), "-compression_level", "4",
           "-f", "webp", out_path]
    subprocess.run(cmd, check=True, timeout=900, stdin=subprocess.DEVNULL)


def clip_seconds(src):
    """Length of the downloaded clip (capped at MAX_SECONDS), or 0 if ffprobe can't tell."""
    try:
        out = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration",
                              "-of", "csv=p=0", src], capture_output=True, text=True,
                             timeout=60, stdin=subprocess.DEVNULL).stdout.strip()
        return min(float(out), MAX_SECONDS)
    except Exception:
        return 0


def probe_mb(src, seconds, sample=3):
    """Encode the first few seconds at the top setting and scale up to the whole clip."""
    if seconds <= sample * 1.5:
        return 0
    probe = src + ".probe.webp"
    size, fps, quality = LADDER[0]
    try:
        encode(src, probe, size, fps, quality, sample)
        return os.path.getsize(probe) / 1048576 * seconds / sample
    except Exception:
        return 0
    finally:
        if os.path.exists(probe):
            os.remove(probe)


def guess_mb(top_mb, size, fps, quality):
    """Rough size at another setting: pixels x frame rate x quality, relative to the top one."""
    s0, f0, q0 = LADDER[0]
    return top_mb * (size / s0) ** 1.5 * (fps / f0) * 2 ** ((quality - q0) / 40)


def convert(master_url, out_path):
    """Download the clip once, then encode down the ladder until it fits MAX_MB."""
    work = "/tmp/amc-%d" % os.getpid()
    src = work + ".src.mp4"
    tmp = work + ".webp"
    try:
        variant = pick_variant(master_url, LADDER[0][0])
        subprocess.run(["ffmpeg", "-nostdin", "-y", "-loglevel", "error", "-i", variant,
                        "-t", str(MAX_SECONDS), "-an", "-c", "copy", src],
                       check=True, timeout=600, stdin=subprocess.DEVNULL)
        seconds = clip_seconds(src)
        top = probe_mb(src, seconds) if seconds else 0
        for size, fps, quality in LADDER:
            guess = guess_mb(top, size, fps, quality) if top else 0
            if guess * 1.08 > MAX_MB and (size, fps, quality) != LADDER[-1]:
                log(f"{size}px {fps}fps q{quality}: about {guess:.0f} MB, trying smaller")
                continue
            encode(src, tmp, size, fps, quality)
            mb = os.path.getsize(tmp) / 1048576
            log(f"{size}px {fps}fps q{quality}: {mb:.1f} MB")
            if mb <= MAX_MB:
                part = os.path.join(os.path.dirname(out_path), ".cover.part")
                shutil.copyfile(tmp, part)
                os.replace(part, out_path)
                return
        log(f"still over {MAX_MB} MB at the smallest setting; not saving")
    finally:
        for p in (src, tmp):
            if os.path.exists(p):
                os.remove(p)


def parse_args(argv):
    pos, opts = [], {}
    for a in argv:
        if a.startswith("--"):
            k, _, v = a[2:].partition("=")
            opts[k] = v if v else True
        else:
            pos.append(a)
    return pos, opts


def main():
    pos, opts = parse_args(sys.argv[1:])
    if len(pos) < 3:
        log("usage: animated_cover.py ALBUM_DIR ARTIST ALBUM "
            "[--year=Y] [--disambig=D] [--id=ID] [--sf=us] [--force]")
        return
    album_dir, artist, album = pos[:3]
    year = opts.get("year") if isinstance(opts.get("year"), str) else None
    year = year if year and year.isdigit() and year != "0" else None
    disambig = opts.get("disambig") if isinstance(opts.get("disambig"), str) else None
    out = os.path.join(album_dir, OUT_NAME)

    if os.path.exists(out) and not opts.get("force"):
        log(f"already has {OUT_NAME}: {album}")
        return

    if isinstance(opts.get("id"), str):
        sf = opts["sf"] if isinstance(opts.get("sf"), str) else STOREFRONTS[0].strip()
        album_id = opts["id"]
    else:
        sf, album_id = find_album_id(artist, album, year, disambig)
    if not album_id:
        log(f"no confident Apple Music match: {artist} - {album}")
        return

    motion = get_motion_url(sf, album_id)
    if not motion:
        log(f"no animated cover on Apple Music: {artist} - {album}")
        return
    convert(motion, out)
    if os.path.exists(out):
        log(f"saved {out} ({os.path.getsize(out) // 1024} KB)")


if __name__ == "__main__":
    try:
        main()
    except Exception as e:
        log(f"error: {e}")
    sys.exit(0)

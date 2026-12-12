#!/usr/bin/env python3
"""
cover_upgrade.py - scan EVERY album in the beets library, audit its covers, and
upgrade animated covers to the highest resolution Apple Music offers without
ever leaving an album without art.

How it avoids bottlenecks:
  * The static cover.jpg is never touched by the animated step, so every album
    always has a fast static cover to fall back on.
  * The animated cover is downloaded/encoded to a hidden temp file. Only when it
    is finished (and bigger than what's there) is it swapped in as cover.webp
    in one atomic rename - Navidrome never sees a half-written file.
  * After swapping, the script triggers a Navidrome scan and requests each
    changed cover once at common sizes, so Navidrome builds its resized cache
    in the background instead of when you open the album.
  * Set Navidrome's ND_COVERARTPRIORITY to
        cover.webp, cover.jpg, cover.*, folder.*, front.*, embedded, external
    so animated wins when it exists and static is used until then.

Usage (inside the beets container):
  python3 cover_upgrade.py                    # audit only; writes report, changes nothing
  python3 cover_upgrade.py --animated         # fetch/upgrade animated covers for all albums
  python3 cover_upgrade.py --static           # refetch bad static covers (missing/small/non-square)
  python3 cover_upgrade.py --animated --limit 10   # try 10 albums first
  python3 cover_upgrade.py --animated --path DIR --apple-id ID --force   # one album, from the Apple Music album
                                              # with that id (what fixcover.py runs once an edition is chosen)

Env vars:
  AM_TOKEN     Apple Music developer token (already set for animated_cover.py)
  ND_URL       Navidrome URL from inside the container (default http://localhost:4533,
               right when both containers share the ts network via network_mode)
  ND_USER      Navidrome username  } optional - only for scan + cache warm-up.
  ND_PASS      Navidrome password  } Set them in the app's env, never in chat.
"""
import argparse, csv, difflib, hashlib, json, os, re, secrets, shutil, subprocess
import sys, threading, time, unicodedata, urllib.parse, urllib.request
from concurrent.futures import ThreadPoolExecutor

API = "https://amp-api.music.apple.com/v1/catalog/{sf}"
SEP = "\x1f"
STATIC_NAMES = ("cover.jpg", "cover.jpeg", "cover.png")
IMG_EXT = (".jpg", ".jpeg", ".png", ".webp", ".gif", ".bmp")
MIN_STATIC = 1000
SQUARE_TOL = 0.02
WARM_SIZES = (300, 600)


# ---------- image size from headers (no Pillow needed, works on animated WebP) ----------
def image_info(path):
    """Return (width, height, animated) or None if unreadable."""
    try:
        with open(path, "rb") as f:
            head = f.read(64)
            if head[:8] == b"\x89PNG\r\n\x1a\n":
                return (int.from_bytes(head[16:20], "big"), int.from_bytes(head[20:24], "big"), False)
            if head[:4] == b"RIFF" and head[8:12] == b"WEBP":
                chunk = head[12:16]
                if chunk == b"VP8X":
                    w = 1 + int.from_bytes(head[24:27], "little")
                    h = 1 + int.from_bytes(head[27:30], "little")
                    return (w, h, bool(head[20] & 0x02))
                if chunk == b"VP8 ":
                    return (int.from_bytes(head[26:28], "little") & 0x3FFF,
                            int.from_bytes(head[28:30], "little") & 0x3FFF, False)
                if chunk == b"VP8L":
                    b = int.from_bytes(head[21:25], "little")
                    return ((b & 0x3FFF) + 1, ((b >> 14) & 0x3FFF) + 1, False)
                return None
            if head[:2] == b"\xff\xd8":
                f.seek(2)
                while True:
                    byte = f.read(1)
                    while byte and byte != b"\xff":
                        byte = f.read(1)
                    while byte == b"\xff":
                        byte = f.read(1)
                    if not byte:
                        return None
                    m = byte[0]
                    if m == 0x01 or 0xD0 <= m <= 0xD8:
                        continue
                    seglen = int.from_bytes(f.read(2), "big")
                    if m in (0xC0, 0xC1, 0xC2, 0xC3, 0xC5, 0xC6, 0xC7, 0xC9, 0xCA, 0xCB, 0xCD, 0xCE, 0xCF):
                        d = f.read(5)
                        return (int.from_bytes(d[3:5], "big"), int.from_bytes(d[1:3], "big"), False)
                    if seglen < 2:
                        return None
                    f.seek(seglen - 2, 1)
    except OSError:
        return None
    return None


# ---------- beets ----------
def find_beet():
    """beets-flask often doesn't put `beet` on the PATH that docker exec gets."""
    if os.environ.get("BEET_CMD"):
        return os.environ["BEET_CMD"].split()
    found = shutil.which("beet")
    if found:
        return [found]
    import glob, importlib.util
    cands = ["/usr/local/bin/beet", "/usr/bin/beet", "/opt/venv/bin/beet", "/venv/bin/beet",
             "/repo/.venv/bin/beet", "/app/.venv/bin/beet", "/root/.local/bin/beet"]
    cands += glob.glob("/home/*/.local/bin/beet") + glob.glob("/*/.venv/bin/beet") + glob.glob("/opt/*/bin/beet")
    for c in cands:
        if os.path.isfile(c) and os.access(c, os.X_OK):
            return [c]
    if importlib.util.find_spec("beets"):
        return [sys.executable, "-m", "beets"]
    sys.exit("Couldn't find beets in this container. Find it with:\n"
             "  sudo docker exec ix-navidrome-beets-1 sh -c 'find / -name beet -type f 2>/dev/null'\n"
             "then rerun with:  -e BEET_CMD=/that/path  after 'docker exec'.")


BEET = None


def match_owner(path, ref_dir):
    """docker exec runs as root; give new files the album folder's owner."""
    try:
        st = os.stat(ref_dir)
        os.chown(path, st.st_uid, st.st_gid)
    except OSError:
        pass


def library_albums():
    fmt = SEP.join(["$path", "$albumartist", "$album"])
    out = subprocess.run([*BEET, "ls", "-a", "-f", fmt], capture_output=True, text=True)
    if out.returncode != 0:
        sys.exit(f"beet ls failed: {out.stderr.strip()}")
    for line in out.stdout.splitlines():
        parts = line.split(SEP)
        if len(parts) == 3 and os.path.isdir(parts[0]):
            yield parts


def audit(path):
    files = os.listdir(path)
    static = next((os.path.join(path, n) for n in STATIC_NAMES if n in files), None)
    anim = os.path.join(path, "cover.webp") if "cover.webp" in files else None
    strays = [n for n in files if n.lower().endswith(IMG_EXT)
              and n not in STATIC_NAMES and n != "cover.webp" and not n.startswith(".")]
    r = {"static_res": "", "static_issue": "", "animated_res": "", "animated_issue": "",
         "stray_images": ";".join(strays)}
    if not static:
        r["static_issue"] = "missing"
    else:
        info = image_info(static)
        if not info:
            r["static_issue"] = "unreadable"
        else:
            w, h, _ = info
            r["static_res"] = f"{w}x{h}"
            if abs(w - h) / max(w, h) > SQUARE_TOL:
                r["static_issue"] = "not square (vinyl photo/scan?)"
            elif max(w, h) < MIN_STATIC:
                r["static_issue"] = "low res"
    if not anim:
        r["animated_issue"] = "none"
    else:
        info = image_info(anim)
        if not info:
            r["animated_issue"] = "unreadable"
        else:
            r["animated_res"] = f"{info[0]}x{info[1]}"
            if not info[2]:
                r["animated_issue"] = "not animated"
            elif os.path.getsize(anim) > 20_000_000:
                r["animated_issue"] = "over Navidrome 20 MB cap (shows placeholder)"
    return r, anim


# ---------- Apple Music ----------
def norm(s):
    s = unicodedata.normalize("NFKD", s).lower()
    s = re.sub(r"[\(\[].*?[\)\]]", "", s)
    s = re.sub(r"\b(deluxe|remaster(ed)?|expanded|edition|version)\b", "", s)
    return re.sub(r"[^\w]+", " ", s).strip()


def am_get(url, token):
    req = urllib.request.Request(url, headers={
        "Authorization": f"Bearer {token}", "Origin": "https://music.apple.com",
        "User-Agent": "Mozilla/5.0"})
    with urllib.request.urlopen(req, timeout=20) as r:
        return r.read().decode()


def find_album(artist, album, token, sf):
    q = urllib.parse.urlencode({"term": f"{artist} {norm(album)}", "types": "albums", "limit": 15})
    data = json.loads(am_get(f"{API.format(sf=sf)}/search?{q}", token))
    best, best_score = None, 0.0
    for a in data.get("results", {}).get("albums", {}).get("data", []):
        at = a.get("attributes", {})
        ar = difflib.SequenceMatcher(None, norm(artist), norm(at.get("artistName", ""))).ratio()
        al = difflib.SequenceMatcher(None, norm(album), norm(at.get("name", ""))).ratio()
        # "Portal" and "Portal (The Otherside)" tie on the loose name, and the first one Apple lists used to win for
        # both. The name as written breaks the tie; it weighs too little to matter between names that differ more.
        same = difflib.SequenceMatcher(None, album.lower(), at.get("name", "").lower()).ratio() / 1000
        if ar >= 0.75 and al >= 0.8 and ar + al + same > best_score:
            best, best_score = a["id"], ar + al + same
    return best


def variants(master_url, token):
    """All video variants in an HLS master playlist -> [(url, w, h, codecs)], best first."""
    text = am_get(master_url, token)
    lines, out = text.splitlines(), []
    for i, line in enumerate(lines):
        if line.startswith("#EXT-X-STREAM-INF") and i + 1 < len(lines):
            m = re.search(r"RESOLUTION=(\d+)x(\d+)", line)
            bw = re.search(r"BANDWIDTH=(\d+)", line)
            cd = re.search(r'CODECS="([^"]+)"', line)
            if not m:
                continue
            w, h = int(m.group(1)), int(m.group(2))
            out.append(((w * h, int(bw.group(1)) if bw else 0),
                        urllib.parse.urljoin(master_url, lines[i + 1].strip()), w, h,
                        cd.group(1) if cd else "?"))
    out.sort(key=lambda v: v[0], reverse=True)
    return [v[1:] for v in out]


def motion_sources(album_id, token, sf):
    """Every animated variant Apple has for the album, highest resolution first."""
    data = json.loads(am_get(f"{API.format(sf=sf)}/albums/{album_id}?extend=editorialVideo", token))
    ev = data["data"][0].get("attributes", {}).get("editorialVideo", {})
    cands, seen = [], set()
    for key in ("motionSquareVideo1x1", "motionDetailSquare"):
        url = (ev.get(key) or {}).get("video")
        if url:
            for v in variants(url, token):
                if v[0] not in seen:
                    seen.add(v[0])
                    cands.append(v)
    cands.sort(key=lambda v: v[1] * v[2], reverse=True)
    return cands


FFMPEG_DIR = "/config/beets/bin"
FFMPEG_URL = "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linux64-gpl.tar.xz"


def ffmpeg_bin():
    """Prefer a standalone ffmpeg in /config/beets/bin (the image's build segfaults on Apple's 4K HEVC)."""
    if os.environ.get("FFMPEG"):
        return os.environ["FFMPEG"]
    local = os.path.join(FFMPEG_DIR, "ffmpeg")
    return local if os.access(local, os.X_OK) else "ffmpeg"


def get_ffmpeg():
    import tarfile, tempfile
    os.makedirs(FFMPEG_DIR, exist_ok=True)
    print(f"Downloading standalone ffmpeg (~160 MB) to {FFMPEG_DIR} ...")
    with tempfile.NamedTemporaryFile(suffix=".tar.xz", dir=FFMPEG_DIR, delete=False) as tmp:
        with urllib.request.urlopen(FFMPEG_URL, timeout=60) as r:
            shutil.copyfileobj(r, tmp)
        tmp_path = tmp.name
    with tarfile.open(tmp_path, "r:xz") as tf:
        member = next(m for m in tf.getmembers() if m.name.endswith("/bin/ffmpeg"))
        member.name = "ffmpeg"
        tf.extract(member, FFMPEG_DIR)
    os.remove(tmp_path)
    path = os.path.join(FFMPEG_DIR, "ffmpeg")
    os.chmod(path, 0o755)
    match_owner(path, FFMPEG_DIR)
    print(subprocess.run([path, "-version"], capture_output=True, text=True).stdout.splitlines()[0])


def pick_attempts(srcs, max_size=0):
    """Variants to try, in order. With a size cap, start from the smallest version that
    still meets the cap (preferring H.264, which decodes far faster than 4K HEVC)."""
    attempts = []
    def add(v):
        if v and v not in attempts:
            attempts.append(v)
    if max_size:
        good = [v for v in srcs if v[1] >= max_size]
        if good:
            m = min(v[1] for v in good)
            same = sorted((v for v in good if v[1] == m), key=lambda v: 0 if v[3].startswith("avc1") else 1)
            for v in same[:2]:
                add(v)
    add(srcs[0] if not attempts else None)
    add(next((v for v in srcs if v[3].startswith("avc1")), None))
    if len(attempts) < 3:
        add(next((v for v in srcs if v not in attempts), None))
    return attempts[:3]


def encode_webp(src_url, out_path, max_size, quality, debug=False, fps=0):
    vf = ["scale='min(iw,{0})':-2:flags=lanczos".format(max_size)] if max_size else []
    if fps:
        vf.append(f"fps={fps}")
    vf.append("format=yuv420p")  # HDR/10-bit sources -> 8-bit, which libwebp needs
    cmd = [ffmpeg_bin(), "-y", "-loglevel", "warning" if debug else "error",
           "-i", src_url, "-map", "0:v:0", "-an", "-vf", ",".join(vf),
           "-c:v", "libwebp", "-lossless", "0", "-q:v", str(quality),
           "-compression_level", "4", "-loop", "0", "-f", "webp", out_path]
    return subprocess.run(cmd, capture_output=True, text=True)


def encode_fit(url, w, tmp, args):
    """Encode, then if the file is over the cap, shrink using the first result to
    predict the right settings: resolution first (down to 600), then frame rate
    (down to 12), then quality. Returns (ffmpeg result, size_fail)."""
    cap = args.max_mb * 1048576
    size = min(w, args.max_size) if args.max_size else w
    fps = args.fps or 0
    q = args.quality
    for _ in range(5):
        res = encode_webp(url, tmp, size if size < w else 0, q, args.debug, fps)
        if res.returncode != 0 or not os.path.exists(tmp):
            return res, False
        got = os.path.getsize(tmp)
        if args.debug:
            print(f"  encoded {size}px {fps or 'src'}fps q{q}: {got / 1048576:.1f} MB")
        if got <= cap:
            return res, False
        os.remove(tmp)
        r = cap * 0.85 / got                      # how much smaller it needs to be
        # levers in order: size to 900, fps to 15, size to 600, fps to 12, then quality
        for lever, floor in (("size", 900), ("fps", 15), ("size", 600), ("fps", 12)):
            if r >= 1:
                break
            if lever == "size" and size > floor:
                new = max(floor, int(size * r ** 0.5) // 2 * 2)
                r /= (new / size) ** 2
                size = new
            elif lever == "fps" and (fps or 30) > floor:
                cur = fps or 30
                new = max(floor, int(cur * r))
                r /= new / cur
                fps = new
        if r < 1:
            q = max(50, q - 15)
    return res, True


# ---------- Navidrome scan + cache warm-up ----------
class Navidrome:
    def __init__(self):
        self.url = os.environ.get("ND_URL", "http://localhost:4533").rstrip("/")
        self.user, self.pw = os.environ.get("ND_USER"), os.environ.get("ND_PASS")

    @property
    def enabled(self):
        return bool(self.user and self.pw)

    def call(self, ep, raw=False, **params):
        salt = secrets.token_hex(6)
        params.update(u=self.user, s=salt, t=hashlib.md5((self.pw + salt).encode()).hexdigest(),
                      v="1.16.1", c="cover_upgrade", f="json")
        with urllib.request.urlopen(f"{self.url}/rest/{ep}?{urllib.parse.urlencode(params)}", timeout=120) as r:
            body = r.read()
        return body if raw else json.loads(body)["subsonic-response"]

    def scan_and_warm(self, changed):
        print("\nNavidrome: scanning so it picks up the new covers...")
        self.call("startScan")
        time.sleep(3)
        while self.call("getScanStatus").get("scanStatus", {}).get("scanning"):
            time.sleep(5)
        print("Navidrome: warming cover cache...")
        for artist, album in changed:
            res = self.call("search3", query=norm(album) or album, albumCount=20, artistCount=0, songCount=0)
            for a in res.get("searchResult3", {}).get("album", []):
                if norm(a.get("name", "")) == norm(album) and norm(a.get("artist", "")) == norm(artist):
                    for size in WARM_SIZES:
                        try:
                            self.call("getCoverArt", raw=True, id=a.get("coverArt", a["id"]), size=size)
                        except Exception as e:
                            print(f"  warm failed {artist} - {album} @{size}: {e}")
                    break


# ---------- main ----------
def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--animated", action="store_true", help="fetch/upgrade animated covers")
    ap.add_argument("--static", action="store_true", help="refetch bad static covers via beets fetchart")
    ap.add_argument("--limit", type=int, default=0, help="only process the first N albums")
    ap.add_argument("--max-size", type=int, default=0, help="cap animated size, e.g. 1440 (0 = full res)")
    ap.add_argument("--quality", type=int, default=85)
    ap.add_argument("--fps", type=int, default=0, help="cap frame rate, e.g. 24 (0 = keep Apple's)")
    ap.add_argument("--max-mb", type=float, default=18, help="keep files under this (Navidrome's cap is ~19 MB)")
    ap.add_argument("--force", action="store_true", help="replace existing animated covers even if not bigger")
    ap.add_argument("--jobs", type=int, default=3, help="albums to encode at once")
    ap.add_argument("--storefront", default="us")
    ap.add_argument("--report", default="/config/beets/cover_report.csv")
    ap.add_argument("--only", default="", help="only albums whose name contains this text")
    ap.add_argument("--path", default="", help="only the album in this folder")
    ap.add_argument("--apple-id", default="", help="take the animated cover from this Apple Music album, no search")
    ap.add_argument("--debug", action="store_true", help="show Apple variants and ffmpeg output")
    ap.add_argument("--get-ffmpeg", action="store_true", help="download a standalone ffmpeg for 4K HEVC")
    args = ap.parse_args()
    sys.stdout.reconfigure(line_buffering=True)  # log updates live

    if args.get_ffmpeg:
        get_ffmpeg()
        return

    token = os.environ.get("AM_TOKEN")
    if args.animated and not token:
        sys.exit("AM_TOKEN is not set in this container.")
    if args.animated and not shutil.which(ffmpeg_bin()):
        sys.exit("ffmpeg not found in this container.")
    if args.animated:
        print(f"using ffmpeg: {ffmpeg_bin()}")

    global BEET
    BEET = find_beet()
    nd = Navidrome()
    albums = list(library_albums())
    if args.only:
        albums = [a for a in albums if args.only.lower() in a[2].lower()]
    if args.path:
        albums = [a for a in albums if a[0].rstrip("/") == args.path.rstrip("/")]
    if args.apple_id and len(albums) > 1:
        sys.exit("--apple-id is one Apple Music album, so it needs --path to name the one album it goes on.")
    if args.limit:
        albums = albums[:args.limit]
    print(f"{len(albums)} albums")

    rows, changed, static_fix = [], [], []
    lock = threading.Lock()

    def process(i, path, artist, album):
        r, anim = audit(path)
        r.update(path=path, artist=artist, album=album, action="")
        tag = f"[{i}/{len(albums)}] {artist} - {album}"

        if args.animated:
            try:
                aid = args.apple_id or find_album(artist, album, token, args.storefront)
                srcs = motion_sources(aid, token, args.storefront) if aid else []
                if args.debug:
                    print(f"  apple id: {aid}")
                    for u, w, h, c in srcs:
                        print(f"  variant {w}x{h} {c}  {u[:90]}")
                if not aid:
                    r["action"] = "no Apple match"
                elif not srcs:
                    r["action"] = "no animated cover on Apple"
                else:
                    cur = image_info(anim) if anim else None
                    top = srcs[0][1]
                    target = min(top, args.max_size) if args.max_size else top
                    too_big = bool(anim) and os.path.getsize(anim) > args.max_mb * 1048576
                    if too_big:
                        cur = None  # oversized file doesn't count; always replace it
                    if not args.force and cur and cur[2] and cur[0] >= target:
                        r["action"] = f"already best ({cur[0]}x{cur[1]})"
                    else:
                        tmp = os.path.join(path, ".cover.webp.part")
                        fails = []
                        for url, w, h, codecs in pick_attempts(srcs, args.max_size):  # best first, H.264 fallback
                            res, size_fail = encode_fit(url, w, tmp, args)
                            info = image_info(tmp) if res.returncode == 0 and os.path.exists(tmp) else None
                            if args.debug:
                                print(f"  try {w}x{h} {codecs}: rc={res.returncode} out={info}")
                                if res.stderr.strip():
                                    print("  ffmpeg: " + res.stderr.strip()[-600:].replace("\n", "\n          "))
                            if info and info[2] and (args.force or not cur or not cur[2] or info[0] > cur[0]):
                                break
                            why = "too long to fit under the size cap" if size_fail else \
                                  "ffmpeg crashed" if res.returncode < 0 else \
                                  (res.stderr.strip().splitlines() or [""])[-1][:80] if res.returncode else \
                                  ("unreadable output" if not info else "single frame" if not info[2] else "not bigger")
                            fails.append(f"{w}x{h} {codecs.split(',')[0]}: {why}")
                            info = None
                            if size_fail or why == "not bigger":
                                break  # other versions are the same video; retrying won't help
                        if info:
                            match_owner(tmp, path)
                            os.replace(tmp, os.path.join(path, "cover.webp"))  # atomic swap
                            r["action"] = f"animated -> {info[0]}x{info[1]}"
                            r["animated_res"], r["animated_issue"] = f"{info[0]}x{info[1]}", ""
                            with lock:
                                changed.append((artist, album))
                        else:
                            if os.path.exists(tmp):
                                os.remove(tmp)
                            r["action"] = "encode failed: " + " | ".join(fails)
            except Exception as e:
                r["action"] = f"error: {e}"
            time.sleep(0.4)  # be gentle with Apple's API

        if args.static and r["static_issue"]:
            with lock:
                static_fix.append(path)
        print(f"{tag}: {r['action'] or r['static_issue'] or 'ok'}")
        return r


    jobs = max(1, args.jobs)
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        futs = [pool.submit(process, i, *a) for i, a in enumerate(albums, 1)]
        for fut in futs:
            rows.append(fut.result())

    if static_fix:
        cfg = "/tmp/fetchart-strict.yaml"
        with open(cfg, "w") as f:
            f.write("fetchart:\n  sources:\n    - coverart: releasegroup\n    - itunes\n"
                    "    - albumart\n    - coverart: release\n  enforce_ratio: 10px\n  minwidth: 500\n")
        print(f"\nRefetching static covers for {len(static_fix)} albums...")
        for p in static_fix:
            subprocess.run([*BEET, "-c", cfg, "fetchart", "-f", f"path:{p}"])
            for n in STATIC_NAMES:
                if os.path.exists(os.path.join(p, n)):
                    match_owner(os.path.join(p, n), p)
            changed.append(next((a, b) for q, a, b in albums if q == p))

    cols = ["path", "artist", "album", "static_res", "static_issue", "animated_res",
            "animated_issue", "stray_images", "action"]
    with open(args.report, "w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=cols)
        w.writeheader()
        w.writerows(rows)

    def count(key, pred):
        return sum(1 for r in rows if pred(r[key]))
    print(f"\nReport: {args.report}")
    print(f"  static problems:   {count('static_issue', bool)}")
    print(f"  no animated cover: {count('animated_issue', lambda v: v == 'none')}")
    print(f"  stray images:      {count('stray_images', bool)}")
    if args.animated:
        print(f"  animated upgraded: {count('action', lambda v: v.startswith('animated ->'))}")

    if changed and nd.enabled:
        try:
            nd.scan_and_warm(changed)
        except Exception as e:
            print(f"Navidrome warm-up skipped: {e}")
    elif changed:
        print("\nSet ND_USER/ND_PASS to auto-scan and pre-cache, or run a scan in Navidrome now.")


if __name__ == "__main__":
    main()
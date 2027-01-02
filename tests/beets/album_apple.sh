# Sourced by the checks of an album's covers, after album_songs.sh.
# fixcover.py, cover_upgrade.py and animated_cover.py as they are, with a made-up Apple Music behind them.
mkdir -p $T/scripts
cp /src/scripts/fixcover.py /src/scripts/cover_upgrade.py $T/scripts/
: > $T/scripts/am_hls_fix.py
ffmpeg -nostdin -loglevel error -f lavfi -i testsrc2=s=600x600:r=24:d=3 -c:v libx264 -pix_fmt yuv420p $T/film.mp4
cp /src/scripts/animated_cover.py $T/scripts/animated_cover.py
cat >> $T/scripts/animated_cover.py <<'STANDIN'


# ---- the made-up Apple Music and Cover Art Archive of the album_*.sh checks ----
import io, types, zlib
T = os.environ["T"]
RELEASE, GROUP = "11111111-1111-4222-8333-444444444444", "22222222-1111-4222-8333-444444444444"
CATALOG = {"1": ("Low Tide", "1999-03-01", 4, 3200, False), "2": ("Low Tide (Deluxe)", "2009-05-01", 9, 5000, True), "3": ("Low Tide (Huge)", "2012-05-01", 4, 900, True)}


def drawn(name, side, kind="JPEG"):
    from PIL import Image
    f = io.BytesIO()
    c = zlib.crc32(name.encode())
    Image.new("RGB", (side, side), (c & 255, c >> 8 & 255, c >> 16 & 255)).save(f, kind)
    return f.getvalue()


def heard(what):
    with open(T + "/asked", "a") as f:
        f.write(what + "\n")


def search_albums(sf, term):
    heard("search %s %s" % (sf, term))
    if os.path.exists(T + "/apple-is-away"):
        raise RuntimeError("nobody there")
    return [{"id": i, "attributes": {"name": n, "artistName": "Kites", "releaseDate": d, "trackCount": t}} for i, (n, d, t, *_) in CATALOG.items()] if sf == "us" else []


def amp_get(path, params=None):
    out = []
    for i in (params or {}).get("ids", "").split(","):
        name, date, songs, side, moves = CATALOG[i]
        at = {"name": name, "artistName": "Kites", "releaseDate": date, "trackCount": songs, "url": "https://music.apple.com/us/album/x/" + i,
              "artwork": {"url": "https://art.example/%s/{w}x{h}.{f}" % i, "width": side, "height": side}}
        if moves:
            at["editorialVideo"] = {"motionDetailSquare": {"video": "https://video.example/%s.m3u8" % i, "previewFrame": {"url": "https://film.example/%s/{w}x{h}.{f}" % i, "width": 1080, "height": 1080}}}
        out.append({"id": i, "attributes": at})
    return {"data": out}


def http_get(url, **how):
    heard("get " + url + (" " + how["headers"]["Range"] if how.get("headers") else ""))
    host, rest = url.split("/")[2], url.split("/")[3:]
    body, code = b"", 404
    if host in ("art.example", "film.example"):
        body, code = drawn(host[:4] + rest[0], int(rest[1].split("x")[0])), 200
    elif host == "coverartarchive.org" and rest[1] == RELEASE and not os.path.exists(T + "/archive-is-empty"):
        body, code = drawn("archive", {"front": 1400, "front-1200": 1200, "front-500": 500}[rest[2]]), 200

    def ok():
        if code >= 400:
            raise RuntimeError("HTTP %d" % code)
    return types.SimpleNamespace(status_code=code, content=body, raise_for_status=ok, iter_content=lambda n: iter([body[:n]]), close=lambda: None)


session = types.SimpleNamespace(get=http_get, headers={})
get_token = lambda refresh=False: "TOKEN-FOR-TESTS"
time = types.SimpleNamespace(sleep=lambda s: None, time=lambda: 0)
STANDIN
/venv/bin/python - "$T" <<'COPY'
import sys
T = sys.argv[1]
src = open("/src/scripts/cover_upgrade.py", encoding="utf-8").read().rstrip("\n") + "\n"
guard = '\n\nif __name__ == "__main__":\n    main()\n'
assert src.endswith(guard), "cover_upgrade.py no longer ends with its __main__ guard"
open(T + "/scripts/cover_upgrade.py", "w", encoding="utf-8").write(src[:-len(guard)] + '''

T = os.environ["T"]
motion_sources = lambda album_id, token, sf: [(T + "/film.mp4", 600, 600, "avc1")]
_made = encode_fit


def encode_fit(url, w, tmp, args):
    if os.path.exists(T + "/too-large"):
        return subprocess.CompletedProcess([], 0, "", ""), True
    return _made(url, w, tmp, args)
''')
COPY
export DOCTOR_COVER_SCRIPTS=$T/scripts AM_TOKEN=TOKEN-FOR-TESTS

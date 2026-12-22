#!/usr/bin/env python3
"""The covers of Joey's Apple Music playlists, for Atlas's Playlists page (plcovers1). Writes only to --out.

  sudo python3 tools/apple_covers.py "/mnt/Main/documents/code/streaming_imports/Apple Music Import/Apple Music Activity" --out DIR

Apple's export gives every playlist Joey has ever shared a public ID (pl.u-...). Apple Music's catalogue gives the cover
of such a playlist to anyone who asks, the way its web page does (server/atlas_looks.py's Apple), so nothing is signed
in and only the IDs go to Apple. A playlist never shared has no public ID, and its cover can't be had this way.

Writes DIR/am<Container Identifier>.jpg (the ID tools/apple_import.py gives the playlist, so Atlas finds it), SIZE
pixels at most (Apple makes the copy that size), and DIR/covers-report.json: what was found for each playlist.
Put the .jpg files in atlas/playlists/covers/ for Atlas to show them.
"""
import argparse
import json
import os
import sys
import time

sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "server"))
import atlas_looks  # noqa: E402

PUBLIC = "Public Playlist Identifier"
SIZE = 800


def export_playlists(export):
    d = os.path.join(export, "Apple Music Library Playlists.json")
    if os.path.isdir(d):
        f = next((x for x in sorted(os.listdir(d)) if x.endswith(".json")), None)
        d = os.path.join(d, f) if f else None
    if not d or not os.path.isfile(d):
        sys.exit("No Apple Music Library Playlists.json in %s" % export)
    with open(d, encoding="utf-8") as f:
        return json.load(f)


def cover_url(art, size=SIZE):
    """Apple's address for the cover at size x size at most, as a JPEG. None if it isn't Apple's own image server."""
    art = art if isinstance(art, dict) else {}
    url = art.get("url") or ""
    w, h = art.get("width") or size, art.get("height") or size
    side = min(size, max(int(w), int(h)))
    url = url.replace("{w}", str(side)).replace("{h}", str(side)).replace("{c}", "bb").replace("{f}", "jpg")
    return url if url and "{" not in url and atlas_looks.allowed(url) else None


def main(argv=None, apple=None, get=None, pause=3):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("export", help="the Apple Music Activity folder of Apple's export")
    ap.add_argument("--out", required=True, help="where the covers go (made if missing)")
    ap.add_argument("--storefront", default="us")
    a = ap.parse_args(argv)
    apple = apple or atlas_looks.Apple()
    get = get or atlas_looks.fetch
    os.makedirs(a.out, exist_ok=True)
    report, asked = [], {}
    for p in export_playlists(a.export):
        if not isinstance(p, dict):
            continue
        pid, public = "am%s" % p.get("Container Identifier"), p.get(PUBLIC)
        row = {"id": pid, "name": p.get("Title") or "", "public": public or None}
        if not public:
            row["got"] = "never shared"
            report.append(row)
            continue
        if public not in asked:
            try:
                got = apple.ask("/v1/catalog/%s/playlists/%s" % (a.storefront, public))
                asked[public] = (((got or {}).get("data") or [{}])[0].get("attributes") or {}) if got else None
            except atlas_looks.Gone as e:
                asked[public] = {"error": str(e)}
        at = asked[public]
        url = cover_url(at.get("artwork")) if at and not at.get("error") else None
        if at is None:
            row["got"] = "Apple doesn't know it (no longer shared?)"
        elif at.get("error"):
            row["got"] = "error: " + at["error"]
        elif not url:
            row["got"] = "no cover of its own"
        else:
            data = None
            for attempt in range(3):           # Apple's image server sometimes refuses a quick run of asks for a moment
                try:
                    data = get(url, {"User-Agent": "Mozilla/5.0", "Accept": "image/jpeg"}, 30)
                    break
                except Exception as e:  # noqa: BLE001  (one cover going wrong mustn't stop the rest)
                    row["got"] = "error: %s" % (getattr(e, "code", None) or type(e).__name__)
                    time.sleep(pause * (attempt + 1))
            if data is not None and data[:3] != b"\xff\xd8\xff":
                data, row["got"] = None, "Apple's answer wasn't a JPEG"
            if data:
                with open(os.path.join(a.out, pid + ".jpg.tmp"), "wb") as f:
                    f.write(data)
                os.replace(os.path.join(a.out, pid + ".jpg.tmp"), os.path.join(a.out, pid + ".jpg"))
                row.update(got="cover", file=pid + ".jpg", bytes=len(data))
        report.append(row)
    with open(os.path.join(a.out, "covers-report.json"), "w", encoding="utf-8") as f:
        json.dump(report, f, ensure_ascii=False, indent=1)
    n = sum(1 for r in report if r["got"] == "cover")
    print("%d playlists: %d covers, %d shared without a cover of their own, %d never shared, %d other"
          % (len(report), n, sum(1 for r in report if r["got"] == "no cover of its own"),
             sum(1 for r in report if r["got"] == "never shared"),
             sum(1 for r in report if r["got"] not in ("cover", "no cover of its own", "never shared"))))
    return report


if __name__ == "__main__":
    main()

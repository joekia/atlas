"""Bundle the design playground, its fonts and the existing reference sheets."""

import argparse
import base64
import json
import re
from pathlib import Path

HERE = Path(__file__).resolve().parent
FONTS = HERE / "fonts"


def encoded(file):
    return base64.b64encode(file.read_bytes()).decode("ascii")


def stylesheet(match):
    path = HERE / match[1]
    css = path.read_text(encoding="utf-8")
    css = re.sub(
        r'url\("([^"]+\.woff2)"\)',
        lambda m: f'url("data:font/woff2;base64,{encoded(path.parent / m[1])}")',
        css,
    )
    return f"<style>\n{css}\n</style>"


def script(match):
    code = (HERE / match[1]).read_text(encoding="utf-8")
    return f"<script>\n{code}\n</script>"


def build(pictures=None, artwork=None, sample=None):
    html = (HERE / "index.html").read_text(encoding="utf-8")
    html = re.sub(r'<link rel="stylesheet" href="([^"]+)">', stylesheet, html)
    html = re.sub(r'<script src="([^"]+)"></script>', script, html)
    files = {"../moodboard.jpg": ["image/jpeg", encoded(HERE / "../moodboard.jpg")]}
    for path in sorted((HERE / "artwork").glob("*.webp")):
        files["artwork/" + path.name] = ["image/webp", encoded(path)]
    if sample:
        # Six public demo fields per track. Never embed a complete ATLAS
        # snapshot (account, listening history, artwork URLs, etc.).
        rows = json.loads(sample.read_text(encoding="utf-8"))
        if not isinstance(rows, list) or not all(
            isinstance(row, list) and len(row) == 6
            and all(isinstance(s, str) and 0 < len(s) <= 300 for s in row[:3])
            and all(type(n) is int for n in row[3:])
            and 0 <= row[3] <= 9999 and 0 <= row[4] < 9 and 0 < row[5] <= 86400
            for row in rows
        ):
            raise ValueError("Expected demo title, artist, album, year, genre and seconds")
        files["sample"] = rows
    if artwork:
        if not artwork.is_dir():
            raise ValueError("Choose a folder of local artwork")
        types = {".jpg": "image/jpeg", ".png": "image/png"}
        for path in sorted(artwork.iterdir()):
            if path.suffix in types and re.fullmatch(r"[a-z0-9-]+", path.stem) and path.is_file():
                files["catalog/" + path.name] = [types[path.suffix], encoded(path)]
    catalog = (HERE / "catalog.js").read_text(encoding="utf-8")
    for name in sorted(set(re.findall(r'sheet: "([^"]+\.png)"', catalog))):
        key = "../themes/" + name
        files[key] = ["image/png", encoded(HERE / key)]
    if pictures:
        codes = set(re.findall(r'^\s*\["(A?[0-9]+[a-z])",', catalog, re.MULTILINE))
        for path in pictures.glob("*.png"):
            code = path.stem.split("-")[0].lstrip("0")
            if code in codes:
                files[code] = ["image/png", encoded(path)]
        if codes.difference(files):
            raise ValueError("Missing pictures: " + ", ".join(sorted(codes.difference(files))))
    html = html.replace('type="application/json">{}', 'type="application/json">' + json.dumps(files).replace("<", r"\u003c"))
    credits = [*sorted(FONTS.glob("*-OFL.txt")), HERE / "../../app/ui/fonts/IBM-Plex-OFL.txt",
               HERE / "artwork/README.md"]
    license_text = "\n".join(f.read_text(encoding="utf-8") for f in credits)
    return html.replace("</body>", f"<!--\n{license_text}\n-->\n</body>")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="Path for the standalone HTML file")
    parser.add_argument("--pictures", type=Path, help="Optional original pictures folder from the theme ZIP")
    parser.add_argument("--artwork", type=Path, help="Optional folder of local JPG sleeves and PNG wordmarks")
    parser.add_argument("--sample", type=Path, help="Optional JSON list of additional demo track metadata")
    args = parser.parse_args()
    target = args.output
    if target.suffix.lower() != ".html" or target.resolve() == HERE / "index.html":
        parser.error("Choose a new HTML file, separate from the playground entry point.")
    target.write_text(build(args.pictures, args.artwork, args.sample), encoding="utf-8")

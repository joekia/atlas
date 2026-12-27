#!/usr/bin/env python3
"""Draws ATLAS's icon in every size: the Dial, which Joey chose on Dec 26, 2026 ("D is good."). A ring of songs is the scale
around a volume knob, and the song that is followed is the large one, where the knob points.

    python3 tools/draw-icons.py            writes app/icons
    python3 tools/draw-icons.py SHEET.png  also a sheet with the small sizes enlarged, to look at

Needs Pillow, which the NAS has. What it writes is committed: neither GitHub's Mac nor the build for Windows draws anything.

- app/icons/icon.ico: Windows, from 16 to 256. A tile with round corners: Joey chose that on Dec 27, 2026, as the hard
  square stood out on the taskbar. The icon is the one exception to ATLAS's square corners.
- app/icons/ATLAS.iconset: the Mac, from 16 to 1024. In Apple's shape and margins, or macOS puts it on a grey plate.
- app/icons/icon.png: the same tile, large, for Tauri.
- app/icons/canary: the same three once more in orange, for ATLAS Canary.

Small sizes are not the large one made smaller: there are fewer songs, everything is thicker and stands on whole dots, and
16 is set dot by dot.
"""
import io, math, os, struct, sys

from PIL import Image, ImageDraw

ROOT = os.path.realpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
ICONS = os.path.join(ROOT, "app/icons")
GROUND, INK, STRONG = (5, 5, 5), (236, 235, 231), (106, 106, 106)
ORANGE = (255, 147, 38)     # ATLAS Canary, in place of INK (Joey, Dec 27, 2026: "the logo is orange instead of white")
FINE = 16       # each dot is drawn this many times finer, and then evened out

# # is ink, + is grey. The knob's ring is eight wide, and its pointer goes to the song that is followed.
SIXTEEN = """
................
.......##..###..
.......##..###..
...##......###..
...##...........
......####......
.....#....#.....
....#....#.#....
.##.#...#..#.++.
.##.#......#.++.
....#......#....
.....#....#.....
..##..####..++..
..##........++..
................
................
""".split()

# For each size: the middle of the ring, its radius, the songs' width, that of the followed one, the knob's radius and line,
# how many songs, and the line under them. All in dots. The songs of the small ones stand on whole dots.
CUTS = {
    20: dict(at=(10, 11), ring=8, song=2, large=4, knob=4.5, line=1.1, songs=7, under=0),
    24: dict(at=(12, 13), ring=9.5, song=3, large=5, knob=5, line=1.3, songs=7, under=0),
    32: dict(at=(16, 17.5), ring=13, song=3, large=5, knob=7, line=1.6, songs=11, under=0),
    40: dict(at=(20, 22), ring=15.4, song=3.4, large=6.4, knob=9, line=2, songs=11, under=0),
    48: dict(at=(24, 26.5), ring=18.4, song=4, large=7.4, knob=10.5, line=2, songs=11, under=0),
    64: dict(at=(32, 35.5), ring=24, song=5, large=9, knob=13.5, line=2.2, songs=11, under=0.8),
}
TOP, SWEEP = 135, 270       # degrees, clockwise from the right: where the scale begins, and how far it goes


def cut(size):
    """The drawing for this size. A large one is the draft (hub/logo-drafts/r3-dial.svg)."""
    if size in CUTS:
        return CUTS[size]
    one = size / 512
    return dict(at=(256 * one, 284 * one), ring=188 * one, song=38 * one, large=68 * one, knob=106 * one, line=12 * one, songs=11, under=2.5 * one)


def shape(size, inner, rounded):
    """What the icon is on: a square, or Apple's rounded one with this much of the width."""
    mask = Image.new("L", (size * FINE,) * 2, 0)
    edge = (size - inner) / 2 * FINE
    box = (edge, edge, size * FINE - edge - 1, size * FINE - edge - 1)
    ImageDraw.Draw(mask).rounded_rectangle(box, inner * FINE * 0.225 if rounded else 0, fill=255)
    return mask


def drawn(size, inner=None, what=None, ink=INK):
    """The icon, `size` dots wide. `inner`: how wide the ground is, for the Mac. `what`: which drawing goes on it."""
    rounded, inner = inner is not None, inner or size
    what = what or inner
    big = Image.new("RGB", (size * FINE,) * 2, GROUND)
    pen, off = ImageDraw.Draw(big), (size - what) / 2
    if what == 16:
        for down, row in enumerate(SIXTEEN):
            for across, dot in enumerate(row):
                if dot != ".":
                    x, y = (across + off) * FINE, (down + off) * FINE
                    pen.rectangle((x, y, x + FINE - 1, y + FINE - 1), fill=ink if dot == "#" else STRONG)
    else:
        on = cut(what)
        cx, cy = (part + off for part in on["at"])
        small = what in CUTS and what <= 32

        def disc(x, y, wide, colour):
            if small:       # its edges on whole dots
                x, y = (round(part - wide / 2) + wide / 2 for part in (x, y))
            r = wide / 2
            (pen.rectangle if wide <= 2 else pen.ellipse)(((x - r) * FINE, (y - r) * FINE, (x + r) * FINE - 1, (y + r) * FINE - 1), fill=colour)

        place = lambda r, turn: (cx + r * math.cos(math.radians(turn)), cy + r * math.sin(math.radians(turn)))
        if on["under"]:
            r, wide = on["ring"] + on["under"] / 2, max(1, round(on["under"] * FINE))
            pen.arc(((cx - r) * FINE, (cy - r) * FINE, (cx + r) * FINE, (cy + r) * FINE), TOP, TOP + SWEEP, fill=STRONG, width=wide)
        songs = on["songs"]
        followed = {7: 4, 11: 7}[songs]
        for nth in range(songs):
            x, y = place(on["ring"], TOP + SWEEP * nth / (songs - 1))
            if nth <= followed:
                disc(x, y, on["large"] if nth == followed else on["song"], ink)
            else:
                disc(x, y, on["song"], STRONG)
                if what >= 40:      # still to come: hollow, where there is room for it
                    disc(x, y, on["song"] - 2 * max(1.1, on["song"] * 0.13), GROUND)
        r = on["knob"]
        pen.ellipse(((cx - r) * FINE, (cy - r) * FINE, (cx + r) * FINE - 1, (cy + r) * FINE - 1), outline=ink, width=round(on["line"] * FINE))
        turn = TOP + SWEEP * followed / (songs - 1)
        near, far = place(r * (0.2 if small else 0.38), turn), place(r - on["line"] / 2, turn)
        pen.line([part * FINE for part in (*near, *far)], fill=ink, width=round(on["line"] * FINE))
    big.putalpha(shape(size, inner, rounded))
    # Evened out with the ground's colour under the edge, so that no light seam shows there.
    return big.resize((size, size), Image.BOX)


def png(picture):
    held = io.BytesIO()
    picture.save(held, "PNG", optimize=True)
    return held.getvalue()


WINDOWS = (256, 64, 48, 40, 32, 24, 20, 16)
# The Mac's sizes, how wide the ground is in each, and the drawing on it.
MAC = {16: (16, 16), 32: (32, 32), 64: (56, 48), 128: (104, None), 256: (206, None), 512: (412, None), 1024: (824, None)}


def write(folder="", ink=INK):
    sizes = [(size, png(drawn(size, size, ink=ink))) for size in WINDOWS]
    head, body = struct.pack("<HHH", 0, 1, len(sizes)), b""
    for size, held in sizes:
        head += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(held), 6 + 16 * len(sizes) + len(body))
        body += held
    files = {"icon.ico": head + body, "icon.png": png(drawn(512, 512, ink=ink))}
    for size, (inner, what) in MAC.items():
        held = png(drawn(size, inner, what, ink))
        if size != 1024 and size != 64:
            files[f"ATLAS.iconset/icon_{size}x{size}.png"] = held
        if size != 16 and size != 128:
            files[f"ATLAS.iconset/icon_{size // 2}x{size // 2}@2x.png"] = held
    for name, held in files.items():
        path = os.path.join(ICONS, folder, name)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "wb") as file:
            file.write(held)
    print(f"draw-icons: {len(files)} files, {sum(map(len, files.values())) // 1024} KB, in {os.path.relpath(os.path.join(ICONS, folder), ROOT)}")


def sheet(path):
    """The small ones as they are and enlarged, on the grey of a taskbar and on white, and the Mac's."""
    page = Image.new("RGB", (1500, 860), (32, 32, 32))
    page.paste((232, 232, 232), (0, 640, 1500, 860))
    x = 20
    for size in (16, 20, 24, 32, 40, 48):
        one = drawn(size, size)
        large = one.resize((224, 224), Image.NEAREST)
        page.paste(large, (x, 20), large)
        page.paste(one, (x, 260), one)
        page.paste(one, (x, 660), one)
        x += 244
    x = 20
    for size in (16, 32, 64, 128, 256):
        inner, what = MAC[size]
        one = drawn(size, inner, what)
        page.paste(one, (x, 340), one)
        if size < 256:
            page.paste(one, (x + 1000, 740), one)
        if size < 64:
            large = one.resize((224, 224), Image.NEAREST)
            page.paste(large, (900 + (0 if size == 16 else 244), 340), large)
        x += size + 24
    page.save(path)


if __name__ == "__main__":
    write()
    write("canary", ORANGE)
    if sys.argv[1:]:
        sheet(sys.argv[1])

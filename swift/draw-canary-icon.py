#!/usr/bin/env python3
"""Draws ATLAS Canary's icon: the Dial of app/icons/ATLAS.iconset with orange in the place of white. Needs nothing but Python.
What it writes is committed. Run it again when the Dial changes.

What is grey stays grey. Where white is evened out with the ground it is as dark as the grey, so a dot counts as part of the
white when a white one is beside it."""
import json, os, struct, zlib

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
FROM, TO = os.path.join(ROOT, "app/icons/ATLAS.iconset"), os.path.join(ROOT, "swift/App/Assets.xcassets/CanaryIcon.appiconset")
GROUND, INK, ORANGE = 5, 235, (255, 147, 38)        # #FF9326, as on Windows


def read(path):
    data, at, body = open(path, "rb").read(), 8, b""
    while at < len(data):
        size, kind = struct.unpack(">I4s", data[at:at + 8])
        part = data[at + 8:at + 8 + size]
        if kind == b"IHDR":
            wide, high, bits, colour, _, _, laced = struct.unpack(">IIBBBBB", part)
            assert (bits, colour, laced) == (8, 6, 0), path
        elif kind == b"IDAT":
            body += part
        at += 12 + size
    raw, row, rows = zlib.decompress(body), wide * 4, [bytearray(wide * 4)]
    for y in range(high):
        how, line, up = raw[y * (row + 1)], bytearray(raw[y * (row + 1) + 1:(y + 1) * (row + 1)]), rows[-1]
        for i in range(row):
            a, b, c = line[i - 4] if i > 3 else 0, up[i], up[i - 4] if i > 3 else 0
            if how == 1: line[i] = (line[i] + a) & 255
            elif how == 2: line[i] = (line[i] + b) & 255
            elif how == 3: line[i] = (line[i] + (a + b) // 2) & 255
            elif how == 4:
                p = a + b - c
                line[i] = (line[i] + min((abs(p - a), 0, a), (abs(p - b), 1, b), (abs(p - c), 2, c))[2]) & 255
        rows.append(line)
    return wide, high, rows[1:]


def write(path, wide, high, rows):
    part = lambda kind, body: struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))
    with open(path, "wb") as file:
        file.write(b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", wide, high, 8, 6, 0, 0, 0)) + part(b"IDAT", zlib.compress(b"".join(b"\0" + bytes(row) for row in rows), 9)) + part(b"IEND", b""))


def orange(wide, high, rows):
    light = [[row[x * 4 + 1] for x in range(wide)] for row in rows]
    white = [[one > 150 for one in row] for row in light]
    for y in range(high):
        for x in range(wide):
            if light[y][x] > GROUND and any(white[v][u] for v in range(max(0, y - 1), min(high, y + 2)) for u in range(max(0, x - 1), min(wide, x + 2))):
                much = min(1, (light[y][x] - GROUND) / (INK - GROUND))
                rows[y][x * 4:x * 4 + 3] = bytes(round(GROUND + (one - GROUND) * much) for one in ORANGE)


os.makedirs(TO, exist_ok=True)
images = []
for size in (16, 32, 128, 256, 512):
    for scale in (1, 2):
        name = f"icon_{size}x{size}{'@2x' if scale == 2 else ''}.png"
        wide, high, rows = read(os.path.join(FROM, name))
        orange(wide, high, rows)
        write(os.path.join(TO, name), wide, high, rows)
        images.append({"idiom": "mac", "scale": f"{scale}x", "size": f"{size}x{size}", "filename": name})
with open(os.path.join(TO, "Contents.json"), "w") as file:
    file.write(json.dumps({"images": images, "info": {"author": "xcode", "version": 1}}, indent=1) + "\n")
print("draw-canary-icon: 10 files")

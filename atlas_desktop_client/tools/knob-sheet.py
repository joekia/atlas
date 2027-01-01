#!/usr/bin/env python3
"""The volume knob's pictures, one for every percent, as the two sheets that the Windows app shows (app/ui/knob.js).

    tools/knob-sheet.py FOLDER

FOLDER has small-room-000.png to -100.png, the knob in the light of a room, and small-light-000.png to -100.png, its own light as
white behind an alpha channel (docs/VOLUME.md says how they were made). Ten stand in a row. Needs Python's Pillow.
"""
import os, sys
from PIL import Image

UI = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "app", "ui")
ONE, ROW = 160, 10  # sharp up to a screen set to 235 percent

for part in ("room", "light"):
    sheet = Image.new("RGBA", (ONE * ROW, ONE * 11))
    for percent in range(101):
        picture = Image.open(os.path.join(sys.argv[1], f"small-{part}-{percent:03}.png")).convert("RGBA").resize((ONE, ONE), Image.LANCZOS)
        sheet.paste(picture, (percent % ROW * ONE, percent // ROW * ONE))
    to = os.path.join(UI, f"knob-{part}.webp")
    # Of the light only the alpha counts, and that is always kept whole.
    sheet.save(to, quality=92 if part == "room" else 1, method=6)
    print(f"{os.path.basename(to)}: {os.path.getsize(to) // 1024} KB")

"""Makes the pretend library (tools/navidrome/songs.py) fit to be walked through: a cover in every folder, and an album of two
songs that are long enough to press keys during. music.py FOLDER, in the same image as songs.py."""
import colorsys
import os
import subprocess
import sys

from mutagen.flac import FLAC


def ffmpeg(*what):
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", *what], check=True)


album = os.path.join(sys.argv[1], "Kit Moran", "Long Way Round")
os.makedirs(album, exist_ok=True)
for number, (title, rate, tone) in enumerate((("First Light", 96000, 220), ("Second Wind", 44100, 330)), 1):
    path = os.path.join(album, "%02d.flac" % number)
    ffmpeg("-f", "lavfi", "-i", "sine=f=%d:r=%d:d=90" % (tone, rate), "-ac", "2", "-sample_fmt", "s32" if rate > 48000 else "s16", path)
    song = FLAC(path)
    song.update({"title": title, "artist": "Kit Moran", "album": "Long Way Round", "albumartist": "Kit Moran", "tracknumber": str(number), "genre": "Rock", "date": "2021"})
    song.save()
folders = sorted(folder for folder, _, files in os.walk(sys.argv[1]) if any(name.endswith((".flac", ".mp3")) for name in files))
for at, folder in enumerate(folders):
    two = ["0x%02x%02x%02x" % tuple(int(255 * part) for part in colorsys.hsv_to_rgb((at * 0.37 + turn) % 1, 0.65, light)) for turn, light in ((0, 0.9), (0.15, 0.25))]
    ffmpeg("-f", "lavfi", "-i", "gradients=s=600x600:c0=%s:c1=%s:x0=0:y0=0:x1=600:y1=600:d=1" % tuple(two), "-frames:v", "1", os.path.join(folder, "cover.jpg"))
os.system("chmod -R a+rX '%s'" % sys.argv[1])

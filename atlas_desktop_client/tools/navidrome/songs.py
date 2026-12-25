# Makes 60 small silent songs with many different tags, for a throwaway Navidrome (tools/nas-navidrome.sh). Runs in
# Doctor's image, which has ffmpeg and mutagen.
import os
import subprocess
import sys

from mutagen.easyid3 import EasyID3
from mutagen.flac import FLAC

GENRES = [["Rock"], ["Indie Rock", "Rock"], ["Pop"], ["Electronic", "House"], ["Hip Hop"], ["R&B"], [], ["Shoegaze"]]
ARTISTS = [("Blur", "Blur"), ("The Smiths", "Smiths, The"), ("Sigur Rós", "Sigur Rós"), ("Panchiko", ""), ("beabadoobee", "beabadoobee"), ("Lovejoy", "Lovejoy")]
KEYS = ["Am", "C", "F#m", "Bb", "", "Dm"]
TITLES = ["Night Drive", "night drive (Live)", "Ágætis byrjun", "100% Real", "Snow_Man", "The End", "Zebra", "alpha", "Beta's Song", "Ænima"]

for i in range(60):
    (artist, sort), flac = ARTISTS[i % 6], i % 5 != 0
    folder = os.path.join(sys.argv[1], artist, "Album %d" % (i // 4))
    os.makedirs(folder, exist_ok=True)
    path = os.path.join(folder, "%02d.%s" % (i, "flac" if flac else "mp3"))
    rate = [44100, 48000, 96000][i % 3] if flac else 44100
    how = ["-sample_fmt", "s16" if i % 2 else "s32"] if flac else ["-b:a", "128k"]
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "lavfi", "-i", "anullsrc=r=%d:cl=stereo" % rate, "-t", str(2 + i % 7)] + how + [path], check=True)
    tags = {
        "title": TITLES[i % 10] + ("" if i < 10 else " %d" % i), "artist": artist, "artistsort": sort, "album": "Album %d" % (i // 4),
        "albumartist": "Various Artists" if i // 4 == 3 else artist, "tracknumber": str(i % 4 + 1), "genre": GENRES[i % 8],
        "date": str(1985 + i % 40) if i % 9 else "", "bpm": str(70 + i * 2) if i % 4 else "",
    }
    if flac:
        song = FLAC(path)
        tags.update({"initialkey": KEYS[i % 6], "releasetype": ["album", "ep", "single"][i % 3]})
    else:
        try:
            song = EasyID3(path)
        except Exception:
            song = EasyID3()
    for name, value in tags.items():
        if value:
            song[name] = value
    song.save() if flac else song.save(path)
os.system("chmod -R a+rX '%s'" % sys.argv[1])
print("60 songs made")

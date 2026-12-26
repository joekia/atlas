"""Holds what the pretend device was handed against the songs (songs.py), sample by sample: compare.py SONGS HEARD.

The device writes one file for each rate, named after it and after its kind of number. A song is bit-perfect when every one of
its samples is there, in one run, with nothing but silence before and after."""
import glob
import os
import sys

SIZES = {"S32_LE": 4, "S24_LE": 4, "S24_3LE": 3, "S16_LE": 2}
wrong = 0
for song in sorted(glob.glob(f"{sys.argv[1]}/*.wav")):
    name = os.path.basename(song)
    bits, rate = map(int, name[2:-4].split("-"))
    raw = open(song, "rb").read()
    data = raw[raw.index(b"data") + 8:]
    found = glob.glob(f"{sys.argv[2]}/heard-{rate}-*.raw")
    if len(found) != 1:
        print(f"WRONG {name}: {'nothing was heard' if not found else 'heard in more than one kind of number'} at {rate} Hz")
        wrong += 1
        continue
    kind = found[0].split("-")[-1][:-4]
    size, have = SIZES[kind], bits // 8
    if size < have:
        print(f"WRONG {name}: the device was opened as {kind}, which holds less than the song's {bits} bits")
        wrong += 1
        continue
    # The song's own bits are the top ones, and there is nothing below them.
    want = b"".join(bytes(size - have) + data[at:at + have] for at in range(0, len(data), have))
    got = open(found[0], "rb").read()
    at = got.find(want[:64 * size])
    whole = at >= 0 and got[at:at + len(want)] == want and not any(got[:at]) and not any(got[at + len(want):])
    wrong += not whole
    print(f"{'ok   ' if whole else 'WRONG'} {name}: {len(want) // size // 2} samples each side, as {kind} at {rate} Hz{'' if whole else ', are not all there'}")
sys.exit(bool(wrong))

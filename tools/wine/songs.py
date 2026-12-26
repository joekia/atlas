"""Four songs of noise, songs.py FOLDER. No stretch of one is like another, so what a device was handed can be found in it."""
import random
import struct
import sys

random.seed(66)
for name, rate, bits, seconds in (("a-16-44100", 44100, 16, 3), ("b-24-96000", 96000, 24, 3), ("c-24-192000", 192000, 24, 2), ("d-32-48000", 48000, 32, 3)):
    size = bits // 8
    data = random.randbytes(rate * seconds * 2 * size)
    # WAVE_FORMAT_EXTENSIBLE, two channels, whole numbers.
    kind = struct.pack("<HHIIHHHHI", 0xFFFE, 2, rate, rate * 2 * size, 2 * size, bits, 22, bits, 3) + bytes.fromhex("0100000000001000800000aa00389b71")
    body = b"WAVEfmt " + struct.pack("<I", len(kind)) + kind + b"data" + struct.pack("<I", len(data)) + data
    with open(f"{sys.argv[1]}/{name}.wav", "wb") as song:
        song.write(b"RIFF" + struct.pack("<I", len(body)) + body)

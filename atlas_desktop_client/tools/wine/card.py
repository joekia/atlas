"""The sound card of the walk. ALSA's silent one takes music as fast as it comes, four seconds of it in one; this one takes it in its own
time, as a real one does. ALSA hands it over through a pipe (walk.sh). It writes nothing down.
card.py RATE FORMAT"""
import os
import sys
import time

# ALSA waits for the end of what it started when it closes, and another program of Wine's may still hold the pipe open: ATLAS would
# never close then. So it waits for this one, which goes at once.
if os.fork():
    os._exit(0)
rate, kind = int(sys.argv[1]), sys.argv[2]
second = rate * 2 * (2 if "16" in kind else 3 if "3LE" in kind or "3BE" in kind else 4)
piece = second // 100
began, taken = time.monotonic(), 0
while True:
    got = sys.stdin.buffer.read(piece)
    if not got:
        break
    taken += len(got)
    ahead = taken / second - (time.monotonic() - began)
    if ahead > 0:
        time.sleep(ahead)
    elif ahead < -0.5:
        # Nothing came for a while: it is no race to catch up.
        began, taken = time.monotonic(), 0

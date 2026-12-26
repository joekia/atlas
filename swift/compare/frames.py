"""How evenly frames came: frames.py <name>=<file> ... Each file holds the moments of 30 seconds, in milliseconds.

One rule for both apps, whatever the pace of each: a gap of more than 25 ms is one that a screen at 60 a second would show as a
frame missed, and more than 33.4 ms as two."""
import json, statistics, sys
for given in sys.argv[1:]:
    name, path = given.split("=", 1)
    came = json.load(open(path))
    gaps = [b - a for a, b in zip(came, came[1:])]
    seconds = (came[-1] - came[0]) / 1000
    print(f"{name}: {len(gaps) / seconds:.1f} frames a second, one each {statistics.median(gaps):.2f} ms; "
          f"over 25 ms: {sum(gap > 25 for gap in gaps)}, over 33.4 ms: {sum(gap > 33.4 for gap in gaps)}, worst {max(gaps):.1f} ms, "
          f"held up {sum(gap - 16.67 for gap in gaps if gap > 25) / seconds:.2f} ms a second")

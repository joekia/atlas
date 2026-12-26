"""How evenly frames came: frames.py <name>=<file or -> ... Each file holds the moments of 30 seconds, in milliseconds."""
import json, statistics, sys
for given in sys.argv[1:]:
    name, path = given.split("=", 1)
    text = open(path).read().strip()
    came = json.loads(text)
    gaps = [b - a for a, b in zip(came, came[1:])]
    usual = statistics.median(gaps)
    late = [gap for gap in gaps if gap > usual * 1.5]
    seconds = (came[-1] - came[0]) / 1000
    print(f"{name}: {len(gaps) / seconds:.1f} frames a second, one each {usual:.2f} ms; late {len(late)} of {len(gaps)}; lost {sum(gap - usual for gap in late) / seconds:.2f} ms a second; worst {max(gaps):.1f} ms; spread {statistics.pstdev(gaps):.2f} ms")

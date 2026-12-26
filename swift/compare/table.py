"""The middle of the rounds that rounds.sh kept, as a table: table.py build/numbers.txt"""
import json, re, statistics, sys
runs, odd = {}, []
last = kept = None
for line in open(sys.argv[1]):
    if match := re.match(r"(swift|today|none) (bar|now|alone) (\{.*\})", line):
        last, kept = json.loads(match[3]), runs.setdefault((match[2], match[1]), [])
        kept.append(last)
        match_was = f"{match[1]} {match[2]}"
    elif "it says" in line:
        said = json.loads(line.split("it says:", 1)[1] or "{}")
        if not (said.get("on_show") and said.get("playing")):
            # A window that is not on show draws nothing, so such a run says nothing.
            kept.pop()
            odd.append(f"{match_was} left out, {line.strip()}")
    else: odd.append(line.strip())
# A helper that only compiles for the graphics chip the first time is not the app.
def memory(run): return sum(int(one.rsplit(" ", 1)[1]) for one in run["each_mb"] if not one.startswith(("MTLCompiler", "SetStore")))
print(f"{'screen':7}{'app':7}{'runs':>5}{'CPU %':>16}{'energy mW':>18}{'chip %':>14}{'wakes/s':>14}{'memory MB':>16}{'drawer chip %':>18}")
for (screen, app), all in sorted(runs.items()):
    if not all: continue
    def cell(what):
        numbers = [what(run) for run in all]
        return f"{statistics.median(numbers):.1f} ({min(numbers):.0f}-{max(numbers):.0f})"
    print(f"{screen:7}{app:7}{len(all):>5}" + "".join(f"{cell(what):>{wide}}" for what, wide in ((lambda r: r["cpu_percent"], 16), (lambda r: r["energy_mw"], 18), (lambda r: r["gpu_percent"], 14), (lambda r: r["wakes_a_second"], 14), (memory, 16), (lambda r: r["drawer_gpu_percent"], 18))))
print("odd:", odd or "none")

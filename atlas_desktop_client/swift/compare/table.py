"""The middle of the runs that rounds.sh kept, as a table: table.py build/screens.txt

A run counts only when the window was on show and the song played all the time, and the same helpers were there at both ends.
"energy" is what the system counts for the app's own processes: their processor time, not the graphics chip. "drawer" is
WindowServer, which puts all windows of the Mac together, those of others too. Two helpers are left out of the memory: they
are the system's, and come and go."""
import json, re, statistics, sys
runs, odd = {}, []
for line in open(sys.argv[1]):
    match = re.match(r"(swift|today|none) (bar|now|alone) (\{.*\})", line)
    if not match:
        odd.append(line.strip())
        continue
    app, screen, run = match[1], match[2], json.loads(match[3])
    state = run["state"]
    if app != "none" and not (state.get("on_show") and state.get("playing") and not run["helpers_changed"]):
        odd.append(f"{app} {screen} left out: {json.dumps(state)}, helpers changed: {run['helpers_changed']}")
        continue
    runs.setdefault((screen, app), []).append(run)
def memory(run): return sum(int(one.rsplit(" ", 1)[1]) for one in run["each_mb"] if not one.startswith(("MTLCompiler", "SetStore")))
columns = [("CPU %", lambda r: r["cpu_percent"], 1), ("energy mW", lambda r: r["energy_mw"], 0), ("chip %", lambda r: r["gpu_percent"], 1), ("wakes/s", lambda r: r["wakes_a_second"], 0),
           ("memory MB", memory, 0), ("drawer CPU %", lambda r: r["drawer_cpu_percent"], 0), ("drawer chip %", lambda r: r["drawer_gpu_percent"], 0),
           ("colours/s", lambda r: r["state"].get("drawn_a_second", 0), 1), ("whole Mac mW", lambda r: r["mac_mw"] if r["mac_looks"] > 0 else None, 0), ("idle s", lambda r: r["idle_seconds"], 0)]
print("screen app   runs" + "".join(f"{name:>20}" for name, _, _ in columns))
for (screen, app), all in sorted(runs.items()):
    row = f"{screen:7}{app:6}{len(all):>4}"
    for _, what, places in columns:
        numbers = [number for number in map(what, all) if number is not None]
        row += f"{statistics.median(numbers):.{places}f} ({min(numbers):.{places}f}-{max(numbers):.{places}f})".rjust(20) if numbers else "-".rjust(20)
    print(row)
print("\n".join(odd))

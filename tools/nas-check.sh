#!/bin/bash
# Syntax checks for when the repo is on the NAS itself, which has neither Python 3.12 nor node.
#
#   bash tools/nas-check.sh
#
# Borrows the images of two apps that are already running: Atlas's (Python 3.12) and deepcrate's (node). Each check
# runs in a throwaway container with no network and the repo mounted read-only, so nothing can change. Needs sudo for
# docker. tests/run.py does everything else and runs fine on the NAS's own Python.
set -u
R=$(cd "$(dirname "$0")/.." && pwd)
img() { sudo -n docker inspect "$1" --format '{{.Image}}' 2>/dev/null; }
PY=$(img ix-navidrome-atlas-1)
NODE=$(img ix-deepcrate-deepcrate-1)
bad=0
if [ -z "$NODE" ]; then
  echo "  skipped JavaScript: deepcrate's container isn't there to borrow node from"
else
  sudo -n docker run --rm --network none --entrypoint node -v "$R/app/js:/js:ro" "$NODE" -e '
    const fs = require("fs"); let bad = 0, n = 0;
    for (const f of fs.readdirSync("/js").filter((f) => f.endsWith(".js"))) {
      n++; try { new Function(fs.readFileSync("/js/" + f, "utf8")); } catch (e) { bad++; console.log("  FAIL", f, e.message); }
    }
    console.log("  node " + process.version + ": " + n + " app scripts parse" + (bad ? ", " + bad + " FAILED" : ""));
    process.exit(bad ? 1 : 0);' || bad=1
fi
if [ -z "$PY" ]; then
  echo "  skipped Python 3.12: Atlas's container isn't there to borrow Python from"
else
  sudo -n docker run --rm --network none -v "$R:/src:ro" "$PY" python3 -c '
import glob, sys
bad = 0
for f in sorted(sum((glob.glob("/src/%s/*.py" % d) for d in ("server", "doctor", "plugins", "tests", "deploy", "tools")), [])):
    try:
        compile(open(f, encoding="utf-8").read(), f, "exec")
    except SyntaxError as e:
        bad += 1
        print("  FAIL", f[5:], e)
print("  python %d.%d: every .py compiles" % sys.version_info[:2] if not bad else "  %d FAILED" % bad)
sys.exit(1 if bad else 0)' || bad=1
fi
exit $bad

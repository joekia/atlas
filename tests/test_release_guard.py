"""The release tool refuses to ship Impeccable's live mode (deploy/make_release.py: live_leftovers).

  python3 tests/test_release_guard.py

While live mode runs, Impeccable adds a script tag for its helper (on localhost) to the app's page, and wraps the
element being redesigned in data-impeccable-variant markup. Both come out when live mode ends or a variant is
accepted; until then a release must not build. Standard library only.
"""
import importlib.util
import os
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "deploy"))
spec = importlib.util.spec_from_file_location("make_release", os.path.join(ROOT, "deploy", "make_release.py"))
mr = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mr)

PASSED, FAILED = [], []


def check(name, cond, detail=""):
    (PASSED if cond else FAILED).append(name)
    print("  %s %s%s" % ("ok  " if cond else "FAIL", name, "" if cond else "  " + str(detail)))


def tree(files):
    root = tempfile.mkdtemp(prefix="atlas-guard-")
    for rel, text in files.items():
        path = os.path.join(root, rel)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)
    return root


page = "<!DOCTYPE html><title>Atlas</title><body><script src=\"js/core.js\"></script></body>"
clean = tree({"app/index.html": page, "app/js/pages.js": "const x = 1;", "app/css/atlas.css": "body{}",
              "app/js/vendor/lib.min.js": "localhost impeccable data-impeccable-variant"})
check("a clean app passes (vendor libraries aren't looked at)", mr.live_leftovers(clean) == [], mr.live_leftovers(clean))
check("the real app has no live mode left in it", mr.live_leftovers(ROOT) == [], mr.live_leftovers(ROOT))
inj = page.replace("</body>", "<!-- impeccable-live-start --><script src=\"http://localhost:8400/live.js\"></script>"
                   "<!-- impeccable-live-end --></body>")
left = tree({"app/index.html": inj, "app/js/pages.js": "const x = 1;"})
check("live mode's script tag in the page: refused", mr.live_leftovers(left) == ["app/index.html"], mr.live_leftovers(left))
wrap = tree({"app/index.html": page, "app/js/pages.js": "h = `<div data-impeccable-variant=\"original\">`;"})
check("a variant wrapper left in the source: refused", mr.live_leftovers(wrap) == ["app/js/pages.js"], mr.live_leftovers(wrap))
src = open(os.path.join(ROOT, "deploy", "make_release.py"), encoding="utf-8").read()
check("make_release stops before building when there are any", "left = live_leftovers(ROOT)" in src
      and src.index("left = live_leftovers(ROOT)") < src.index('"tools", "build.py"'))

print()
print("%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)

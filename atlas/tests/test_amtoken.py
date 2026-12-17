"""Finding Apple Music's web token (scripts/animated_cover.py: pick_token, scrape_token).

  python3 tests/test_amtoken.py

The animated cover script reads Apple Music's catalog with the token music.apple.com's own player uses, found in the
site's scripts. Late Nov 2026 Apple reordered the token's header ({"typ": ...} first, so it starts "eyJ0" instead of
"eyJh"), the old pattern found nothing, and once the cached token ran out no album got an animated cover. Tokens and
pages here are made up; nothing is fetched. Standard library only (requests and am_hls_fix are stood in for).
"""
import base64
import importlib.util
import json
import os
import sys
import time
import types

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
for name in ("requests", "am_hls_fix"):
    if name == "am_hls_fix" or importlib.util.find_spec(name) is None:
        stub = types.ModuleType(name)
        stub.Session = lambda: types.SimpleNamespace(headers={})
        sys.modules[name] = stub
spec = importlib.util.spec_from_file_location("animated_cover", os.path.join(ROOT, "scripts", "animated_cover.py"))
ac = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ac)

PASSED, FAILED = [], []


def check(name, cond, detail=""):
    (PASSED if cond else FAILED).append(name)
    print("  %s %s%s" % ("ok  " if cond else "FAIL", name, "" if cond else "  " + str(detail)))


def b64(obj):
    return base64.urlsafe_b64encode(json.dumps(obj, separators=(",", ":")).encode()).decode().rstrip("=")


def jwt(header, exp=None):
    payload = {"iss": "TEAM", "iat": int(time.time()) - 60}
    if exp is not None:
        payload["exp"] = exp
    return b64(header) + "." + b64(payload) + "." + "S1gnatureS1gnatureS1gnature-_x"


LATER = int(time.time()) + 90 * 86400
NEW = jwt({"typ": "JWT", "alg": "ES256", "kid": "KEY1"}, LATER)        # what Apple serves now
OLD = jwt({"alg": "ES256", "typ": "JWT", "kid": "KEY1"}, LATER)        # what it served before
GONE = jwt({"typ": "JWT", "alg": "ES256", "kid": "KEY1"}, int(time.time()) - 10)
OTHER = jwt({"typ": "JWT", "alg": "HS256"}, LATER)

print("Picking the token out of a script")
check("today's header order ({\"typ\": ...} first, \"eyJ0\")", ac.pick_token('x="%s";' % NEW) == NEW)
check("the old order (\"eyJh\") still works", ac.pick_token('x="%s";' % OLD) == OLD)
check("an expired token is passed over for a good one", ac.pick_token('a="%s",b="%s"' % (GONE, NEW)) == NEW)
check("a token that isn't signed like Apple's (HS256) is passed over", ac.pick_token('a="%s",b="%s"' % (OTHER, NEW)) == NEW)
check("base64 that isn't a token is passed over", ac.pick_token('a="eyJub3QgYSB0b2tlbg.eyJub3QgYSB0b2tlbg.abcdefghijkl"') is None)
check("no token at all: nothing", ac.pick_token("function(){return 1}") is None)

print("Finding it on music.apple.com (made-up pages)")
PAGES = {
    "https://music.apple.com/us/browse": '<html><script type="module" crossorigin src="/assets/index~AbC123.js"></script></html>',
    "https://music.apple.com/assets/index~AbC123.js": 'import"./chunk~Zz9.js";const k="%s";' % GONE,
    "https://music.apple.com/assets/chunk~Zz9.js": 'const MEDIA_API_TOKEN="%s";' % NEW,
}
GOT = []


def fake_get(url, timeout=None):
    GOT.append(url)
    return types.SimpleNamespace(text=PAGES.get(url, ""), status_code=200 if url in PAGES else 404)


ac.session = types.SimpleNamespace(get=fake_get, headers={})
os.environ.pop("AM_TOKEN", None)
check("follows the page's script to the chunk that has it", ac.scrape_token() == NEW, GOT)
PAGES["https://music.apple.com/assets/chunk~Zz9.js"] = "nothing here"
try:
    ac.scrape_token()
    check("no token anywhere: says so", False)
except RuntimeError as e:
    check("no token anywhere: says so", "could not find Apple Music web token" in str(e), e)

print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)

"""Talk a vibe (vibe1): how server/atlas_vibe.py reads what somebody writes, and what Atlas answers before it is set up.

  python3 tests/test_vibe.py

Standard library only: the numbers (the model, the scores, the picking) are in tests/vibe_sound.py, which
tools/nas-check.sh runs in Atlas's image.
"""
import http.client
import importlib.util
import json
import os
import shutil
import sys
import tempfile
import threading
from http.server import ThreadingHTTPServer

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "server"))
import atlas_vibe as V  # noqa: E402

bad = []


def check(what, ok, more=""):
    print("  %s %s%s" % ("ok  " if ok else "BAD ", what, "" if ok or more == "" else "  %s" % (more,)))
    if not ok:
        bad.append(what)


ARTISTS = {a: {"name": n, "en": en, "places": places} for a, n, en, places in [
    ("lovejoy", "Lovejoy", "", ["Brighton"]), ("panchiko", "Panchiko", "", ["Nottingham"]), ("radiohead", "Radiohead", "", ["Oxford"]),
    ("palace", "Palace", "", ["London"]), ("blur", "Blur", "", ["London"]), ("strokes", "The Strokes", "", ["New York"]),
    ("glass", "Glass Animals", "", ["Oxford"]), ("party", "草東沒有派對", "No Party for Cao Dong", ["Taipei"]),
    ("kendrick", "Kendrick Lamar", "", ["Compton"]), ("doom", "MF DOOM", "", []), ("aphex", "Aphex Twin", "", []), ("muse", "Muse", "", []),
    ("jippy", "your best friend jippy", "", []), ("mice", "Living Mice", "", [])]}
SONGS = [("Heat Waves", "Glass Animals", 4), ("Sad", "Somebody", 1), ("Creep", "Radiohead", 9), ("Creep", "Somebody", 2), ("No Surprises (2009 remaster)", "Radiohead", 1)]
GENRES = {"indie rock", "rock", "hip hop", "jazz", "shoegaze", "pop", "country", "dance", "lo-fi", "alternative rock"}
EVERYDAY = set("palace muse blur heat waves strokes glass animals cure queen ocean your best friend living twin people when drives away film".split())
NAMES = V.Names(ARTISTS, SONGS, GENRES, lambda w: w in EVERYDAY)


def told(q, off=()):
    """What was understood, in short: ["land britain", "like Lovejoy", "not slow"]."""
    parts, missing, songs, seconds, _ = V.read(q, NAMES, 2026, off)
    out = []
    for p in parts:
        name = SONGS[p["song"]][0] if "song" in p else p["label"] or ARTISTS[p["who"]]["name"]
        out.append(("not " if p["not"] else "") + (p["kind"] + " " if p["kind"] != "mood" else "") + name)
    return out + ["missing " + m for m in missing] + (["%d songs" % songs] if songs else []) + (["%d s" % seconds] if seconds else [])


for q, want in [
    ("British vibes, like Lovejoy and Panchiko. Sad, slow.", ["land Britain", "like Lovejoy", "like Panchiko", "Sad", "Slow"]),
    ("british vibes like lovejoy and panchiko sad slow", ["land Britain", "like Lovejoy", "like Panchiko", "Sad", "Slow"]),
    ("Something like Radiohead but happier", ["like Radiohead", "Happy"]),
    ("songs like Heat Waves by Glass Animals", ["like Heat Waves"]),
    ("like Creep", ["like Creep"]),
    ("like No Surprises", ["like No Surprises (2009 remaster)"]),
    ("songs by Kendrick Lamar that are chill", ["by Kendrick Lamar", "Calm"]),
    ("kendrick and doom", ["like Kendrick Lamar", "like MF DOOM"]),
    ("muse", ["like Muse"]), ("a muse of mine", ["words muse"]),
    ("like jippy", ["like your best friend jippy"]),
    ("Blur and Oasis", ["like Blur", "missing Oasis"]),
    ("like The Smiths, slow", ["Slow", "missing The Smiths"]),
    ("like the smiths and the cure", ["missing the smiths", "missing the cure"]),
    ("sounds like No Party for Cao Dong", ["like 草東沒有派對"]),
    ("像草東沒有派對一樣", ["like 草東沒有派對"]),
    ("sound like the strokes but slower", ["like The Strokes", "Slow"]),
    ("like palace, but instrumental", ["like Palace", "Instrumental"]),
    # what is refused
    ("sad songs, not too slow, no rap", ["Sad", "not Slow", "not genre rap"]),
    ("no slow songs or sad songs", ["not Slow", "not Sad"]),
    ("sad but not slow", ["Sad", "not Slow"]),
    ("don't want anything loud", ["not Energetic"]),
    ("anything but rap", ["not genre rap"]),
    ("nothing but jazz", ["genre jazz"]),
    ("nothing like Radiohead, soft", ["not like Radiohead", "Calm"]),
    ("No, sad", ["Sad"]),
    ("no lyrics", ["Instrumental"]),
    # when, where, who, how often
    ("90s alternative rock I haven't heard in a while", ["years 1990s", "genre alternative rock", "heard Not heard for long"]),
    ("early 2000s rock that I've never heard", ["years 2000 to 2003", "genre rock", "heard New to you"]),
    ("songs from 1994 to 1998", ["years 1994 to 1998"]), ("1997", ["years 1997"]), ("before 1980", ["years Before 1980"]),
    ("since 2015", ["years Since 2015"]), ("old jazz", ["years Before 1990", "genre jazz"]), ("80s", ["years 1980s"]), ("the seventies", ["years 1970s"]),
    ("songs from Oxford", ["land Oxford"]), ("Scandinavian pop", ["land Scandinavia", "genre pop"]),
    ("shoegaze with female vocals", ["genre shoegaze", "voice A woman sings"]),
    # how long
    ("20 songs for a party", ["For a party", "20 songs"]), ("an hour of calm piano music", ["Calm", "Piano", "3600 s"]),
    ("20 sad songs", ["Sad", "20 songs"]), ("8 bit songs", ["Like a video game"]),
    ("half an hour of rap", ["genre rap", "1800 s"]), ("45 minutes, happy", ["Happy", "2700 s"]),
    ("soft songs under 3 minutes", ["Calm", "length Under 3 minutes"]), ("no longer than two minutes, punk", ["length Under 2 minutes", "genre punk"]),
    ("over 7 minutes", ["length Over 7 minutes"]), ("under 45 minutes, sad", ["Sad", "2700 s"]),
    ("short sad songs", ["length Short songs", "Sad"]), ("long instrumental songs", ["length Long songs", "Instrumental"]), ("a long walk", ["words long walk"]),
    ("no long songs", ["not length Long songs"]),
    # who sings, said as people say it
    ("warm and happy, a woman sings", ["Cosy", "Happy", "voice A woman sings"]), ("girls singing, dreamy", ["voice A woman sings", "Dreamy"]),
    ("songs where a man sings", ["voice A man sings"]),
    ("music to clean the house to", ["For chores"]), ("pump me up", ["Energetic"]), ("between 1995 and 2003", ["years 1995 to 2003"]), ("acoustic versions", ["Acoustic"]),
    # scenes
    ("driving home at 3am in the rain", ["To drive to", "Late at night", "Rainy"]),
    ("lo-fi hip hop beats", ["genre lo-fi", "genre hip hop", "Beats"]),
    ("songs that sound like the ocean", ["words ocean"]),
    ("when somebody in a film drives away", ["words somebody in a film drives away"]),
    ("K-pop bangers", ["genre K-pop", "Energetic"]),
    # nothing to go by
    ("", []), ("a playlist", []), ("...", []), ("😀", []),
]:
    got = told(q)
    if q.startswith("when somebody"):
        got = [g.replace("when ", "") for g in got]
    check(repr(q), got == want, got)

much = {q: [p.get("much") for p in V.read(q, NAMES, 2026)[0]] for q in ("very sad", "a bit sad", "sad", "very sad, a bit fast")}
check("very sad counts more, a bit sad less", much == {"very sad": [1.4], "a bit sad": [.6], "sad": [1], "very sad, a bit fast": [1.4, .6]}, much)
parts, _, _, _, said = V.read("British, sad, slow, no rap", NAMES, 2026, {":mood:slow"})
check("a part has an id that stays the same", [p["id"] for p in parts] == [":land:gb", ":mood:sad", ":mood:slow", "-:genre:hip-hop"], parts)
check("a part that is switched off, or refused, is not told to the model", said == "British sad", said)
check("what is asked twice is one part", told("sad, sad, sadness") == ["Sad"])
check("a very long text is cut", len(V.read("sad " * 5000, NAMES, 2026)[4]) <= V.MOST_WORDS)
for name, sounds in [(m[0], m[2]) for m in V.MOODS]:
    if set(sounds) - set(V.SOUNDS):
        check("%s asks for sounds there are" % name, False, set(sounds) - set(V.SOUNDS))
twice = [w for w in {w for _, said_, _ in V.MOODS for w in V.phrases(said_)} if sum(w in V.phrases(m[1]) for m in V.MOODS) > 1]
check("no word means two moods", not twice, twice)
check("every mood has a name of its own", len({m[0] for m in V.MOODS}) == len(V.MOODS))

# ---- the text cutting the model needs (the numbers after it are in vibe_sound.py)
check("a text is cut as GPT-2 does", V.pieces("don't stop  the 90s!") == ["don", "'t", " stop", " ", " the", " ", "90", "s", "!"] or
      V.pieces("don't stop  the 90s!") == ["don", "'t", " stop", " ", " the", " 90", "s", "!"], V.pieces("don't stop  the 90s!"))
check("each byte has a sign of its own", len(set(V.letters().values())) == 256 and V.letters()[32] == "\u0120")

# ---- asked over HTTP before it is set up
TMP = tempfile.mkdtemp(prefix="atlas-vibe-test-")
os.makedirs(os.path.join(TMP, "atlas", "app6"))
os.environ.update(ATLAS_HOME=os.path.join(TMP, "atlas"), ATLAS_DOCTOR_DIR=os.path.join(TMP, "doctor"), ATLAS_TMP=os.path.join(TMP, "tmp"),
                  ATLAS_ND_DB=os.path.join(TMP, "navidrome.db"))
spec = importlib.util.spec_from_file_location("atlas", os.path.join(ROOT, "server", "atlas.py"))
atlas = importlib.util.module_from_spec(spec)
try:
    spec.loader.exec_module(atlas)
except SyntaxError as e:
    print("  skipped the server: server/atlas.py needs a newer Python than %d.%d (%s)" % (sys.version_info[0], sys.version_info[1], e))
    atlas = None
if atlas:
    check("numpy may start two threads, not one for every core", os.environ.get("OPENBLAS_NUM_THREADS") == "2" and "numpy" not in sys.modules)
    lines = []
    atlas.VIBE.log = lambda *a: lines.append(" ".join(map(str, a)))
    httpd = ThreadingHTTPServer(("127.0.0.1", 0), atlas.Handler)
    threading.Thread(target=httpd.serve_forever, daemon=True).start()

    def ask(method, body=None, **headers):
        con = http.client.HTTPConnection("127.0.0.1", httpd.server_port, timeout=20)
        con.request(method, "/atlas/api/vibe", body if body is None or isinstance(body, str) else json.dumps(body), headers)
        r = con.getresponse()
        return r.status, json.loads(r.read())
    code, d = ask("GET")
    check("without the model it says what is missing", code == 200 and d["ready"] is False and "isn't on the NAS" in d["why"], d)
    code, d = ask("POST", {"words": "sad"})
    check("and answers a question with that", code == 503 and "isn't on the NAS" in d["error"], (code, d))
    for body in ("{", [], {}, {"words": 3}, {"words": "sad", "off": "x"}, {"words": "sad", "seen": [1]}, {"words": "sad", "count": True}):
        check("%s is refused" % (json.dumps(body) if not isinstance(body, str) else body), ask("POST", body)[0] == 400)
    check("another site can't ask", ask("POST", {"words": "sad"}, Origin="https://example.org")[0] == 403)
    os.makedirs(os.path.join(TMP, "atlas", "vibe", "model"))
    open(os.path.join(TMP, "atlas", "vibe", "model", "words.bin"), "w").close()
    code, d = ask("GET")
    check("before the first build it says so", d["ready"] is False and "next builds" in d["why"], d)
    open(os.path.join(TMP, "atlas", "vibe", "songs.npz"), "w").close()
    code, d = ask("POST", {"words": "my secret mood"})
    check("files that can't be read are an error with words, not a crash", code == 503 and "log" in d["error"], (code, d))
    check("the words somebody wrote are not in the log", lines and not any("secret" in x for x in lines), lines)
    httpd.shutdown()
shutil.rmtree(TMP, ignore_errors=True)
print("%d wrong" % len(bad) if bad else "Talk a vibe reads all of it.")
sys.exit(1 if bad else 0)

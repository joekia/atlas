"""What there is to read about albums and artists (stories1): server/atlas_stories.py against a pretend Apple Music,
Wikidata and Wikipedia, and GET /api/stories and /stories/<file> in server/atlas.py, asked over HTTP.

  python3 tests/test_stories.py

Standard library only. Nothing is fetched.
"""
import base64
import http.client
import importlib.util
import json
import os
import shutil
import sys
import tempfile
import threading
import urllib.error
import urllib.parse

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TMP = tempfile.mkdtemp(prefix="atlas-stories-test-")
HOME = os.path.join(TMP, "atlas")
os.makedirs(os.path.join(HOME, "app6"))
os.makedirs(os.path.join(HOME, "mb"))
os.environ.update(ATLAS_HOME=HOME, ATLAS_DOCTOR_DIR=os.path.join(TMP, "doctor"), ATLAS_TMP=os.path.join(TMP, "tmp"))
sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("atlas", os.path.join(ROOT, "server", "atlas.py"))
atlas = importlib.util.module_from_spec(spec)
try:
    spec.loader.exec_module(atlas)
except SyntaxError as e:
    print("  skipped: server/atlas.py needs a newer Python than %d.%d (%s)" % (sys.version_info[0], sys.version_info[1], e))
    sys.exit(0)
stories = atlas.atlas_stories
bad = []


def check(what, ok):
    print("  %s %s" % ("ok  " if ok else "BAD ", what))
    if not ok:
        bad.append(what)


print("Apple's notes")
got = stories.apple_blocks("Their third, <i>Night Bus</i>, is loud &amp; slow.<br />\nIt was made at home.\n \n∙ Recorded in a barn.\n• Sung in <b>one</b> take.\n<script>alert(1)</script>")
check("a line is a paragraph, a dot is a point, and italics stay", got == [
    {"p": ["Their third, ", {"i": "Night Bus"}, ", is loud & slow."]}, {"p": ["It was made at home."]}, {"li": ["Recorded in a barn."]}, {"li": ["Sung in one take."]}])
check("nothing is no story", stories.apple_blocks(None) == [] and stories.apple_blocks(" <br/> \n") == [])
album = lambda name, standard=None, short=None: {"name": name, "editorialNotes": {k: v for k, v in (("standard", standard), ("short", short)) if v}}
theirs = [album("Night Bus (Live)", "The concert."), album("Night Bus (Deluxe Edition)", "The long note."), album("Night Bus", None, "The short one."), album("Day Bus")]
check("the long note of another edition is better than the short one", stories.note_of("Night Bus", theirs) == "The long note.")
check("a studio album never gets a concert's note, nor the other way round", stories.note_of("Night Bus", theirs[:1]) is None and stories.note_of("Night Bus (Live)", theirs) == "The concert.")
check("another album's note is never taken", stories.note_of("Bus", theirs) is None and stories.note_of("Day Bus", theirs) is None)

print("Wikipedia's articles")
LONG = "It was written over a long winter in a house by the sea, and the band has said that the weather can be heard in it. "
ARTICLE = ('<p class="mw-empty-elt">\n</p><p><i><b>Night Bus</b></i> ( ; Nacht) is the third album by Tall Houses.<sup>[1]</sup>\n</p><h2 data-mw-anchor="Background">Background</h2>\n<p>' + LONG + '</p>'
           '<h3>Songs</h3><p>Dropped with its heading.</p><h3>Lyrics</h3><p>' + LONG + '</p><h2>Track listing</h2><ol><li>One</li></ol><h2>Legacy</h2><ul><li>Only a list</li></ul>'
           '<h2>Reception</h2><h3>Accolades</h3><p>A list.</p><h3>Reviews</h3><p>' + LONG + '</p><table><tr><td>4/5</td></tr></table><h2>References</h2><p>' + LONG + '</p>')
text = stories.article_blocks(ARTICLE)
check("the opening, put right", text[0] == {"p": [{"i": "Night Bus"}, " (Nacht) is the third album by Tall Houses."]})
check("the sections to read stay, and lists, tables and references go", [b.get("h2") or b.get("h3") for b in text if "p" not in b] == ["Background", "Lyrics", "Reception", "Reviews"] and "4/5" not in str(text) and "[1]" not in str(text))
first = lambda html: stories.article_blocks("<p>" + html + "</p>")[0]["p"][0]
check("the signs for how a name is said go, and what else the brackets say stays", first("a-ha (stylised as a-ha; Norwegian pronunciation: [ɑˈhɑː]) are a band") == "a-ha (stylised as a-ha) are a band" and first("M83 (French: [ɛm katʁ(ə)vɛ̃]) is a project") == "M83 is a project"
      and first("Dawid ([pɔtɕadwɔ]; born 1993) sings [live]") == "Dawid (born 1993) sings [live]" and first("Doma, lit. 'Silent', pronounced [mɐlˈt͡ɕat]) is") == "Doma, lit. 'Silent') is" and first("The ( TAYM) band") == "The (TAYM) band")
most, stories.MOST = stories.MOST, 200
check("a very long one stops at the end of a part", [b.get("h2") for b in stories.article_blocks(ARTICLE) if "h2" in b] == [])
stories.MOST = most

about = lambda name, page, says="An album.": stories.about_it(name, {"page": page, "text": [{"p": [says]}]})
check("another edition's name is about the same album", about("OK Computer OKNOTOK 1997 2017", "OK Computer") and about("Doolittle 25", "Doolittle (album)")
      and about("Your Touch - The EP", "Your Touch") and about("Acoustic Instruments, Part 2", "Acoustic Instruments pt2") and about("Don\u2019t Fear It: The Best of Bl\u00fce \u00d6yster", "Don't Fear It: The Best of Blu\u0308e O\u0308yster"))
check("and a name that only shares a word or two is not", not about("Live at the Barn", "Live in Tokyo") and not about("Night Bus", "Day Bus") and not about("The Wall", "The Works")
      and about("Night Bus", "Tall Houses", "It has Night Bus on it."))

of = lambda name, page, artist, says="They made One Trick.": stories.about_it(name, {"page": page, "text": [{"p": [says]}]}, artist)
check("an album never gets the article about its artist, even one that names it", not of("One Trick", "Lovejoy (band)", "Lovejoy") and not of("One Trick", "Lovejoy", "Lovejoy") and not of("Lovejoy", "Lovejoy (band)", "Lovejoy")
      and of("Lovejoy", "Lovejoy (album)", "Lovejoy") and of("Lovejoy", "Lovejoy", "Lovejoy") and of("One Trick", "One Trick (EP)", "Lovejoy") and of("Lovejoy", "Lovejoy (band)", None))

# ---------------------------------------------------------------- pretend servers

part = lambda d: base64.urlsafe_b64encode(json.dumps(d).encode()).decode().rstrip("=")
TOKEN = part({"alg": "ES256", "typ": "JWT", "kid": "x"}) + "." + part({"exp": 4102444800, "iss": "pretend"}) + "." + "s" * 40
ids = {n: "%08d-0000-4000-8000-000000000000" % n for n in range(1, 30)}
# What Wikidata has: whose MusicBrainz id, the English article if there is one, and whether that id was taken back.
ITEMS = {"Q1": ("P436", ids[11], "Night Bus (album)", "normal"), "Q2": ("P436", ids[12], "Something Else", "normal"), "Q3": ("P434", ids[1], "Tall Houses (band)", "preferred"),
         "Q4": ("P436", ids[14], "Broken page", "normal"), "Q5": ("P434", ids[3], None, "normal"), "Q6": ("P434", ids[2], "Another Mira", "deprecated")}
ARTICLES = {"Night Bus (album)": ARTICLE, "Something Else": "<p>" + LONG * 3 + "</p>", "Tall Houses (band)": "<p>Tall Houses are a band. " + LONG + "</p>", "Broken page": "<p>Short.</p>"}
APPLE = {"11": {"name": "Tall Houses", "artistBio": "Loud since 2009.", "bornOrFormed": "January 1, 2009", "origin": "Oxford, England", "isGroup": True},
         "22": {"name": "Mira Vale", "bornOrFormed": "June 23, 1992", "isGroup": False}}
calls, naps, trouble = [], [], {"apple": None, "wiki": None}


def pretend(url, headers=None, timeout=60, most=None):
    p = urllib.parse.urlsplit(url)
    q = dict(urllib.parse.parse_qsl(p.query))
    calls.append((p.hostname, p.path, q, headers or {}))
    gone = lambda code, **more: urllib.error.HTTPError(url, code, "no", {k.replace("_", "-"): v for k, v in more.items()}, None)
    if p.hostname == "music.apple.com":
        return ("<script>a='%s'</script>" % TOKEN).encode()
    if p.hostname == "amp-api.music.apple.com":
        if trouble["apple"]:
            raise gone(trouble["apple"])
        bits = p.path.split("/")
        if bits[-1] == "albums":
            data = theirs if bits[-2] == "11" and q["offset"] == "0" else []
            return json.dumps({"data": [{"attributes": a} for a in data]}).encode()
        return json.dumps({"data": [{"attributes": APPLE[bits[-1]]}]}).encode()
    if trouble["wiki"]:
        code, wait = trouble["wiki"].pop(0) if isinstance(trouble["wiki"], list) else trouble["wiki"]
        raise gone(code, Retry_After=wait)
    if p.hostname == "www.wikidata.org" and q["action"] == "query":
        prop = "P434" if "P434=" in q["srsearch"] else "P436"
        return json.dumps({"query": {"search": [{"title": item} for item, (of, i, _, _) in ITEMS.items() if of == prop and "%s=%s" % (prop, i) in q["srsearch"][15:].split("|")]}}).encode()
    if p.hostname == "www.wikidata.org":
        assert q["action"] == "wbgetentities", q
        return json.dumps({"entities": {item: {"claims": {of: [{"rank": rank, "mainsnak": {"datavalue": {"value": i}}}, {"rank": "normal", "mainsnak": {"snaktype": "novalue"}}]},
                                               "sitelinks": {"enwiki": {"title": title}} if title else {}} for item, (of, i, title, rank) in ITEMS.items() if item in q["ids"].split("|")}}).encode()
    assert p.hostname == "en.wikipedia.org", p.hostname
    title = q["titles"]
    if trouble.get("says"):
        if isinstance(trouble["says"], list):
            return json.dumps({"error": {"code": trouble["says"].pop(0)}}).encode()
        return json.dumps({"error": {"code": trouble["says"]}}).encode()
    return json.dumps({"query": {"pages": [{"title": title, "canonicalurl": "https://en.wikipedia.org/wiki/" + title.replace(" ", "_"), "extract": ARTICLES[title]}]}}).encode()


print("The stories of a library")
row = lambda key, title, n, nd: [key, title, "", ids[n], 2000, 0, 0, "", "", "", [], "", "", nd]
names = {1: "Tall Houses", 2: "Mira Vale", 3: "Nobody Known"}
lib = {"albums": [row("a1", "Night Bus", 1, "nd1"), row("a2", "Day Bus", 1, "nd2"), row("a3", "Quiet", 2, "nd3"), row("a4", "Unheard", 3, "nd4"), row("a5", "Night Bus (Remastered)", 1, "nd5")],
       "artists": [[ids[n], names[n], 0, 9, 0, None, [], ""] for n in names]}
write = lambda name, what: json.dump(what, open(os.path.join(HOME, name), "w"))
write("lib.json", lib)
write("match.json", {"rg": {ids[11]: "a1", ids[12]: "a2", ids[14]: "a4"}})
write("looks.json", {"artists": {ids[1]: {"apple": "11", "front": "us"}, ids[2]: {"apple": "22", "front": "tw"}}})
albums, artists = atlas.stories_library()
check("the library as the build left it: groups, and the Apple artist of each", {a["id"]: a["group"] for a in albums} == {"a1": ids[11], "a2": ids[12], "a3": "", "a4": ids[14], "a5": ids[11]}
      and {a["name"]: (a["apple"], a["front"]) for a in artists} == {"Tall Houses": ("11", "us"), "Mira Vale": ("22", "tw"), "Nobody Known": (None, None)})
said, clock = [], [1000000]
run = lambda: stories.refresh(HOME, atlas.stories_library, log=lambda *a: said.append(" ".join(map(str, a))), get=pretend, ua="Pretend/1 ( me@example.org )", pause=0, now=lambda: clock[0], sleep=naps.append)
story = lambda kind, key: json.load(open(os.path.join(HOME, "stories", stories.load(HOME)[kind][key]["f"])))
run()
kept = stories.load(HOME)
one = story("albums", "a1")
check("an album has Apple's note first, then the article with where it is from", [p["by"] for p in one["parts"]] == ["Apple Music", "Wikipedia"] and one["parts"][0]["text"] == [{"p": ["The long note."]}]
      and one["parts"][1]["page"] == "Night Bus (album)" and one["parts"][1]["url"] == "https://en.wikipedia.org/wiki/Night_Bus_(album)")
check("another edition has the same story", kept["albums"]["a5"]["f"] == kept["albums"]["a1"]["f"])
check("an article that doesn't name the album is left out, and said", "f" not in kept["albums"]["a2"] and any("Something Else" in s for s in said))
check("one that says next to nothing is none, and nobody makes anything up", "f" not in kept["albums"]["a4"] and "f" not in kept["albums"]["a3"])
band = story("artists", ids[1])
check("an artist has the biography, the article and the facts, and a first of January is only a year", [p["by"] for p in band["parts"]] == ["Apple Music", "Wikipedia"] and band["facts"] == {"since": "2009", "group": True, "from": "Oxford, England"})
check("facts alone are kept too", story("artists", ids[2]) == {"facts": {"since": "June 23, 1992", "group": False}, "parts": []})
check("a shop outside the US is asked for English", all(c[2].get("l") == "en-GB" for c in calls if "/tw/" in c[1]) and not any("l" in c[2] for c in calls if "/us/" in c[1]))
check("no contact goes to Apple, and Wikipedia gets it", not any("example.org" in str(c[3]) for c in calls if "apple" in c[0]) and all("example.org" in str(c[3]) for c in calls if "wiki" in c[0]))
check("an artist's list of albums is asked for once", sum(c[1].endswith("/11/albums") for c in calls) == 1)
del calls[:]
run()
check("a second time asks nobody anything", not calls)
clock[0] += 22 * 86400
run()
check("three weeks on only what had nothing is looked for again", {c[2]["titles"] for c in calls if c[0] == "en.wikipedia.org"} == {"Something Else", "Broken page"})

print("When someone doesn't answer")
wiki = stories.Wiki(pretend, None, 1.1, naps.append)
del naps[:]
trouble["wiki"] = [(429, "40"), (503, "")]
found = wiki.pages("P436", [ids[11], ids[14], "no id"])
check("told it asks too fast, it goes slower from then on", found == {ids[11]: "Night Bus (album)", ids[14]: "Broken page"} and naps[:4] == [1.1, 40, min(1.1 * 3, 7), 20] and naps[4:] == [7, 7])
trouble["wiki"] = None
clock[0] += 61 * 86400
trouble.update(apple=503, wiki=(500, "0"))
before = stories.load(HOME)
run()
after = stories.load(HOME)
check("every story stays, and is tried again the next day", all(before[k][i].get("f") == after[k][i].get("f") for k in before for i in before[k]) and after["albums"]["a1"]["next"] == clock[0] + 86400)
trouble.update(apple=None, wiki=[(429, "7"), (429, "30")])
clock[0] += 2 * 86400
del naps[:]
run()
check("asked to wait a little, it waits as long as it was told", [n for n in naps if n] == [7, 30] and stories.load(HOME)["albums"]["a1"]["next"] == clock[0] + 60 * 86400)
clock[0] += 61 * 86400
trouble["wiki"] = (429, "1000")
del calls[:]
run()
check("asked to wait long, it stops asking until the next day", sum("wiki" in c[0] for c in calls) == 1 and stories.load(HOME)["albums"]["a1"]["next"] == clock[0] + 86400
      and stories.load(HOME)["albums"]["a1"]["f"] == before["albums"]["a1"]["f"])
trouble.update(wiki=None, says="ratelimited")
clock[0] += 2 * 86400
run()
check("a refusal that comes as an answer is no answer: the text stays", any("ratelimited" in s for s in said) and stories.load(HOME)["albums"]["a1"]["f"] == before["albums"]["a1"]["f"])
trouble["says"] = ["cirrussearch-too-busy-error", "maxlag"]
clock[0] += 2 * 86400
del naps[:]
run()
check("too busy, it is asked again a little later", [n for n in naps if n] == [5, 20] and stories.load(HOME)["albums"]["a1"]["next"] == clock[0] + 60 * 86400)
trouble["says"] = None
clock[0] += 61 * 86400
was = stories.load(HOME)["artists"][ids[1]]["f"]
APPLE["11"]["artistBio"] = "Louder since 2010."
lib["albums"] = [r for r in lib["albums"] if r[3] != ids[2]]
write("lib.json", lib)
run()
files = set(os.listdir(os.path.join(HOME, "stories")))
now = stories.load(HOME)
check("a new text takes the old one's place, and files nobody has go", now["artists"][ids[1]]["f"] != was and was not in files and ids[2] not in now["artists"] and files == {r["f"] for k in now.values() for r in k.values() if "f" in r})
write("match.json", {})
open(os.path.join(HOME, "lib.json"), "w").write("{}")
run()
check("a library that can't be read removes nothing", stories.load(HOME) == now and set(os.listdir(os.path.join(HOME, "stories"))) == files)
write("lib.json", lib)
check("Apple's token is nowhere on disk or in the log", not any(TOKEN in open(os.path.join(d, f), "rb").read().decode("latin1") for d, _, fs in os.walk(HOME) for f in fs) and TOKEN not in str(said))

print("What a player asks for")
handler = next(v for v in vars(atlas).values() if isinstance(v, type) and issubclass(v, atlas.BaseHTTPRequestHandler) and v is not atlas.BaseHTTPRequestHandler)
srv = atlas.ThreadingHTTPServer(("127.0.0.1", 0), handler)
threading.Thread(target=srv.serve_forever, daemon=True).start()


def ask(path):
    c = http.client.HTTPConnection("127.0.0.1", srv.server_address[1], timeout=10)
    c.request("GET", "/atlas" + path)
    r = c.getresponse()
    got = r.status, dict(r.getheaders()), r.read()
    c.close()
    return got


code, _, body = ask("/api/stories")
got = json.loads(body)
check("GET /api/stories: by Navidrome's album ids", code == 200 and got["albums"] == {"nd1": now["albums"]["a1"]["f"], "nd5": now["albums"]["a1"]["f"]}
      and [(a["name"], a["albums"]) for a in got["artists"]] == [("Tall Houses", ["nd1", "nd2", "nd5"])])
code, head, body = ask("/stories/" + got["albums"]["nd1"])
check("a story, which may be kept for good", code == 200 and json.loads(body) == story("albums", "a1") and "immutable" in head["Cache-Control"] and "json" in head["Content-Type"])
check("nothing else in Atlas's folder is served", all(ask("/stories/" + p)[0] == 404 for p in ("../lib.json", "..%2Flib.json", "%2e%2e/lib.json", "0" * 20 + ".json", "stories.json", "")))
srv.shutdown()

print("Who is told what")
told = {}


class Asked(Exception):
    pass


def opened(req, timeout=None):
    told["wikidata"] = req.get_header("User-agent")
    raise Asked()


def looks_refresh(home, artists, marks, log=None, ua=None):
    told["looks"] = ua
    marks(["Q1"])


was = atlas.UA, atlas.atlas_looks.refresh, atlas.atlas_stories.refresh, atlas.urllib.request.urlopen, atlas.log
atlas.UA = atlas.UA_BASE + " ( me@example.org )"
atlas.atlas_looks.refresh, atlas.atlas_stories.refresh = looks_refresh, lambda home, library, log=None, ua=None: told.update(stories=ua)
atlas.urllib.request.urlopen, atlas.log = opened, lambda *a: None
atlas.looks_run()
atlas.UA, atlas.atlas_looks.refresh, atlas.atlas_stories.refresh, atlas.urllib.request.urlopen, atlas.log = was
check("Wikipedia, Wikidata and Wikimedia get a name for Atlas and never the contact address", sorted(told) == ["looks", "stories", "wikidata"] and all(v and v.startswith("AtlasMusicCompanion/") and "@" not in v for v in told.values()))
shutil.rmtree(TMP, ignore_errors=True)
if bad:
    print("%d wrong" % len(bad))
    sys.exit(1)
print("All good")

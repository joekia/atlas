"""Spotify playlists on Atlas's server (spotplay1): reading a public playlist from its link, saying what couldn't be
read, Import, and the hand-over to Doctor for the Navidrome playlist.

  python3 tests/test_spotify_playlists.py

A fake Spotify on 127.0.0.1 serves the two public pages Atlas reads, in the shapes Spotify used in December 2026: the
embed player (a __NEXT_DATA__ script with the first 100 songs) and the playlist's own page as served to a program (a
base64 initialState with the name, owner, real length and the first 30 songs with albums, plus music:song_count).
Nothing here reaches the internet. Standard library only.
"""
import base64
import http.client
import http.server
import importlib.util
import json
import os
import shutil
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TMP = tempfile.mkdtemp(prefix="atlas-spotify-test-")
HOME = os.path.join(TMP, "atlas")
DOCTOR = os.path.join(TMP, "doctor")
os.makedirs(os.path.join(HOME, "playlists"))
os.makedirs(DOCTOR)

# ---- the fake Spotify
B = "37i9dQZF1DX4UtSsGT1Sbe"          # 150 songs: the embed lists 100, one of them a podcast episode, one a local file
S = "0aBcDeFgHiJkLmNoPqRsTu"          # 4 songs, all listed
P = "PrivatePlaylistXXXXXXX"          # not public: both pages are 404
N = "NoPageButEmbedAAAAAAAA"          # the embed has 100, the page has nothing Atlas can read
K = "BrokenEmbedBBBBBBBBBBB"          # the embed has no list; the page has its 30
E = "ServerErrorCCCCCCCCCCC"          # Spotify answers 500
SEEN = []


def track(i, title, artists, ms, kind="track", uri=None):
    return {"uri": uri or "spotify:%s:T%021d" % (kind, i), "uid": "u%d" % i, "title": title, "subtitle": ", ".join(artists),
            "duration": ms, "entityType": kind, "isPlayable": True, "isExplicit": False, "audioPreview": None}


def embed_page(name, owner, tracks):
    data = {"props": {"pageProps": {"state": {"data": {"entity": {"type": "playlist", "name": name, "title": name,
                                                                  "subtitle": owner, "trackList": tracks}}}}}}
    return ('<html><head></head><body><script id="__NEXT_DATA__" type="application/json">%s</script></body></html>'
            % json.dumps(data)).encode()


def item_v3(i, title, artists, album, secs, kind="TRACK"):
    return {"itemV3": {"__typename": "EntityResponseWrapper", "data": {
        "uri": "spotify:%s:T%021d" % ("track" if kind == "TRACK" else "episode", i),
        "entityTypeTrait": {"type": "ENTITY_TYPE_" + kind},
        "consumptionExperienceTrait": {"duration": {"seconds": secs}},
        "identityTrait": {"name": title, "type": "Song", "contributors": {"items": [{"name": a} for a in artists]},
                          "contentHierarchyParent": {"identityTrait": {"name": album}}}}}}


def own_page(pid, name, owner, total, items, meta=True):
    st = {"entities": {"items": {"spotify:playlist:" + pid: {
        "name": name, "description": "Songs <a href=\"x\">for</a> &amp; driving", "ownerV2": {"data": {"name": owner}},
        "content": {"totalCount": total, "items": items, "pagingInfo": {"nextOffset": 30}}}}}}
    head = ('<meta property="og:title" content="%s"/><meta name="music:song_count" content="%d"/>' % (name, total)) if meta else ""
    return ('<html><head>%s</head><body><script id="initialState" type="text/plain">%s</script></body></html>'
            % (head, base64.b64encode(json.dumps(st).encode()).decode())).encode()


BIG_TRACKS = [track(0, "Hungry Like the Wolf - 2009 Remaster", ["Duran Duran"], 220626),
              track(1, "EARFQUAKE", ["Tyler, The Creator", "Playboi Carti"], 190066),
              track(2, "Ode to Sleep", ["twenty one pilots"], 308000)]
BIG_TRACKS += [track(i, "Song %d" % i, ["Band %d" % (i % 7)], 200000 + i) for i in range(3, 98)]
BIG_TRACKS += [track(98, "A Podcast Hour", ["Some Show"], 3600000, kind="episode"),
               track(99, "Home Demo", ["Joey's Friend"], 150000, uri="spotify:local:Joey%27s+Friend:Demos:Home+Demo:150")]
BIG_ITEMS = [item_v3(0, "Hungry Like the Wolf - 2009 Remaster", ["Duran Duran"], "Rio (Collector's Edition)", 220),
             item_v3(1, "EARFQUAKE", ["Tyler, The Creator", "Playboi Carti"], "IGOR", 190),
             item_v3(2, "Ode to Sleep", ["twenty one pilots"], "Vessel", 308)]
BIG_ITEMS += [item_v3(i, "Song %d" % i, ["Band %d" % (i % 7)], "Album %d" % i, 200) for i in range(3, 30)]
SMALL_TRACKS = [track(200, "Sudno", ["Molchat Doma"], 190000), track(201, "Ode to Sleep", ["twenty one pilots"], 308000),
                track(202, "Hula Girl", ["The Neighbourhood"], 200000), track(203, "Toska", ["Molchat Doma"], 210000)]
SMALL_ITEMS = [item_v3(200, "Sudno", ["Molchat Doma"], "Etazhi", 190), item_v3(201, "Ode to Sleep", ["twenty one pilots"], "Vessel", 308),
               item_v3(202, "Hula Girl", ["The Neighbourhood"], "Hula Girl", 200), item_v3(203, "Toska", ["Molchat Doma"], "Etazhi", 210)]
PAGES = {
    "/embed/playlist/" + B: embed_page("All Out 80s", "Spotify", BIG_TRACKS),
    "/playlist/" + B: own_page(B, "All Out 80s", "Spotify", 150, BIG_ITEMS),
    "/embed/playlist/" + S: embed_page("Night Drive", "joey", SMALL_TRACKS),
    "/playlist/" + S: own_page(S, "Night Drive", "joey", 4, SMALL_ITEMS),
    "/embed/playlist/" + N: embed_page("Long One", "someone", [track(300 + i, "Long %d" % i, ["L"], 100000) for i in range(100)]),
    "/playlist/" + N: b"<html><head></head><body>an app shell</body></html>",
    "/embed/playlist/" + K: b"<html><body>a new player</body></html>",
    "/playlist/" + K: own_page(K, "Changed Player", "someone", 30, BIG_ITEMS),
}


class FakeSpotify(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        SEEN.append((self.path, self.headers.get("User-Agent", ""), self.headers.get("Cookie")))
        if self.path == "/bounce":
            self.send_response(302)
            self.send_header("Location", "http://elsewhere.example/playlist/" + S)
            self.end_headers()
            return
        if E in self.path:
            self.send_response(500)
            self.end_headers()
            return
        body = PAGES.get(self.path.split("?")[0])
        self.send_response(200 if body else 404)
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        self.wfile.write(body or b"not found")

    def log_message(self, *a):
        pass


spot = http.server.ThreadingHTTPServer(("127.0.0.1", 0), FakeSpotify)
threading.Thread(target=spot.serve_forever, daemon=True).start()

os.environ.update(ATLAS_HOME=HOME, ATLAS_DOCTOR_DIR=DOCTOR, ATLAS_SPOTIFY_URL="http://127.0.0.1:%d" % spot.server_address[1])
spec = importlib.util.spec_from_file_location("atlas", os.path.join(ROOT, "server", "atlas.py"))
atlas = importlib.util.module_from_spec(spec)
try:
    spec.loader.exec_module(atlas)
except SyntaxError as e:
    print("  skipped: server/atlas.py needs a newer Python than %d.%d (%s)" % (sys.version_info[0], sys.version_info[1], e))
    sys.exit(0)
atlas.log = lambda *a: None

PASSED, FAILED = [], []


def check(name, cond, detail=""):
    (PASSED if cond else FAILED).append(name)
    print("  %s %s%s" % ("ok  " if cond else "FAIL", name, "" if cond else "  " + str(detail)))


def raises(fn, *a):
    try:
        fn(*a)
    except atlas.SpotifyError as e:
        return str(e), e.code
    return None, None


# ---- the library: three songs in it, each with its Navidrome id
f, n = atlas.fold, atlas.norm_title
LIB = {"t1": ["Ode to Sleep", "twenty one pilots", "ar1", "rock", "a10", None],
       "t2": ["Hula Girl", "The Neighbourhood", "ar3", "rock", "a12", None],
       "t3": ["Hungry Like the Wolf", "Duran Duran", "ar4", "pop", "a13", None]}
ND = {"t1": "nd-ode", "t2": "nd-hula", "t3": "nd-wolf"}


def write_match(lib, nd):
    json.dump({"t": lib, "rec": {}, "rg": {}, "albums": {}, "nd": nd,
               "at": {f(v[1]) + "|" + n(v[0]): k for k, v in lib.items()}}, open(os.path.join(HOME, "match.json"), "w"))
    t = time.time() + len(lib)
    os.utime(os.path.join(HOME, "match.json"), (t, t))      # have_index() looks again when the file is newer


write_match(LIB, ND)
json.dump({"source": "Apple Music", "playlists": [{"id": "am1", "name": "Rock", "items": [
    {"artist": "Radiohead", "title": "There There"}]}]}, open(os.path.join(HOME, "playlists", "apple.json"), "w"))

print("The link")
pid = atlas.spotify_playlist_id
check("a shared link, with ?si=", pid("https://open.spotify.com/playlist/%s?si=4c1b2e" % S) == S)
check("  with a country part", pid("https://open.spotify.com/intl-de/playlist/%s" % S) == S)
check("  without https://", pid("open.spotify.com/playlist/%s" % S) == S)
check("  the embed player's link", pid("https://open.spotify.com/embed/playlist/%s?utm_source=x" % S) == S)
check("  an old /user/…/playlist/ link", pid("https://open.spotify.com/user/joey/playlist/%s" % S) == S)
check("  inside share text", pid("Listen to Night Drive on Spotify: https://open.spotify.com/playlist/%s?si=x" % S) == S)
check("a spotify: URI, old and new", pid("spotify:playlist:" + S) == S and pid("spotify:user:joey:playlist:" + S) == S)
check("the bare ID, its case kept", pid(S) == S and pid(S) != S.lower())
msg, _ = raises(pid, "https://open.spotify.com/album/4f25E4EmQJ9TScV9lAAoJL")
check("an album's link: says so, and where albums go", msg and "an album" in msg and "Inbox" in msg, msg)
msg, _ = raises(pid, "spotify:track:4f25E4EmQJ9TScV9lAAoJL")
check("a song's URI: says it's a song", msg and "a song" in msg, msg)
msg, _ = raises(pid, "https://example.com/playlist/" + S)
check("another site: not a Spotify playlist link", msg and "isn't a Spotify playlist link" in msg, msg)
msg, _ = raises(pid, "https://open.spotify.com/")
check("Spotify's front page: not a playlist", msg and "isn't to a playlist" in msg, msg)
msg, _ = raises(pid, "Night Drive")
check("plain words: how to get the link", msg and "Copy link" in msg, msg)
real_unshort = atlas.spotify_unshort
atlas.spotify_unshort = lambda url: "https://open.spotify.com/playlist/%s?si=z" % S
check("a spotify.link short link is followed", pid("https://spotify.link/AbCdEf") == S)
atlas.spotify_unshort = lambda url: "https://open.spotify.com/album/4f25E4EmQJ9TScV9lAAoJL"
msg, _ = raises(pid, "https://spotify.link/AbCdEf")
check("  and what it leads to is checked like any link", msg and "an album" in msg, msg)
atlas.spotify_unshort = real_unshort
try:
    atlas.SP_OPEN.open(urllib.request.Request(atlas.SPOTIFY_WEB + "/bounce"), timeout=5)
    check("a redirect off Spotify's hosts isn't followed", False)
except urllib.error.HTTPError as e:
    check("a redirect off Spotify's hosts isn't followed", e.code == 302, e.code)

print("Reading a playlist")
SEEN.clear()
r = atlas.spotify_read(B)
songs = r["items"]
check("100 listed: 99 songs (a local file counts) and 1 left out", len(songs) == 99 and len(r["skipped"]) == 1, (len(songs), r["skipped"]))
check("  the left-out one says why", r["skipped"] == [{"title": "A Podcast Hour", "why": "a podcast episode"}], r["skipped"])
check("the playlist's real length, and how many couldn't be read", r["total"] == 150 and r["unread"] == 50 and not r["maybeMore"], r)
check("name and owner", r["name"] == "All Out 80s" and r["owner"] == "Spotify", (r["name"], r["owner"]))
check("the description without its HTML", r["description"] == "Songs for & driving", r["description"])
check("first song: title as Spotify has it, the album from the page, length in seconds",
      songs[0] == {"artist": "Duran Duran", "artists": ["Duran Duran"], "title": "Hungry Like the Wolf - 2009 Remaster",
                   "album": "Rio (Collector's Edition)", "year": "", "length": 221, "spotify": "T%021d" % 0}, songs[0])
check("a comma inside an artist's name isn't a second artist", songs[1]["artists"] == ["Tyler, The Creator", "Playboi Carti"]
      and songs[1]["artist"] == "Tyler, The Creator", songs[1])
check("albums only for the first 30 (the page lists no more)", songs[29]["album"] == "Album 29" and songs[30]["album"] == "", songs[30])
check("the local file is kept, with no Spotify id", songs[-1]["title"] == "Home Demo" and songs[-1]["spotify"] == "", songs[-1])
check("two pages asked for, nothing else", sorted(p for p, _, _ in SEEN) == sorted(["/embed/playlist/" + B, "/playlist/" + B]), SEEN)
check("  with Atlas's plain User-Agent and no cookie", all(ua == atlas.SP_UA and c is None for _, ua, c in SEEN), SEEN)
atlas.save_settings(dict(atlas.settings(), contact="someone@example.org"))
atlas.refresh_ua()
SEEN.clear()
atlas.spotify_read(S)
check("  never the contact address MusicBrainz gets", "@" in atlas.UA and all("@" not in ua for _, ua, _ in SEEN), (atlas.UA, SEEN))
r = atlas.spotify_read(S)
check("a short playlist: all of it, nothing unread", len(r["items"]) == 4 and r["total"] == 4 and r["unread"] == 0 and not r["maybeMore"], r)
msg, code = raises(atlas.spotify_read, P)
check("a private playlist: 404, and how to make it public", code == 404 and "public" in msg, (code, msg))
r = atlas.spotify_read(N)
check("no length on the page and 100 listed: says there may be more", r["maybeMore"] and r["total"] == 100 and r["unread"] == 0, r)
r = atlas.spotify_read(K)
check("an embed page Atlas can't read: the page's 30, with albums", len(r["items"]) == 30 and r["items"][2]["album"] == "Vessel"
      and r["unread"] == 0, (len(r["items"]), r["unread"]))
msg, code = raises(atlas.spotify_read, E)
check("Spotify failing: 502 and try again", code == 502 and "Try again" in msg, (code, msg))

print("Kept with the other playlists")
key = atlas.spotify_save(atlas.spotify_read(S))
v = atlas.playlists_view(key)
check("saved as spotify-<ID>, shown as a Spotify playlist", key == "spotify-" + S and v["source"] == "Spotify"
      and v["kind"] == "Spotify playlist", (key, v.get("source")))
st = {x["title"]: x["state"] for x in v["items"]}
check("each song checked against the library", st == {"Sudno": "missing", "Ode to Sleep": "have", "Hula Girl": "have", "Toska": "missing"}, st)
check("with its link and owner", v["url"] == "https://open.spotify.com/playlist/" + S and v["owner"] == "joey", v)
check("not in Navidrome yet", v["nd"] == {"on": False}, v["nd"])
lst = atlas.playlists_view()["playlists"]
check("the list has both the Apple and the Spotify one", sorted(p["source"] for p in lst) == ["Apple Music", "Spotify"], lst)
added = v["added"]
time.sleep(1.1)
atlas.spotify_save(atlas.spotify_read(S))
v2 = atlas.playlists_view(key)
check("reading it again keeps when it was added and updates when it was read", v2["added"] == added and v2["modified"] > added,
      (added, v2["modified"]))
check("  and doesn't make a second one", len([p for p in atlas.playlists_view()["playlists"] if p["id"] == key]) == 1)

print("Through the API")
srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), atlas.Handler)
threading.Thread(target=srv.serve_forever, daemon=True).start()
port = srv.server_address[1]


def call(method, path, body=None):
    c = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
    c.request(method, path, body=json.dumps(body) if body is not None else None,
              headers={"Content-Type": "application/json", "Origin": "http://127.0.0.1:%d" % port, "Host": "127.0.0.1:%d" % port})
    r = c.getresponse()
    return r.status, json.loads(r.read() or b"{}")


code, j = call("POST", "/api/playlists", {"action": "spotify", "url": "https://open.spotify.com/playlist/%s?si=abc" % B})
check("read from a link: 200 with the playlist and its counts", code == 200 and j["id"] == "spotify-" + B
      and j["playlist"]["n"] == 99 and j["playlist"]["have"] == 2 and j["playlist"]["total"] == 150
      and j["playlist"]["unread"] == 50, (code, {k: j.get("playlist", {}).get(k) for k in ("n", "have", "total", "unread")}))
check("  what was left out comes with it", j["playlist"]["skipped"] == [{"title": "A Podcast Hour", "why": "a podcast episode"}])
code, j = call("GET", "/api/playlists")
row = next(p for p in j["playlists"] if p["id"] == "spotify-" + B)
check("  the list says how many were left out, not which", row["skipped"] == 1 and "items" not in row, row)
code, j = call("POST", "/api/playlists", {"action": "spotify", "url": ""})
check("no link: 400", code == 400 and "Paste" in j["error"], (code, j))
code, j = call("POST", "/api/playlists", {"action": "spotify", "url": "https://open.spotify.com/album/4f25E4EmQJ9TScV9lAAoJL"})
check("an album's link: 400 with the reason", code == 400 and "an album" in j["error"], (code, j))
code, j = call("POST", "/api/playlists", {"action": "spotify", "url": "spotify:playlist:" + P})
check("a private one: 404 with the reason", code == 404 and "public" in j["error"], (code, j))
code, j = call("POST", "/api/playlists", {"action": "spotify", "url": E})
check("Spotify failing: 502", code == 502, (code, j))
atlas._sp_lock.acquire()
code, j = call("POST", "/api/playlists", {"action": "spotify", "url": S})
atlas._sp_lock.release()
check("one read at a time: 409", code == 409, (code, j))

print("Import")
atlas.save_wants([])
code, j = call("POST", "/api/playlists", {"action": "import", "id": "spotify-" + S})
w = atlas.load_wants()
check("the missing songs go on the wishlist", code == 200 and j["added"] == 2 and sorted(x["title"] for x in w) == ["Sudno", "Toska"], (code, j))
check("  noted as from the Spotify playlist", w[0]["note"] == "From your Spotify playlist “Night Drive”" and w[0]["album"] == "Etazhi", w[0])
hand = json.load(open(os.path.join(HOME, "nd-playlists.json")))
e = hand["playlists"][0]
check("the hand-over to Doctor: the songs in the library, as Navidrome ids, in the playlist's order",
      e["key"] == "spotify-" + S and e["songs"] == ["nd-ode", "nd-hula"] and e["name"] == "Night Drive" and e["source"] == "Spotify", e)
check("  with a time it was turned on, and a note for Navidrome", e["since"] and "open.spotify.com/playlist/" + S in e["comment"], e)
check("  the page says Doctor hasn't made it yet", j["playlist"]["nd"]["on"] and j["playlist"]["nd"].get("waiting"), j["playlist"]["nd"])
since = e["since"]
mt = os.path.getmtime(os.path.join(HOME, "nd-playlists.json"))
time.sleep(1.1)
atlas.ndpl_write()
check("nothing changed: the file isn't rewritten (Doctor isn't stirred)", os.path.getmtime(os.path.join(HOME, "nd-playlists.json")) == mt)
code, j = call("POST", "/api/playlists", {"action": "import", "id": "spotify-" + S})
check("Import again: nothing new on the wishlist, same start time", code == 200 and j["added"] == 0
      and json.load(open(os.path.join(HOME, "nd-playlists.json")))["playlists"][0]["since"] == since, j)

print("Songs that arrive later")
LIB2 = dict(LIB, t4=["Toska", "Molchat Doma", "ar5", "post-punk", "a14", None], t5=["Sudno", "Molchat Doma", "ar5", "post-punk", "a14", None])
write_match(LIB2, dict(ND, t4="nd-toska"))       # Sudno is in the library, but Navidrome hasn't seen it yet
atlas.ndpl_write()                                # what the build does at its end
e = json.load(open(os.path.join(HOME, "nd-playlists.json")))["playlists"][0]
check("after a build: a song with a Navidrome id joins, in the playlist's order", e["songs"] == ["nd-ode", "nd-hula", "nd-toska"], e["songs"])
check("  one Navidrome hasn't seen yet waits for a later build", "nd-sudno" not in e["songs"])
write_match(LIB2, dict(ND, t4="nd-toska", t5="nd-sudno"))
atlas.ndpl_write()
e = json.load(open(os.path.join(HOME, "nd-playlists.json")))["playlists"][0]
check("  and then comes in at its place", e["songs"] == ["nd-sudno", "nd-ode", "nd-hula", "nd-toska"], e["songs"])

print("What Doctor says")
done_path = os.path.join(DOCTOR, "nd-playlists.json")
json.dump({"v": 1, "playlists": {"spotify-" + S: {"since": since, "id": "pl-1", "name": "Night Drive", "count": 4, "at": "2026-12-14T22:00:00Z"}}},
          open(done_path, "w"))
nd = atlas.playlists_view("spotify-" + S)["nd"]
check("made: its Navidrome id, name and how many songs", nd.get("id") == "pl-1" and nd.get("count") == 4 and not nd.get("waiting"), nd)
json.dump({"v": 1, "playlists": {"spotify-" + S: {"since": "older", "id": "pl-1"}}}, open(done_path, "w"))
check("Doctor's record from an earlier import: still waiting", atlas.playlists_view("spotify-" + S)["nd"].get("waiting"))
json.dump({"v": 1, "off": True, "playlists": {}}, open(done_path, "w"))
check("Doctor without a Navidrome login: says so", atlas.playlists_view("spotify-" + S)["nd"].get("off"))
json.dump({"v": 1, "playlists": {"spotify-" + S: {"since": since, "id": "pl-1", "gone": "2026-12-14T23:00:00Z"}}}, open(done_path, "w"))
check("deleted in Navidrome: says so", atlas.playlists_view("spotify-" + S)["nd"].get("gone"))
code, j = call("POST", "/api/playlists", {"action": "import", "id": "spotify-" + S})
new_since = json.load(open(os.path.join(HOME, "nd-playlists.json")))["playlists"][0]["since"]
check("  Import then starts afresh (a new start time, so Doctor makes it again)", code == 200 and new_since != since, (since, new_since))

print("An Apple Music playlist imports the same way (plimport1)")
code, j = call("POST", "/api/playlists", {"action": "import", "id": "am1"})
hand = {e["key"]: e for e in json.load(open(os.path.join(HOME, "nd-playlists.json")))["playlists"]}
check("its missing song goes on the wishlist, noted as from the Apple Music playlist", code == 200 and j["added"] == 1
      and any(w["title"] == "There There" and w["note"] == "From your Apple Music playlist “Rock”" for w in atlas.load_wants()), (code, j))
check("  and it joins the hand-over beside the Spotify one, named and sourced for Doctor", "am1" in hand and "spotify-" + S in hand
      and hand["am1"]["name"] == "Rock" and hand["am1"]["source"] == "Apple Music" and hand["am1"]["songs"] == [], hand.get("am1"))
check("  its note for Navidrome has no link", hand["am1"]["comment"] == "From the Apple Music playlist. Atlas adds each song once it's in the library.",
      hand["am1"]["comment"])
check("  the page shows it as on, waiting for Doctor", j["playlist"]["nd"]["on"] and j["playlist"]["nd"].get("waiting"), j["playlist"]["nd"])
row = next(p for p in call("GET", "/api/playlists")[1]["playlists"] if p["id"] == "am1")
check("  the list knows it's in Navidrome", row["nd"]["on"], row["nd"])
code, j = call("POST", "/api/playlists", {"action": "ndoff", "id": "am1"})
check("  and stopping works for it too", code == 200 and "am1" not in {e["key"] for e in json.load(open(os.path.join(HOME, "nd-playlists.json")))["playlists"]})
atlas.wants_remove({"ids": [w["id"] for w in atlas.load_wants() if w["title"] == "There There"]})

print("Stop, and remove")
code, j = call("POST", "/api/playlists", {"action": "ndoff", "id": "spotify-" + S})
check("stop updating Navidrome: gone from the hand-over", code == 200 and json.load(open(os.path.join(HOME, "nd-playlists.json")))["playlists"] == []
      and j["playlist"]["nd"] == {"on": False}, (code, j.get("playlist", {}).get("nd")))
call("POST", "/api/playlists", {"action": "import", "id": "spotify-" + S})
code, j = call("POST", "/api/playlists", {"action": "forget", "id": "spotify-" + S})
check("remove from Atlas: off the page and out of the hand-over", code == 200 and atlas.playlists_view("spotify-" + S) is None
      and json.load(open(os.path.join(HOME, "nd-playlists.json")))["playlists"] == [], (code, j))
check("  the wishlist keeps its songs", len(atlas.load_wants()) == 2)
code, j = call("POST", "/api/playlists", {"action": "forget", "id": "am1"})
check("an Apple playlist can't be removed that way", code == 400 and atlas.playlists_view("am1") is not None, (code, j))
code, j = call("POST", "/api/playlists", {"action": "import", "id": "nope"})
check("Import of a playlist that isn't there: 400", code == 400, (code, j))
code, j = call("POST", "/api/playlists", {"action": "what"})
check("an unknown action: 400", code == 400, (code, j))
c = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
c.request("POST", "/api/playlists", body=json.dumps({"action": "spotify", "url": S}),
          headers={"Content-Type": "application/json", "Origin": "https://elsewhere.example"})
check("from another site: 403", c.getresponse().status == 403)
srv.shutdown()
spot.shutdown()

print("The build keeps Navidrome ids")
src = open(os.path.join(ROOT, "server", "atlas.py"), encoding="utf-8").read()
check("each matched track remembers its Navidrome id", 't["nd"] = ndid' in src)
m = atlas.library_match({"k1": {"title": "A", "artist": "B", "artists": [], "fam": "rock", "album": None, "mbrec": "", "plays": 0, "nd": "nd-1"},
                         "k2": {"title": "C", "artist": "D", "artists": [], "fam": "rock", "album": None, "mbrec": "", "plays": 0}}, {}, {})
check("  and match.json carries them", m["nd"] == {"k1": "nd-1"}, m["nd"])
check("  the build hands them on at its end", src.index("ndpl_write()          # imported playlists") > src.index("match = library_match("))

shutil.rmtree(TMP, ignore_errors=True)
print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)

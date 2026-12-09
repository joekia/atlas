#!/bin/sh
# English names Doctor finds by itself (2.18), with real beets and Doctor's own code, run by tools/nas-check.sh inside
# a throwaway copy of Doctor's container (no network). /plugins holds plugins/engtitles.py, /doctor holds doctor/.
# One local web server stands in for MusicBrainz and for Apple's catalogue search.
# Prints one line per check and exits 1 if any failed.
set -e
T=$(mktemp -d)
cat > $T/config.yaml <<CFG
directory: $T/lib
library: $T/lib.db
pluginpath: /plugins
plugins: []
paths:
  default: \$albumartist/(\$year) \$album%aunique{}/\$track \$title
import:
  write: yes
  copy: yes
  quiet: yes
  duplicate_action: keep
CFG
mkdir -p $T/in/A $T/in/B $T/in/C $T/in/D $T/data $T/review
# songs of different lengths (4, 8, 12... seconds): Apple's are matched by length
for n in 1 2 3 4 5; do ffmpeg -loglevel error -f lavfi -i anullsrc=r=8000:cl=mono -t $((n * 4)) $T/in/A/0$n.flac; done
for d in B C; do for n in 1 2; do ffmpeg -loglevel error -f lavfi -i anullsrc=r=8000:cl=mono -t $((n * 4)) $T/in/$d/0$n.flac; done; done
ffmpeg -loglevel error -f lavfi -i anullsrc=r=44100:cl=stereo -t 1 $T/in/D/01.flac
/venv/bin/python - "$T" <<'PY'
import sys, mutagen
T = sys.argv[1]
def tag(d, n, **kw):
    f = mutagen.File("%s/in/%s/0%d.flac" % (T, d, n))
    f.update(tracknumber=str(n), **kw)
    f.save()
A = "11111111-1111-4111-8111-111111111111"
B = "22222222-2222-4222-8222-222222222222"
for n, title in ((1, "醜"), (2, "苦難精算師"), (3, "Intro"), (4, "缸"), (5, "山")):
    tag("A", n, album="醜奴兒", albumartist="草東沒有派對", artist="草東沒有派對", title=title, date="2016",
        musicbrainz_albumid=A, musicbrainz_trackid="aaaaaaaa-0000-4000-8000-00000000000%d" % n)
for n, title in ((1, "ラブソング"), (2, "夜")):
    tag("B", n, album="ワールド", albumartist="Y", artist="Y", title=title, date="2010", musicbrainz_albumid=B)
for n, title in ((1, "Хлороформа"), (2, "Капельки")):
    tag("C", n, album="Монолит", albumartist="Z", artist="Z", title=title, date="2020")
tag("D", 1, album="Plain", albumartist="Q", artist="Q", title="Latin Song", date="2001")
PY
BEETSDIR=$T /venv/bin/beet -c $T/config.yaml import -A $T/in/A $T/in/B $T/in/C $T/in/D >/dev/null 2>&1
BEETSDIR=$T DOCTOR_DATA=$T/data DOCTOR_REVIEW=$T/review DOCTOR_INBOX_TRASH=$T/inbox-trash DOCTOR_INTAKE=$T/intake \
DOCTOR_QUARANTINE=$T/quarantine DOCTOR_SLSKD_DONE=$T/complete DOCTOR_PY=/venv/bin/python ND_USER= \
DOCTOR_ATLAS_URL=http://127.0.0.1:9 ENGTITLES_APPLE_GAP=0 /venv/bin/python - "$T" <<'PY'
import http.server, importlib.util, json, os, sys, threading, urllib.parse
T = sys.argv[1]
A = "11111111-1111-4111-8111-111111111111"
B = "22222222-2222-4222-8222-222222222222"
rec = lambda n, title, aliases=(): {"position": n, "title": title, "recording": {"id": "aaaaaaaa-0000-4000-8000-00000000000%d" % n, "aliases": list(aliases)}}
REL = {
    A: {"id": A, "title": "醜奴兒", "text-representation": {"script": "Hant", "language": "zho"}, "relations": [],
        "release-group": {"id": "rg-a", "aliases": [{"name": "Chou Nu Er", "locale": None, "type": "Search hint"},
                                                   {"name": "The Servile (deluxe)", "locale": None}, {"name": "The Servile", "locale": "en", "primary": True},
                                                   {"name": "Der Diener", "locale": "de"}]},
        "media": [{"position": 1, "tracks": [rec(1, "醜", [{"name": "Grisly Me", "locale": "en"}]), rec(2, "苦難精算師"),
                                             rec(3, "Intro", [{"name": "Opening", "locale": "en"}]), rec(4, "缸", [{"name": "かめ", "locale": "ja"}]), rec(5, "山")]}]},
    B: {"id": B, "title": "ワールド", "text-representation": {"script": "Jpan", "language": "jpn"}, "relations": [],
        "release-group": {"id": "rg-b", "aliases": []}, "media": [{"position": 1, "tracks": [rec(1, "ラブソング"), rec(2, "夜")]}]},
}
song = lambda n, name, secs: {"wrapperType": "track", "kind": "song", "discNumber": 1, "trackNumber": n, "trackName": name, "trackTimeMillis": int(secs * 1000)}
# Apple has two albums called 醜奴兒: somebody else's with five songs (asked first, its songs are other lengths), and
# the right one as an EP without the first song, so every song there is one place earlier than in the library.
APPLE = {"search": {"草東沒有派對 醜奴兒": [{"collectionId": 1, "collectionName": "Other Album", "trackCount": 5},
                                         {"collectionId": 77, "collectionName": "醜奴兒 - EP", "trackCount": 3},
                                         {"collectionId": 76, "collectionName": "醜奴兒", "trackCount": 5}],
                    "Z Монолит": [{"collectionId": 5, "collectionName": "Монолит 2", "trackCount": 2},
                                  {"collectionId": 6, "collectionName": "Монолит", "trackCount": 2}]},
         "lookup": {"76": [{"wrapperType": "collection", "collectionId": 76, "collectionName": "醜奴兒"}]
                          + [song(n, "Somebody Else %d" % n, 100 + n * 30) for n in (1, 2, 3, 4, 5)],
                    "77": [{"wrapperType": "collection", "collectionId": 77, "collectionName": "醜奴兒 - EP"},
                           song(1, "Wimpish", 8.4), song(2, "Intro", 12), song(3, "Pool", 15.1)],
                    "6": [{"wrapperType": "collection", "collectionId": 6, "collectionName": "Монолит"},
                          song(1, "Wrong One", 200), song(2, "Wrong Two", 300)]}}
asked = []
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        asked.append(urllib.parse.unquote(self.path))
        u = urllib.parse.urlsplit(self.path)
        q = urllib.parse.parse_qs(u.query)
        body, code = None, 200
        if u.path.startswith("/ws/2/release/"):
            body = REL.get(u.path.rsplit("/", 1)[-1])
            code = 200 if body else 404
        elif u.path == "/search":
            term = q.get("term", [""])[0]
            code = 500 if term.startswith("Y ") else 200
            body = {"results": APPLE["search"].get(term, [])}
        elif u.path == "/lookup":
            body = {"results": APPLE["lookup"].get(q.get("id", [""])[0], [])}
        raw = json.dumps(body or {"error": "Not Found"}).encode()
        self.send_response(code if body is not None else 404)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(raw)
    def log_message(self, *a):
        pass
srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H)
threading.Thread(target=srv.serve_forever, daemon=True).start()
os.environ["ENGTITLES_MB_URL"] = "http://127.0.0.1:%d/ws/2" % srv.server_address[1]
os.environ["ENGTITLES_APPLE_URL"] = "http://127.0.0.1:%d" % srv.server_address[1]

sys.path.insert(0, "/doctor")
spec = importlib.util.spec_from_file_location("library_doctor", "/doctor/library_doctor.py")
ld = importlib.util.module_from_spec(spec)
sys.modules["__main__"] = ld          # the inbox and intake reach Doctor through __main__
spec.loader.exec_module(ld)
import mutagen
bad = 0
def check(name, ok, detail=""):
    global bad
    bad += not ok
    print("  %s %s%s" % ("ok  " if ok else "FAIL", name, "" if ok else "  " + str(detail)))
def album(name):
    return next(a for a in ld.LIB.albums() if a.album == name)
def tracks(a):
    return sorted(a.items(), key=lambda i: i.track)
def stored():
    return json.load(open(os.path.join(T, "data", "english.json")))["albums"]
def rows():
    return {x["album"]: x for x in ld.api_english(ld.report(True), lambda aid: aid)["albums"]}

spec = importlib.util.spec_from_file_location("eng_check", "/plugins/engtitles.py")
eng = importlib.util.module_from_spec(spec)
spec.loader.exec_module(eng)
check("a reading is made for Cyrillic, Greek and Korean, and for nothing else",
      [eng.reading(x) for x in ("кино", "Ελληνικά", "안녕", "万能青年旅店", "祝おう", "D ☰ ☰ P $ P Λ C E", "Plain", "")]
      == ["kino", "Ellenika", "annyeong", None, None, None, None, None], [eng.reading(x) for x in ("кино", "Ελληνικά", "안녕", "万能青年旅店", "祝おう", "D ☰ ☰ P $ P Λ C E", "Plain", "")])
check("songs line up by length: an intro the other side lacks moves every pair by one, a stranger's album gives no pairs",
      eng.line_up([26, 120, 70, 96, 101], [120, 70, 96, 101]) == [(1, 0), (2, 1), (3, 2), (4, 3)]
      and eng.line_up([4, 8, 12], [130, 160, 190]) == [] and eng.line_up([0, 0], [0, 0]) == [], eng.line_up([26, 120, 70, 96, 101], [120, 70, 96, 101]))
a, b, c, d = album("醜奴兒"), album("ワールド"), album("Монолит"), album("Plain")
ai, bi, ci = tracks(a), tracks(b), tracks(c)
need = ld.inbox.helper(["english-find"], 120)
check("what lacks a name: the three foreign albums, each with its foreign songs", need.get("need") == {
    str(a.id): [True, [ai[0].id, ai[1].id, ai[3].id, ai[4].id]], str(b.id): [True, [bi[0].id, bi[1].id]], str(c.id): [True, [ci[0].id, ci[1].id]]}, need)
check("finding that out asks nothing of the internet", asked == [], asked)

ld.run_english()
st = stored()
A_ = st.get(str(a.id), {})
check("the album's name: MusicBrainz's English alias, not a search hint or another language's",
      A_.get("album") == ["The Servile", "musicbrainz"], A_)
check("a song with an English alias on MusicBrainz gets that, ahead of Apple's", A_.get("tracks", {}).get(str(ai[0].id)) == ["Grisly Me", "musicbrainz"], A_)
check("songs MusicBrainz has no name for get Apple's, matched by length: its EP lacks the first song and still lines up",
      A_.get("tracks", {}).get(str(ai[1].id)) == ["Wimpish", "apple"] and A_.get("tracks", {}).get(str(ai[3].id)) == ["Pool", "apple"], A_)
check("the album of the same name whose songs are other lengths was looked at and passed over",
      any(p.startswith("/lookup") and "id=76" in p for p in asked) and not any("Somebody Else" in str(v) for v in A_.get("tracks", {}).values()), asked)
check("a song with a Latin title is left alone", str(ai[2].id) not in A_.get("tracks", {}), A_)
check("a Chinese title nobody has a name for gets none: no reading is made up for it", str(ai[4].id) not in A_.get("tracks", {}), A_)
C_ = st.get(str(c.id), {})
check("Apple's album of the same name doesn't line up, and there is no MusicBrainz ID: readings of the Cyrillic",
      C_.get("album") == ["Monolit", "reading"] and C_.get("tracks") == {str(ci[0].id): ["Khloroforma", "reading"], str(ci[1].id): ["Kapel'ki", "reading"]}, C_)
B_ = st.get(str(b.id), {})
check("Japanese gets no reading either, and a source that failed is remembered",
      B_.get("album") is None and B_.get("tracks") == {} and B_.get("failed") == ["apple"], B_)
check("the album with nothing foreign was never looked up", str(d.id) not in st and not any("Plain" in p for p in asked), st.keys())
terms = sorted(urllib.parse.parse_qs(urllib.parse.urlsplit(p).query).get("term", [""])[0] for p in asked if p.startswith("/search"))
check("Apple was asked for artist and album and nothing else", terms == ["Y ワールド", "Z Монолит", "草東沒有派對 醜奴兒"]
      and all(set(urllib.parse.parse_qs(urllib.parse.urlsplit(p).query)) <= {"term", "entity", "country", "limit", "id"} for p in asked if not p.startswith("/ws/")), asked)
check("nothing was written: beets and the files have no English names", all(not (x.get("albumversion") or "") for x in (a, b, c))
      and all(not (i.subtitle or "") and "albumversion" not in mutagen.File(os.fsdecode(i.path)) for i in ai + bi + ci))
r = rows()
check("Atlas is shown the two albums with something to offer, songs by their Atlas key", sorted(r) == sorted([a.id, c.id])
      and r[a.id]["name"] == ["The Servile", "musicbrainz"] and r[a.id]["tracks"]["t%d" % ai[1].id] == ["Wimpish", "apple"], r)
try:
    en = ld.api_state().get("english")
    check("and it is part of Doctor's state", sorted(x["album"] for x in en["albums"]) == sorted([a.id, c.id]) and en["running"] is False and en["run"] > 0, en)
except Exception as e:
    check("and it is part of Doctor's state", False, repr(e))

asked.clear()
ld.run_english()
check("the next night: only the album whose source failed is asked about again",
      [urllib.parse.parse_qs(urllib.parse.urlsplit(p).query)["term"][0] for p in asked if p.startswith("/search")] == ["Y ワールド"], asked)

msg = ld.do_action({"op": "ignore", "key": "english:%d" % c.id})
check("Skip in Atlas: the album's suggestions are gone", sorted(rows()) == [a.id], (msg, rows()))
asked.clear()
ld.run_english(True)
check("looking again on request asks about every album but the skipped one",
      sorted(urllib.parse.parse_qs(urllib.parse.urlsplit(p).query)["term"][0] for p in asked if p.startswith("/search")) == ["Y ワールド", "草東沒有派對 醜奴兒"], asked)
ld.do_action({"op": "unignore", "_multi": {"keys": ["english:%d" % c.id]}})
check("Undo brings them back", sorted(rows()) == sorted([a.id, c.id]), rows())

# accepting: Atlas saves through album_english; an album with every name set drops out on the next look
msg, after = ld.album_english(a.id, "The Servile", {str(ai[0].id): "Grisly Me", str(ai[1].id): "Wimpish", str(ai[3].id): "Pool", str(ai[4].id): "Mountain"})
check("accepting saves through the usual editor", msg.startswith("English names saved.") and album("醜奴兒").get("albumversion") == "The Servile", msg)
ld.run_english()
check("an album with all its names is forgotten", str(a.id) not in stored() and sorted(rows()) == [c.id], stored().keys())
# what an older Doctor found another way is not shown, and everything is looked up again
old = json.load(open(os.path.join(T, "data", "english.json")))
old["v"] = ld.ENGLISH_V - 1
old["albums"][str(c.id)]["tracks"][str(ci[0].id)] = ["Found The Old Way", "reading"]
json.dump(old, open(os.path.join(T, "data", "english.json"), "w"))
check("names found the way an older Doctor looked are not shown", rows() == {}, rows())
ld.do_action({"op": "unignore", "_multi": {"keys": ["english:%d" % c.id]}})
ld.run_english()
check("and the next look starts over", stored()[str(c.id)]["tracks"][str(ci[0].id)] == ["Khloroforma", "reading"], stored())
msg = ld.do_action({"op": "english_find"})
check("Atlas can ask for a look now", msg.startswith("Looking for English names"), msg)
srv.shutdown()
sys.exit(1 if bad else 0)
PY

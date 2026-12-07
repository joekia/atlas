#!/bin/sh
# English names next to foreign titles, with real beets and Doctor's own code, run by tools/nas-check.sh inside a
# throwaway copy of Doctor's container (no network). /plugins holds plugins/engtitles.py, /doctor holds doctor/.
# A stand-in for MusicBrainz (a local web server) answers the plugin's two questions: which pseudo-releases a release
# has, and what one of them calls the songs.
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
printf 'plugins: [engtitles]\n' > $T/plug.yaml
mkdir -p $T/in/A $T/in/B $T/in/C $T/data $T/review
for n in 1 2 3; do ffmpeg -loglevel error -f lavfi -i anullsrc=r=44100:cl=stereo -t 1 $T/in/A/0$n.flac; done
for n in 1 2; do ffmpeg -loglevel error -f lavfi -i anullsrc=r=44100:cl=stereo -t 1 $T/in/B/0$n.flac; done
ffmpeg -loglevel error -f lavfi -i anullsrc=r=44100:cl=stereo -t 1 -c:a libmp3lame -q:a 9 $T/in/C/01.mp3
ffmpeg -loglevel error -f lavfi -i anullsrc=r=44100:cl=stereo -t 1 -c:a aac -b:a 64k $T/in/C/02.m4a
/venv/bin/python - "$T" <<'PY'
import sys, mutagen
T = sys.argv[1]
A = "11111111-1111-4111-8111-111111111111"
B = "22222222-2222-4222-8222-222222222222"
for n, title in ((1, "醜"), (2, "苦難精算師"), (3, "Intro")):
    f = mutagen.File("%s/in/A/0%d.flac" % (T, n))
    f.update(album="醜奴兒", albumartist="草東沒有派對", artist="草東沒有派對", title=title, tracknumber=str(n), date="2016",
             musicbrainz_albumid=A, musicbrainz_trackid="aaaaaaaa-0000-4000-8000-00000000000%d" % n)
    f.save()
for n, title in ((1, "ラブソング"), (2, "夜")):
    f = mutagen.File("%s/in/B/0%d.flac" % (T, n))
    f.update(album="ワールド", albumartist="Y", artist="Y", title=title, tracknumber=str(n), date="2010", musicbrainz_albumid=B)
    f.save()
f = mutagen.File("%s/in/C/01.mp3" % T, easy=True)
f.add_tags() if f.tags is None else None
f.update(album="Монолит", albumartist="Z", artist="Z", title="Хлороформа", tracknumber="1", date="2020")
f.save()
f = mutagen.File("%s/in/C/02.m4a" % T, easy=True)
f.update(album="Монолит", albumartist="Z", artist="Z", title="Капельки", tracknumber="2", date="2020")
f.save()
PY
BEETSDIR=$T /venv/bin/beet -c $T/config.yaml import -A $T/in/A $T/in/C >/dev/null 2>&1
BEETSDIR=$T DOCTOR_DATA=$T/data DOCTOR_REVIEW=$T/review DOCTOR_INBOX_TRASH=$T/inbox-trash DOCTOR_INTAKE=$T/intake \
DOCTOR_QUARANTINE=$T/quarantine DOCTOR_SLSKD_DONE=$T/complete DOCTOR_PY=/venv/bin/python ND_USER= \
DOCTOR_ATLAS_URL=http://127.0.0.1:9 /venv/bin/python - "$T" <<'PY'
import http.server, importlib.util, json, os, subprocess, sys, threading
T = sys.argv[1]
A = "11111111-1111-4111-8111-111111111111"
B = "22222222-2222-4222-8222-222222222222"
REL = {
    A: {"id": A, "title": "醜奴兒", "text-representation": {"script": "Hant", "language": "zho"}, "relations": [
        {"type": "transl-tracklisting", "direction": "forward", "release": {"id": "p-romaji", "text-representation": {"script": "Latn", "language": "jpn"}}},
        {"type": "transl-tracklisting", "direction": "forward", "release": {"id": "p-en", "text-representation": {"script": None, "language": None}}},
        {"type": "other", "direction": "forward", "release": {"id": "p-other"}}]},
    "p-en": {"id": "p-en", "title": "The Servile", "status": "Pseudo-Release", "text-representation": {"script": None, "language": None},
             "media": [{"position": 1, "tracks": [
                 {"position": 1, "title": "Grisly Me", "recording": {"id": "aaaaaaaa-0000-4000-8000-000000000001"}},
                 {"position": 2, "title": "Wimpish", "recording": {"id": "aaaaaaaa-0000-4000-8000-000000000002"}},
                 {"position": 3, "title": "Intro", "recording": {"id": "aaaaaaaa-0000-4000-8000-000000000003"}}]}]},
    B: {"id": B, "title": "ワールド", "relations": [
        {"type": "transl-tracklisting", "direction": "forward", "release": {"id": "p-b", "text-representation": {"script": "Latn", "language": "eng"}}}]},
    "p-b": {"id": "p-b", "title": "World", "text-representation": {"script": "Latn", "language": "eng"},
            "media": [{"position": 1, "tracks": [{"position": 1, "title": "Love Song"}, {"position": 2, "title": "Night"}]}]},
}
asked = []
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        asked.append(self.path)
        rid = self.path.split("?")[0].rsplit("/", 1)[-1]
        body = json.dumps(REL[rid]).encode() if rid in REL else b'{"error": "Not Found"}'
        self.send_response(200 if rid in REL else 404)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(body)
    def log_message(self, *a):
        pass
srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H)
threading.Thread(target=srv.serve_forever, daemon=True).start()
os.environ["ENGTITLES_MB_URL"] = "http://127.0.0.1:%d/ws/2" % srv.server_address[1]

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
def beet(*args):
    env = dict(os.environ, BEETSDIR=T)
    r = subprocess.run(["/venv/bin/beet", "-c", T + "/config.yaml", "-c", T + "/plug.yaml"] + list(args),
                       env=env, capture_output=True, text=True)
    return r.stdout + r.stderr
def album(name):
    return next(a for a in ld.LIB.albums() if a.album == name)
def raw(path):
    return mutagen.File(os.fsdecode(path))
def paths(a):
    return sorted(os.fsdecode(i.path) for i in a.items())

a = album("醜奴兒")
before_paths = paths(a)
out = beet("engtitles", "-p", "album:醜奴兒")
check("preview: names the pseudo-release and the new names", "pseudo-release p-en" in out and "album: 醜奴兒 (The Servile)" in out
      and "醜 (Grisly Me)" in out and "苦難精算師 (Wimpish)" in out, out)
check("preview: a Latin title gets nothing", "Intro (Intro)" not in out, out)
check("preview: the romaji pseudo-release isn't even fetched", not any("p-romaji" in p for p in asked), asked)
check("preview: nothing written", all("albumversion" not in raw(p) and "subtitle" not in raw(p) for p in paths(a)))
out = beet("engtitles", "album:醜奴兒")
a = album("醜奴兒")
items = sorted(a.items(), key=lambda i: i.track)
check("apply: beets has the album's English name", a.get("albumversion") == "The Servile", a.get("albumversion"))
check("apply: and the songs'", [i.subtitle for i in items] == ["Grisly Me", "Wimpish", ""], [i.subtitle for i in items])
check("apply: the real titles stay", a.album == "醜奴兒" and [i.title for i in items] == ["醜", "苦難精算師", "Intro"])
# (beets writes every field it knows, so a song without an English name has an empty SUBTITLE, like all the others)
check("apply: FLAC tags ALBUMVERSION and SUBTITLE", [(raw(i.path).get("albumversion"), raw(i.path).get("subtitle") or [""]) for i in items]
      == [(["The Servile"], ["Grisly Me"]), (["The Servile"], ["Wimpish"]), (["The Servile"], [""])],
      [(raw(i.path).get("albumversion"), raw(i.path).get("subtitle")) for i in items])
check("apply: no file moved", paths(a) == before_paths, paths(a))
out = beet("engtitles", "-p", "album:醜奴兒")
check("again: names already set are left alone", "0 album(s)" in out, out)

# a name typed in Atlas wins over MusicBrainz unless forced
ld.album_english(a.id, None, {str(items[0].id): "Ugly Me"})
out = beet("engtitles", "-p", "album:醜奴兒")
check("a name typed in Atlas stays", "0 album(s)" in out, out)
out = beet("engtitles", "-p", "-f", "album:醜奴兒")
check("-f offers MusicBrainz's name instead", "醜 (Grisly Me)" in out, out)

# on import: an as-is import (beets writes no tags then) still gets the names into the files
asked.clear()
subprocess.run(["/venv/bin/beet", "-c", T + "/config.yaml", "-c", T + "/plug.yaml", "import", "-A", T + "/in/B"],
               env=dict(os.environ, BEETSDIR=T), capture_output=True, text=True)
b = album("ワールド")
bi = sorted(b.items(), key=lambda i: i.track)
check("import: English names from MusicBrainz", b.get("albumversion") == "World" and [i.subtitle for i in bi] == ["Love Song", "Night"],
      (b.get("albumversion"), [i.subtitle for i in bi], asked))
check("import: in the files' tags too", [(raw(i.path).get("albumversion"), raw(i.path).get("subtitle")) for i in bi]
      == [(["World"], ["Love Song"]), (["World"], ["Night"])], [(raw(i.path).get("albumversion"), raw(i.path).get("subtitle")) for i in bi])

# Atlas's editor (Doctor's album_english) with beets' config not listing the plugin: it loads it from the pluginpath
c = album("Монолит")
ci = sorted(c.items(), key=lambda i: i.track)
cp = paths(c)
msg, after = ld.album_english(c.id, "  Monolith\n", {str(ci[0].id): "Chloroform", "t%d" % ci[1].id: "Droplets"})
c = album("Монолит")
ci = sorted(c.items(), key=lambda i: i.track)
check("editor: Doctor says so", msg.startswith("English names saved."), msg)
check("editor: Atlas gets the names back", after == {"english": "Monolith", "tracks": {"t%d" % ci[0].id: "Chloroform", "t%d" % ci[1].id: "Droplets"}}, after)
check("editor: beets has them", c.get("albumversion") == "Monolith" and [i.subtitle for i in ci] == ["Chloroform", "Droplets"])
m3, m4 = raw(ci[0].path), raw(ci[1].path)
check("editor: MP3 tags TXXX:ALBUMVERSION and TIT3", str(m3.tags.get("TXXX:ALBUMVERSION")) == "Monolith" and str(m3.tags.get("TIT3")) == "Chloroform",
      (m3.tags.get("TXXX:ALBUMVERSION"), m3.tags.get("TIT3")))
ff = lambda m, k: [bytes(v).decode() for v in m.tags.get("----:com.apple.iTunes:" + k, [])]
check("editor: M4A tags ALBUMVERSION and SUBTITLE", ff(m4, "ALBUMVERSION") == ["Monolith"] and ff(m4, "SUBTITLE") == ["Droplets"],
      (ff(m4, "ALBUMVERSION"), ff(m4, "SUBTITLE")))
check("editor: nothing moved, the title stays", paths(c) == cp and c.album == "Монолит")
msg, after = ld.album_english(c.id, "Monolith", {str(ci[0].id): "Chloroform"})
check("editor: same names again: nothing to change", msg == "Nothing to change.", msg)
msg = ld.do_action({"op": "album_english", "aid": str(c.id), "english": "", "tracks": {str(ci[1].id): ""}})
c = album("Монолит")
ci = sorted(c.items(), key=lambda i: i.track)
m3, m4 = raw(ci[0].path), raw(ci[1].path)
check("editor: an emptied album name is gone from beets, not left empty", "albumversion" not in c and all("albumversion" not in i for i in ci), dict(c))
check("editor: emptied names come off", (c.get("albumversion") or "") == "" and ci[1].subtitle == "" and ci[0].subtitle == "Chloroform", (msg, c.get("albumversion"), ci[1].subtitle))
check("editor: and out of the files", m3.tags.get("TXXX:ALBUMVERSION") is None and ff(m4, "ALBUMVERSION") == [] and ff(m4, "SUBTITLE") == []
      and str(m3.tags.get("TIT3")) == "Chloroform", (m3.tags.get("TXXX:ALBUMVERSION"), ff(m4, "ALBUMVERSION"), ff(m4, "SUBTITLE")))
check("editor: a song from another album is refused", ld.album_english(c.id, None, {str(items[0].id): "x"})[0].startswith("Couldn't save the English names: Song"))
check("editor: an album that's gone: a plain answer", ld.album_english(99999, "x")[0] == "That album isn't in beets any more.")
check("editor: refusals count as refused in Atlas", ld.album_english(c.id, None, {"x9": "y"})[0].startswith(ld.API_REFUSED))
msg, _ = ld.album_english(c.id, "-x  =y", None)
check("editor: a name that starts with a dash is a name", album("Монолит").get("albumversion") == "-x =y", msg)
srv.shutdown()
sys.exit(1 if bad else 0)
PY

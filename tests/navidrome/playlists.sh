#!/bin/bash
# doctor_playlists.py against a real Navidrome (spotplay1): a throwaway Navidrome (the image the NAS runs) on a
# Docker network with no way out, four silent test songs made with ffmpeg, and Doctor's passes run from Doctor's own
# image. Checks what the fake in tests/test_doctor_playlists.py assumes: createPlaylist answers with the new id,
# createPlaylist with a playlistId replaces the songs, a deleted playlist is error 70, and a long list of song ids
# goes through as a form, and that a cover goes on with library_doctor.py's own calls (plcovers2). Removes the container, the network and its folder at the end.
#
#   sudo bash tests/navidrome/playlists.sh
set -u
REPO="$(cd "$(dirname "$0")/../.." && pwd)"
ND_IMAGE=${ND_IMAGE:-deluan/navidrome:latest}
DOC_IMAGE=${DOC_IMAGE:-metasauce/beets-flask:latest}
NET=ndplaytest-$$
C=ndplaytest-$$
T="$(mktemp -d "${TMPDIR:-/tmp}/ndplaytest.XXXXXX")"
cleanup() { docker rm -f "$C" >/dev/null 2>&1; docker network rm "$NET" >/dev/null 2>&1; rm -rf "$T"; }
trap cleanup EXIT
mkdir -p "$T/music/Test Artist/Test Album" "$T/data"
chmod -R 777 "$T"

i=0
for t in "Alpha" "Bravo" "Charlie" "Delta"; do
  i=$((i + 1))
  docker run --rm --network none --entrypoint ffmpeg -v "$T/music:/out" "$DOC_IMAGE" -loglevel error -f lavfi \
    -i anullsrc=r=22050:cl=mono -t 1 -metadata title="$t" -metadata artist="Test Artist" -metadata album="Test Album" \
    -metadata track="$i" "/out/Test Artist/Test Album/0$i $t.mp3" || { echo "FAIL: couldn't make the test songs"; exit 1; }
done

mkdir -p "$T/covers"; chmod 777 "$T/covers"          # Navidrome refuses a file that is no real picture
docker run --rm --network none --entrypoint ffmpeg -v "$T/covers:/out" "$DOC_IMAGE" -loglevel error -f lavfi -i testsrc=s=400x400 \
  -frames:v 1 /out/spotify-X.jpg -f lavfi -i testsrc2=s=300x300 -map 1 -frames:v 1 /out/his.jpg || { echo "FAIL: couldn't make the covers"; exit 1; }

docker network create --internal "$NET" >/dev/null || { echo "FAIL: no network"; exit 1; }
docker run -d --name "$C" --network "$NET" -e ND_DEVAUTOCREATEADMINPASSWORD=testpass -e ND_LOGLEVEL=error \
  -v "$T/music:/music:ro" -v "$T/data:/data" "$ND_IMAGE" >/dev/null || { echo "FAIL: Navidrome didn't start"; exit 1; }

docker run -i --rm --network "$NET" --entrypoint /venv/bin/python -v "$REPO/doctor:/doctor:ro" -v "$T/covers:/covers:ro" "$DOC_IMAGE" - "$C" <<'PY'
import hashlib, importlib.util, json, secrets, sys, time, urllib.parse, urllib.request
spec = importlib.util.spec_from_file_location("doctor_playlists", "/doctor/doctor_playlists.py")
dp = importlib.util.module_from_spec(spec); spec.loader.exec_module(dp)
URL = "http://%s:4533" % sys.argv[1]
PASSED, FAILED = [], []
def check(name, cond, detail=""):
    (PASSED if cond else FAILED).append(name)
    print("  %s %s%s" % ("ok  " if cond else "FAIL", name, "" if cond else "  " + str(detail)), flush=True)

def call(method, params):     # what library_doctor.subsonic_form does
    salt = secrets.token_hex(6)
    body = urllib.parse.urlencode(dict(u="admin", t=hashlib.md5(("testpass" + salt).encode()).hexdigest(), s=salt,
                                       v="1.16.1", c="library-doctor", f="json", **params), doseq=True).encode()
    req = urllib.request.Request(URL + "/rest/" + method, data=body, method="POST",
                                 headers={"Content-Type": "application/x-www-form-urlencoded"})
    with urllib.request.urlopen(req, timeout=30) as r:
        return json.load(r)["subsonic-response"]

for _ in range(90):
    try:
        if call("ping", {}).get("status") == "ok":
            songs = (call("search3", {"query": "", "songCount": 10}).get("searchResult3") or {}).get("song") or []
            if len(songs) == 4 and not call("getScanStatus", {})["scanStatus"]["scanning"]:
                break
    except Exception:
        pass
    time.sleep(2)
else:
    print("FAIL: Navidrome never had the four songs"); sys.exit(1)
ids = {s["title"]: s["id"] for s in songs}
A, B, Cc, D = ids["Alpha"], ids["Bravo"], ids["Charlie"], ids["Delta"]
print("Navidrome", call("ping", {}).get("serverVersion", "?"), "with 4 test songs")

def songs_in(pid):
    return [e["id"] for e in call("getPlaylist", {"id": pid})["playlist"].get("entry") or []]

call("createPlaylist", {"name": "Night Drive"})          # one by that name already there
W = lambda since, s: {"v": 1, "playlists": [{"key": "spotify-X", "name": "Night Drive", "source": "Spotify", "since": since,
                                             "comment": "From the Spotify playlist. Atlas adds each song once it's in the library.", "songs": s}]}
done = dp.sync(call, W("s1", [B, A]), {})
st = done["playlists"]["spotify-X"]
pl = call("getPlaylist", {"id": st.get("id", "")}).get("playlist") or {}
check("made, with the new id from createPlaylist", st.get("id") and not st.get("error"), st)
check("  songs in Atlas's order", songs_in(st["id"]) == [B, A], songs_in(st["id"]))
check("  the name taken: (Spotify) added", pl.get("name") == "Night Drive (Spotify)", pl.get("name"))
check("  the comment set", (pl.get("comment") or "").startswith("From the Spotify playlist"), pl.get("comment"))
done = dp.sync(call, W("s1", [Cc, B, A]), done)
check("createPlaylist with the playlistId replaces the songs (order follows Atlas)", songs_in(st["id"]) == [Cc, B, A], songs_in(st["id"]))
call("updatePlaylist", {"playlistId": st["id"], "songIndexToRemove": 1})      # Joey takes Bravo out
done = dp.sync(call, W("s1", [Cc, B, A, D]), done)
check("changed by hand: the new song at the end, the one taken out stays out", songs_in(st["id"]) == [Cc, A, D], songs_in(st["id"]))
check("  marked as changed", done["playlists"]["spotify-X"].get("edited"))

TOKEN = json.load(urllib.request.urlopen(urllib.request.Request(URL + "/auth/login", data=json.dumps({"username": "admin", "password": "testpass"}).encode(),
                                                                headers={"Content-Type": "application/json"}), timeout=20))["token"]
def api(method, path, body=None):     # what library_doctor.nd_api does
    req = urllib.request.Request(URL + path, method=method, data=None if body is None else json.dumps(body).encode(),
                                 headers={"X-ND-Authorization": "Bearer " + TOKEN, "Accept": "application/json", "Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=30) as r:
        raw = r.read()
    return json.loads(raw) if raw.strip() else None
tracks = lambda p: [(int(r["id"]), str(r["mediaFileId"])) for r in api("GET", "/api/playlist/%s/tracks" % p) or []]
move = lambda p, place, before: api("PUT", "/api/playlist/%s/tracks/%d" % (p, place), {"insert_before": str(before)})
mine = dp.sync(call, W("s5", [A, D]), {})
pid3 = mine["playlists"]["spotify-X"]["id"]
call("createPlaylist", {"playlistId": pid3, "songId": [D, A]})                # Joey turns it round
mine = dp.sync(call, W("s5", [A, B, Cc, D]), mine, None, tracks, move)
check("changed by hand: new songs go behind the one they follow (plgap1)", songs_in(pid3) == [D, A, B, Cc], songs_in(pid3))
call("createPlaylist", {"playlistId": pid3, "songId": [D, Cc, B]})
mine["playlists"]["spotify-X"]["sent"] = [B, Cc, D]
mine = dp.sync(call, W("s5", [Cc, A, B, D]), mine, None, tracks, move)
check("  in the middle too, moved by Navidrome's own API", songs_in(pid3) == [D, Cc, A, B], songs_in(pid3))

# The cover (plcovers2), with the very functions library_doctor.py has: the whole file wants a library to start.
import ast, urllib.error
from urllib.parse import quote
src = open("/doctor/library_doctor.py", encoding="utf-8").read()
ld = {"json": json, "secrets": secrets, "urllib": urllib, "quote": quote, "ND_URL": URL, "ND_USER": "admin", "ND_PASS": "testpass", "_nd": {"token": None}}
for f in ast.parse(src).body:
    if isinstance(f, ast.FunctionDef) and f.name in ("nd_token", "nd_api", "nd_pictured", "nd_picture"):
        exec(ast.get_source_segment(src, f), ld)
covers = "/covers"
jpeg, his = (open("/covers/%s.jpg" % n, "rb").read() for n in ("spotify-X", "his"))
art = lambda p: urllib.request.urlopen(URL + "/rest/getCoverArt?" + urllib.parse.urlencode(dict(u="admin", p="testpass", v="1.16.1", c="t", f="json", id="pl-" + p)), timeout=30).read()
kept = lambda p: {k: v for k, v in call("getPlaylist", {"id": p})["playlist"].items() if k != "changed"}
was, turn = kept(pid3), call("getPlaylist", {"id": pid3})["playlist"]["changed"]
passed = lambda d: dp.sync(call, W("s5", [Cc, A, B, D]), d, None, tracks, move, covers, ld["nd_pictured"], ld["nd_picture"])
mine = passed(mine)
check("the cover goes on, byte for byte (plcovers2)", art(pid3) == jpeg and mine["playlists"]["spotify-X"].get("coverBy") == "atlas", mine["playlists"]["spotify-X"].get("coverError"))
check("  songs, order, name and comment stay", kept(pid3) == was, (kept(pid3), was))
check("  its changed time moves, so the desktop app fetches the new one", call("getPlaylist", {"id": pid3})["playlist"]["changed"] != turn)
api("DELETE", "/api/playlist/%s/image" % pid3)
mine = passed(mine)
check("  taken off: Navidrome says so, and it isn't put back", not ld["nd_pictured"](pid3))
ld["nd_picture"](pid3, his)
mine["playlists"]["spotify-X"].pop("cover")
mine = passed(mine)
check("  one that is there is left alone", art(pid3) == his and mine["playlists"]["spotify-X"]["coverBy"] == "own")
big = [A, B, Cc, D] * 60
other = dp.sync(call, W("s9", big[:1]), {})
pid2 = other["playlists"]["spotify-X"]["id"]
call("createPlaylist", {"playlistId": pid2, "songId": big})
check("240 song ids in one call go through as a form", len(songs_in(pid2)) == 240, len(songs_in(pid2)))
call("deletePlaylist", {"id": st["id"]})
r = call("getPlaylist", {"id": st["id"]})
check("a deleted playlist is error 70", r.get("status") == "failed" and (r.get("error") or {}).get("code") == 70, r)
done = dp.sync(call, W("s1", [Cc, B, A, D]), done)
check("  so Doctor marks it gone and doesn't make it again", done["playlists"]["spotify-X"].get("gone")
      and not any(p["name"].startswith("Night Drive (Spotify)") and p["id"] not in (pid2, pid3) for p in call("getPlaylists", {})["playlists"]["playlist"]))
print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)
PY

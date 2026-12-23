#!/bin/bash
# Old listens into a real Navidrome (ndhistory1): a throwaway Navidrome (the image the NAS runs) and a pretend
# ListenBrainz, linked to its user, on a Docker network with no way out. atlas_plays.py plans and checks, doctor_plays.py
# sends, both from Doctor's own image. Checks what the fake in tests/test_nd_history.py assumes: a scrobble with an old
# date counts on the song, the album and the artist and in the history, "last played" never goes back, and with the
# client's switch off ListenBrainz hears nothing (with it on, it does). Removes everything it made at the end.
#
#   sudo bash tests/navidrome/plays.sh
set -u
REPO="$(cd "$(dirname "$0")/../.." && pwd)"
ND_IMAGE=${ND_IMAGE:-deluan/navidrome:latest}
DOC_IMAGE=${DOC_IMAGE:-metasauce/beets-flask:latest}
NET=ndplays-$$
C=ndplays-$$
T="$(mktemp -d "${TMPDIR:-/tmp}/ndplays.XXXXXX")"
cleanup() { docker rm -f "$C" "$C-lb" >/dev/null 2>&1; docker network rm "$NET" >/dev/null 2>&1; rm -rf "$T"; }
trap cleanup EXIT
mkdir -p "$T/music/Test Artist/Test Album" "$T/data" "$T/atlas"
chmod -R 777 "$T"
docker run --rm --network none --entrypoint sh -v "$T/music:/out" "$DOC_IMAGE" -c '
  i=0; for t in Alpha Bravo; do i=$((i + 1)); ffmpeg -loglevel error -f lavfi -i anullsrc=r=22050:cl=mono -t 1 -metadata title=$t \
    -metadata artist="Test Artist" -metadata album="Test Album" -metadata track=$i "/out/Test Artist/Test Album/0$i $t.mp3" || exit 1; done' \
  || { echo "FAIL: couldn't make the test songs"; exit 1; }
cat > "$T/lb.py" <<'PY'
import http.server, json
class H(http.server.BaseHTTPRequestHandler):
    def do(self):
        self.rfile.read(int(self.headers.get("Content-Length") or 0))
        if "submit-listens" in self.path:
            open("/atlas/heard", "a").write("x")
        raw = b'{"status":"ok","code":200,"valid":true,"user_name":"x"}'
        self.send_response(200); self.send_header("Content-Length", str(len(raw))); self.end_headers(); self.wfile.write(raw)
    do_GET = do_POST = do
http.server.ThreadingHTTPServer(("", 9000), H).serve_forever()
PY
docker network create --internal "$NET" >/dev/null || { echo "FAIL: no network"; exit 1; }
docker run -d --name "$C-lb" --network "$NET" --entrypoint /venv/bin/python -v "$T/lb.py:/lb.py:ro" -v "$T/atlas:/atlas" "$DOC_IMAGE" /lb.py >/dev/null
docker run -d --name "$C" --network "$NET" -e ND_DEVAUTOCREATEADMINPASSWORD=testpass -e ND_LOGLEVEL=error \
  -e "ND_LISTENBRAINZ_BASEURL=http://$C-lb:9000/1/" -v "$T/music:/music:ro" -v "$T/data:/data" "$ND_IMAGE" >/dev/null || { echo "FAIL: Navidrome didn't start"; exit 1; }

docker run -i --rm --user 0:0 --network "$NET" --entrypoint /venv/bin/python -v "$REPO/doctor:/doctor:ro" -v "$REPO/server:/server:ro" \
  -v "$T/atlas:/atlas" -v "$T/data:/data" "$DOC_IMAGE" -B - "$C" <<'PY'
import json, os, sys, time
sys.path[:0] = ["/doctor", "/server"]
import atlas_plays as N, doctor_plays as D
PASSED, FAILED = [], []
def check(name, cond, detail=""):
    (PASSED if cond else FAILED).append(name)
    print("  %s %s%s" % ("ok  " if cond else "FAIL", name, "" if cond else "  " + str(detail)), flush=True)
DB, DIR, DONE, T = "/data/navidrome.db", "/atlas/nd-plays", "/atlas/doctor.json", 1600000000
URL = "http://%s:4533" % sys.argv[1]
make = lambda: D.Navidrome(URL, "admin", "testpass")
heard = lambda: os.path.getsize("/atlas/heard") if os.path.exists("/atlas/heard") else 0
for _ in range(90):
    try:
        uid, media, counts, hist = N.navidrome(DB)
        if len(media) == 2:
            break
    except Exception:
        pass
    time.sleep(1)
else:
    print("FAIL: Navidrome never had the two songs"); sys.exit(1)
a, b = sorted(media, key=lambda m: media[m][1])
nd = make()
nd.token = nd.call("/auth/login", b'{"username":"admin","password":"testpass"}', "POST")["token"]
nd.call("/api/listenbrainz/link", b'{"token":"t"}', "PUT")
nd.subsonic("ping")
check("a new client starts with its switch on", nd.players()[0]["scrobbleEnabled"] is True, nd.players())
recent = int(time.time()) - 86400
nd.subsonic("scrobble", [("id", a), ("time", recent * 1000), ("submission", "true")])
for _ in range(20):
    if heard(): break
    time.sleep(.5)
check("with it on, ListenBrainz hears of a play", heard() == 1, heard())
_u, media, before, _h = N.navidrome(DB)
plays = {a: [T, T + 500, recent], b: [T + 900 * i for i in range(1, 121)]}
listens, log = lambda: (plays, 0), []
N.step(DIR, DONE, DB, listens, True, 1, log.append)
d = D.one_pass(make(), DIR + "/now.json", DONE)
check("Doctor sent the batch", d and d["state"] == "done" and d["sent"] == 122, d)
check("its switch is off now", [p["scrobbleEnabled"] for p in nd.players()] == [False], nd.players())
N.step(DIR, DONE, DB, listens, True, 1, log.append)
v = N.view(DIR, True)
check("read back, and it adds up", v["total"] == 122 and not v["halted"] and not v["error"] and not v["sending"], (v, log))
_u, media, counts, hist = N.navidrome(DB)
alb, art = N.touches(media, a)[1:]
check("counted on the songs, the album and the artist", [counts[tuple(k)][0] for k in (("media_file", a), ("media_file", b), alb, art)] == [3, 120, 123, 123], counts)
check("the history has each at its own second", hist[a] == sorted(plays[a]) and hist[b] == plays[b])
check("last played didn't go back", counts[("media_file", a)][1] == before[("media_file", a)][1])
N.step(DIR, DONE, DB, listens, True, 2, log.append)
check("the next build adds nothing", not N.view(DIR, True)["sending"] and D.one_pass(make(), DIR + "/now.json", DONE) is None)
time.sleep(6)
check("ListenBrainz heard none of them", heard() == 1, heard())
print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)
PY

#!/bin/bash
# Playlists with a memory on a real Navidrome (plmemory1): a throwaway Navidrome (the image the NAS runs) on a Docker
# network with no way out, whose playlists are made, changed, reordered, renamed, emptied and deleted through its API while
# server/atlas_memory.py looks, as Atlas does: its database mounted read-only, as a user who couldn't write it anyway.
# Checks what the made-up database in tests/test_playlist_memory.py assumes, that a look changes no byte of Navidrome's
# files, and that Navidrome can write while Atlas reads. At the end the same for moments (server/atlas_moments.py), which
# find a song again the same way. Removes everything it made at the end.
#
#   sudo bash tests/navidrome/memory.sh
set -u
REPO="$(cd "$(dirname "$0")/../.." && pwd)"
ND_IMAGE=${ND_IMAGE:-deluan/navidrome:latest}
DOC_IMAGE=${DOC_IMAGE:-metasauce/beets-flask:latest}
NET=ndmemory-$$
C=ndmemory-$$
T="$(mktemp -d "${TMPDIR:-/tmp}/ndmemory.XXXXXX")"
cleanup() { [ -z "${HOLDER:-}" ] || kill "$HOLDER" 2>/dev/null; docker rm -f "$C" >/dev/null 2>&1; docker network rm "$NET" >/dev/null 2>&1; rm -rf "$T"; }
trap cleanup EXIT
mkdir -p "$T/music/Test Artist/Test Album" "$T/music/Test Artist/Best Of" "$T/data" "$T/atlas"
chmod -R 777 "$T"
docker run --rm --network none --entrypoint sh -v "$T/music:/out" "$DOC_IMAGE" -c '
  i=0; for t in Alpha Bravo Charlie Delta Echo; do i=$((i + 1)); ffmpeg -loglevel error -f lavfi -i anullsrc=r=22050:cl=mono -t 1 -metadata title=$t \
    -metadata artist="Test Artist" -metadata album="Test Album" -metadata track=$i "/out/Test Artist/Test Album/0$i $t.mp3" || exit 1; done
  for a in "Test Album" "Best Of"; do ffmpeg -loglevel error -f lavfi -i anullsrc=r=22050:cl=mono -t 1 -metadata title=Foxtrot -metadata artist="Test Artist" -metadata album="$a" \
    -metadata track=6 -metadata MUSICBRAINZ_TRACKID=11111111-1111-4111-8111-111111111111 "/out/Test Artist/$a/06 Foxtrot.flac" || exit 1; done; chmod -R 777 /out' \
  || { echo "FAIL: couldn't make the test songs"; exit 1; }
docker network create --internal "$NET" >/dev/null || { echo "FAIL: no network"; exit 1; }
docker run -d --name "$C" --network "$NET" -e ND_DEVAUTOCREATEADMINPASSWORD=testpass -e ND_LOGLEVEL=error \
  -v "$T/music:/music:ro" -v "$T/data:/data" "$ND_IMAGE" >/dev/null || { echo "FAIL: Navidrome didn't start"; exit 1; }
# Navidrome holds still for as long as there is a file /atlas/hold. What it does by itself is not Atlas's doing.
( while sleep 0.2; do
    if [ -e "$T/atlas/hold" ] && [ ! -e "$T/atlas/held" ]; then docker pause "$C" >/dev/null && touch "$T/atlas/held"
    elif [ ! -e "$T/atlas/hold" ] && [ -e "$T/atlas/held" ]; then docker unpause "$C" >/dev/null && rm -f "$T/atlas/held"; fi
  done ) &
HOLDER=$!

docker run -i --rm --user 568:568 --network "$NET" --entrypoint /venv/bin/python -v "$REPO/server:/server:ro" -v "$T/music:/music" \
  -v "$T/atlas:/atlas" -v "$T/data:/data:ro" "$DOC_IMAGE" -B - "$C" <<'PY'
import hashlib, json, os, sqlite3, subprocess, sys, threading, time, urllib.parse, urllib.request
sys.path.insert(0, "/server")
import atlas_memory as M
import atlas_moments as N
URL, DB = "http://%s:4533" % sys.argv[1], "/data/navidrome.db"
PASSED, FAILED = [], []
def check(name, cond, detail=""):
    (PASSED if cond else FAILED).append(name)
    print("  %s %s%s" % ("ok  " if cond else "FAIL", name, "" if cond else "  " + str(detail)), flush=True)

def call(method, **params):
    body = urllib.parse.urlencode(dict(u="admin", p="testpass", v="1.16.1", c="memory-test", f="json", **params), doseq=True).encode()
    with urllib.request.urlopen(URL + "/rest/" + method, data=body, timeout=30) as r:
        out = json.load(r)["subsonic-response"]
    if out["status"] != "ok":
        raise ValueError(out)
    return out

def own(path, body=None, method="GET"):          # Navidrome's own API
    req = urllib.request.Request(URL + path, None if body is None else json.dumps(body).encode(), {"Content-Type": "application/json", "X-ND-Authorization": "Bearer " + token}, method=method)
    with urllib.request.urlopen(req, timeout=30) as r:
        return json.load(r)

def scanned(n):
    for _ in range(90):
        try:
            songs = call("search3", query="", songCount=10)["searchResult3"].get("song") or []
            if len(songs) == n and not call("getScanStatus")["scanStatus"]["scanning"]:
                return {s["title"] + (" best" if s["album"] == "Best Of" else ""): s["id"] for s in songs}
        except Exception:
            pass
        time.sleep(1)
    print("FAIL: Navidrome never had the %d songs" % n); sys.exit(1)

def hold(on):
    """Has Navidrome stop where it is, or go on."""
    if on:
        open("/atlas/hold", "w").close()
    else:
        os.remove("/atlas/hold")
    for _ in range(300):
        if os.path.exists("/atlas/held") == on:
            return
        time.sleep(0.1)
    print("FAIL: Navidrome didn't %s" % ("hold still" if on else "go on")); sys.exit(1)

ids = scanned(7)
A, B, Cc, D, E = (ids[t] for t in ("Alpha", "Bravo", "Charlie", "Delta", "Echo"))
token = ""
token = own("/auth/login", {"username": "admin", "password": "testpass"}, "POST")["token"]
M.EVERY, said = 0, []
mem = M.Memory("/atlas/playlist-memory.db", DB, "/atlas/none.json", said.append)
print("Navidrome", call("ping").get("serverVersion", "?"), "with 7 test songs")

def look():
    code, got = mem.post({"action": "look"})
    if code != 200:
        check("a look", False, (got, said))

versions = lambda pid: mem.get({"id": [pid]})[1]["versions"]
one = lambda pid, at: mem.get({"id": [pid], "at": [str(at)]})[1]
kept = lambda pid, n=0: [s["id"] for s in one(pid, versions(pid)[n]["at"])["songs"]]
make = lambda name, songs, **more: call("createPlaylist", name=name, songId=songs, **more)["playlist"]["id"]

p = make("Night", [A, B, Cc, D, E, A, B, Cc, D, E, A, B])
smart = own("/api/playlist", {"name": "Smart", "rules": {"all": [{"contains": {"title": "a"}}], "limit": 10}}, "POST")["id"]
call("getPlaylist", id=smart)
mix = make("Rock_Medium_Relaxed_automatic", [A])
look()
check("made: kept, with its 12 songs in order", kept(p) == [A, B, Cc, D, E, A, B, Cc, D, E, A, B] and len(versions(p)) == 1, versions(p))
check("whose it is", mem.get({"id": [p]})[1]["owner"] == "admin")
check("the smart one and AudioMuse's are not kept", not versions(smart) and not versions(mix))
call("updatePlaylist", playlistId=p, songIdToAdd=E)
look()
check("a song added", versions(p)[1]["next"] == {"added": 1, "removed": 0, "moved": 0, "renamed": False, "comment": False}, versions(p))
call("updatePlaylist", playlistId=p, songIndexToRemove=0)
look()
check("a song taken out", versions(p)[1]["next"]["removed"] == 1 and versions(p)[1]["next"]["added"] == 0 and kept(p)[0] == B, versions(p)[1])
own("/api/playlist/%s/tracks/1" % p, {"insert_before": "5"}, "PUT")
look()
check("a song moved, by the way Navidrome's own page does it", versions(p)[1]["next"] == {"added": 0, "removed": 0, "moved": 1, "renamed": False, "comment": False}, versions(p)[1])
call("updatePlaylist", playlistId=p, name="Late night", comment="for the road")
look()
check("another name and comment", versions(p)[1]["next"] == {"added": 0, "removed": 0, "moved": 0, "renamed": True, "comment": True} and versions(p)[0]["name"] == "Late night", versions(p)[1])
call("updatePlaylist", playlistId=p, public="true")
n = len(versions(p))
look()
check("made public: no version of its own, but known", len(versions(p)) == n and one(p, versions(p)[0]["at"])["public"] is True)

print("  -- how Navidrome's files fare")
def files():
    return {f: hashlib.sha256(open("/data/" + f, "rb").read()).hexdigest() for f in sorted(os.listdir("/data")) if f in ("navidrome.db", "navidrome.db-wal")}
def rest():
    return sorted(f for f in os.listdir("/data") if f.startswith("navidrome"))
hold(True)
before, names = files(), rest()
check("Navidrome keeps it in WAL mode", open(DB, "rb").read(20)[18:] == b"\2\2")
for _ in range(20):
    look()
    one(p, versions(p)[-1]["at"])
check("twenty looks changed no byte of the database or its log, and left no file", files() == before and rest() == names and len(before) == 2, (before, files(), names, rest()))
hold(False)
con = M.opened(DB)
con.execute("begin")
rows = con.execute("select count(*) from playlist").fetchone()[0]
t = time.monotonic()
q = make("While Atlas reads", [A, B])
call("updatePlaylist", playlistId=q, songIdToAdd=Cc)
took = time.monotonic() - t
check("Navidrome writes while Atlas is in the middle of reading (%.2f s)" % took, took < 2 and con.execute("select count(*) from playlist").fetchone()[0] == rows)
look()
check("and a look sees it meanwhile", kept(q) == [A, B, Cc])
con.close()
stop, looks = [], []
def always():
    while not stop:
        looks.append(mem.look())
threads = [threading.Thread(target=always) for _ in range(2)]
[x.start() for x in threads]
slow = put = 0
while put < 60 or len(looks) < 20 and put < 2000:       # how many looks that takes is up to the disk
    t = time.monotonic()
    call("updatePlaylist", playlistId=q, songIdToAdd=[D, E][put % 2])
    put += 1
    slow = max(slow, time.monotonic() - t)
stop.append(1)
[x.join() for x in threads]
look()
check("%d changes went in while Atlas looked %d times without a pause (slowest %.2f s), and no look failed" % (put, len(looks), slow), slow < 2 and not any(looks) and len(looks) >= 20 and len(kept(q)) == 3 + put)
sizes = [v["songs"] for v in versions(q)][::-1]
check("no version is half of something", sizes == sorted(sizes) and sizes[-1] == 3 + put and all(kept(q)[:s["songs"]] == [x["id"] for x in one(q, s["at"])["songs"]] for s in versions(q)), sizes)

print("  -- spoiled, deleted, brought back")
good = kept(p)
call("createPlaylist", playlistId=p, songId=[E])
look()
check("spoiled: how it was is still there", kept(p) == [E] and kept(p, 1) == good)
call("createPlaylist", playlistId=p, songId=kept(p, 1))
look()
check("put back with the ids Atlas gives, and what it replaced is kept too", kept(p) == good and kept(p, 1) == [E])
call("deletePlaylist", id=p)
look()
got = [x for x in mem.get({})[1]["playlists"] if x["id"] == p]
check("deleted: in the list, with its name and songs", got and got[0]["gone"] and got[0]["name"] == "Late night" and got[0]["songs"] == 12, got)
again = make("Late night", kept(p))
look()
check("made again: another playlist, with the same songs", again != p and kept(again) == good and mem.get({"id": [p]})[1]["gone"])
n = len(versions(p))
code, got = mem.post({"action": "back", "id": p, "as": again})
check("told so, Atlas lets its versions go on under the new id", code == 200 and len(versions(again)) == n + 1 and not versions(p) and kept(again) == good and not any(x["id"] == p for x in mem.get({})[1]["playlists"]), (got, n, versions(again)))
check("Navidrome says whether a playlist has a cover of its own", any(r[1] == "uploaded_image" for r in sqlite3.connect("file:%s?mode=ro" % DB, uri=True).execute("pragma table_info(playlist)")) and mem.get({"id": [again]})[1]["cover"] is False)
os.rename("/music/Test Artist/Test Album/02 Bravo.mp3", "/music/bravo.away")
call("startScan", fullScan="true")
scanned(6)
n = len(versions(again))
look()
v = one(again, versions(again)[0]["at"])
check("a file that is away: its playlist hasn't changed, and the song says it's away", len(versions(again)) == n and [s["missing"] for s in v["songs"]] == [s == B for s in good] and v["lost"] == 0, v)
back = make("With one away", [s["id"] for s in v["songs"]])
look()
check("Navidrome takes a song that is away in a playlist", kept(back) == good)
own("/api/missing?id=" + B, method="DELETE")
time.sleep(3)
look()
v = one(again, versions(again)[1]["at"])
check("taken out of Navidrome for good: the playlists lose it, the version before knows its name", B not in kept(again) and v["lost"] == good.count(B)
      and all((s["id"], s["title"], s["artist"]) == (None, "Bravo", "Test Artist") for s, was in zip(v["songs"], good) if was == B), v)
os.rename("/music/bravo.away", "/music/Test Artist/Test Album/02 Bravo.mp3")
call("startScan", fullScan="true")
new = scanned(7)["Bravo"]
v = one(again, versions(again)[1]["at"])
check("and once it is there again (%s id), it is found" % ("the same" if new == B else "with a new"), [s["id"] for s in v["songs"]] == [new if s == B else s for s in good] and v["lost"] == 0, v)
print("  -- two copies of a song in one playlist, and one of the files is away")
hit, best = ids["Foxtrot"], ids["Foxtrot best"]
both = make("Both", [hit, A, best])
look()
call("createPlaylist", playlistId=both, songId=[A])
look()
os.rename("/music/Test Artist/Test Album/06 Foxtrot.flac", "/music/foxtrot.away")
call("startScan", fullScan="true")
scanned(6)
v = one(both, versions(both)[1]["at"])
check("each is still itself, and one is said to be away", [(s["id"], s["missing"]) for s in v["songs"]] == [(hit, True), (A, False), (best, False)] and v["lost"] == 0, v)
call("createPlaylist", playlistId=both, songId=[s["id"] for s in v["songs"]])
os.rename("/music/foxtrot.away", "/music/Test Artist/Test Album/06 Foxtrot.flac")
call("startScan", fullScan="true")
scanned(7)
got = [s["id"] for s in call("getPlaylist", id=both)["playlist"]["entry"]]
check("brought back meanwhile and the file there again: the playlist is what it was", got == [hit, A, best], got)
for x in [x["id"] for x in call("getPlaylists")["playlists"]["playlist"]]:
    call("deletePlaylist", id=x)
was = mem.get({})[1]["playlists"]
code, got = mem.post({"action": "look"})
check("every playlist gone at once: not believed, and said", code == 503 and "no playlists" in got["error"] and mem.get({})[1]["playlists"] == was, got)

print("  -- moments (moments1): a second in a song, whose file is replaced, moved, taken out and put back")
mom = N.Moments("/atlas/moments.json", DB, said.append)
keep = lambda mid, song, at=0.5: mom.post({"who": "admin", "add": [{"id": mid, "song": song, "at": at, "kept": time.time()}]})
def song_of(mid):
    code, got = mom.get("admin")
    return next(((m["song"], m["missing"]) for m in got["moments"] if m["id"] == mid), None) if code == 200 else got
def tagged(path, title, track):
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "lavfi", "-i", "anullsrc=r=22050:cl=mono", "-t", "2", "-metadata", "title=" + title, "-metadata", "artist=Test Artist",
                    "-metadata", "album=Test Album", "-metadata", "track=%d" % track, path], check=True)
now = scanned(7)
check("kept, with the song it is in", keep("m1", now["Bravo"])[0] == 200 and keep("m2", now["Foxtrot"])[0] == 200 and song_of("m1") == (now["Bravo"], False), song_of("m1"))
check("Navidrome knows how long a song is: a second past its end is refused", keep("m3", now["Alpha"], 2.5)[0] == 400)
hold(True)
before, names = files(), rest()
for n in range(20):
    keep("h%d" % n, now["Echo"])
    mom.get("admin")
mom.look()
check("keeping twenty and asking twenty times changed no byte of the database or its log, and left no file", files() == before and rest() == names, (before, files(), names, rest()))
hold(False)
tagged("/music/Test Artist/Test Album/02 Bravo.mp3", "Bravo again", 2)
call("startScan", fullScan="true")
for _ in range(30):
    if "Bravo again" in scanned(7):
        break
    time.sleep(1)
new = scanned(7)["Bravo again"]
check("replaced by another file at its place (%s id): found" % ("the same" if new == now["Bravo"] else "a new"), song_of("m1") == (new, False), (song_of("m1"), new))
mom.look()
os.makedirs("/music/Test Artist/Moved", exist_ok=True)
os.rename("/music/Test Artist/Test Album/02 Bravo.mp3", "/music/Test Artist/Moved/2.mp3")
call("startScan", fullScan="true")
time.sleep(3)
new = scanned(7)["Bravo again"]
check("then moved (%s id): found" % ("the same" if song_of("m1")[0] == now["Bravo"] else "a new"), song_of("m1") == (new, False), (song_of("m1"), new))
os.rename("/music/Test Artist/Test Album/06 Foxtrot.flac", "/music/foxtrot.away")
call("startScan", fullScan="true")
scanned(6)
check("its file is away: still its song, and said", song_of("m2") == (now["Foxtrot"], True), song_of("m2"))
own("/api/missing?id=" + now["Foxtrot"], method="DELETE")
time.sleep(3)
mom.look()
check("taken out for good: the other copy of the recording stands in", song_of("m2") == (now["Foxtrot best"], False), song_of("m2"))
os.rename("/music/foxtrot.away", "/music/Test Artist/Test Album/06 Foxtrot.flac")
call("startScan", fullScan="true")
back = scanned(7)["Foxtrot"]
check("the file there again (%s id): its own song again" % ("the same" if back == now["Foxtrot"] else "a new"), song_of("m2") == (back, False), (song_of("m2"), back))
print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)
PY

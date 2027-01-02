#!/bin/bash
# Holds the rules of smart playlists (engine/src/rules.rs) against a real Navidrome: a throwaway one, of the image the
# NAS runs, with 60 small silent songs. Navidrome gives no way to try rules without making a playlist, so the app works
# out by itself what they would find, and this shows that both find the same songs. The same for the list of the library
# that is kept for when there is no connection (engine/src/catalogue.rs): its pages and its search. Run it after a change
# to one of the two and after Navidrome was updated. It takes a minute or two.
#
#   tools/nas-navidrome.sh
#
# The Navidrome, its network and its folder are gone at the end. Nothing of Joey's is read, and it has no way out.
set -eu
HERE="$(cd "$(dirname "$0")/.." && pwd)"
IMAGE="$("$HERE/tools/rust-image.sh")"
CACHE="${ATLAS_CARGO_CACHE:-$HOME/.cache/atlas-desktop-client}"
ND_IMAGE="${ND_IMAGE:-deluan/navidrome:latest}"
SONGS_IMAGE="${SONGS_IMAGE:-metasauce/beets-flask:latest}"
NAME="atlas-rules-$$"
DIR="$(mktemp -d "$HOME/.cache/atlas-rules.XXXXXX")"
clean() {
  sudo -n docker rm -f "$NAME" >/dev/null 2>&1 || true
  sudo -n docker network rm "$NAME" >/dev/null 2>&1 || true
  # Navidrome and ffmpeg wrote there as another user.
  sudo -n docker run --rm --network none --entrypoint sh -v "$DIR":/w "$ND_IMAGE" -c 'rm -rf /w/music /w/data' >/dev/null 2>&1 || true
  rmdir "$DIR" 2>/dev/null || true
}
trap clean EXIT
mkdir "$DIR/music" "$DIR/data"
chmod 777 "$DIR/music" "$DIR/data"
sudo -n docker run --rm --network none --entrypoint /venv/bin/python -v "$HERE/tools/navidrome":/t:ro -v "$DIR/music":/music "$SONGS_IMAGE" /t/songs.py /music
# Built first, with the network there: afterwards there is none.
"$HERE/tools/nas-cargo.sh" test --test rules_real --test catalogue_real --no-run
sudo -n docker network create --internal "$NAME" >/dev/null
sudo -n docker run -d --cpu-shares 64 --name "$NAME" --network "$NAME" -e ND_DEVAUTOCREATEADMINPASSWORD=testpass -e ND_LOGLEVEL=error \
  -e ND_ENABLEINSIGHTSCOLLECTOR=false -v "$DIR/music":/music:ro -v "$DIR/data":/data "$ND_IMAGE" >/dev/null
for _ in $(seq 60); do
  count="$(sudo -n docker run --rm --network "container:$NAME" --entrypoint /venv/bin/python "$SONGS_IMAGE" -c '
import json, urllib.request
def ask(path, body=None, token=""):
    call = urllib.request.Request("http://127.0.0.1:4533" + path, data=body, headers={"Content-Type": "application/json", "X-ND-Authorization": "Bearer " + token})
    return urllib.request.urlopen(call, timeout=5)
try:
    token = json.load(ask("/auth/login", json.dumps({"username": "admin", "password": "testpass"}).encode()))["token"]
    print(ask("/api/song?_start=0&_end=1", None, token).headers["X-Total-Count"])
except Exception:
    print(0)')"
  [ "$count" = 60 ] && break
  sleep 1
done
[ "$count" = 60 ] || { echo "nas-navidrome: it never had the 60 songs ($count)"; exit 1; }
. "$HERE/tools/nas-gently.sh"
gently --network "container:$NAME" -u "$(id -u):$(id -g)" -e HOME=/tmp -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/target \
  -e CARGO_NET_OFFLINE=true -v "$CACHE/cargo":/cargo -v "$CACHE/target":/target -v "$HERE/engine":/work -w /work \
  "$IMAGE" cargo test --test catalogue_real --test rules_real -- --ignored --nocapture

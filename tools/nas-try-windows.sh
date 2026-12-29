#!/usr/bin/env bash
# ATLAS as a real Windows program, on the NAS:
#   tools/nas-try-windows.sh build   makes it
#   tools/nas-try-windows.sh sound   plays four songs of noise through exclusive mode, and compares what came out bit by bit
#   tools/nas-try-windows.sh walk    starts ATLAS, signs in to a throwaway Navidrome, plays, presses the window's keys
#   tools/nas-try-windows.sh walk finished   the same with ATLAS made as fast as the finished one is
#   tools/nas-try-windows.sh update  has ATLAS take a new version of itself from a pretend GitHub
#   tools/nas-try-windows.sh         all of it
#   ATLAS_CHANNEL=canary tools/nas-try-windows.sh ...    any of these with ATLAS Canary
#
# It is made as the finished one is (tools/nas-build-windows.sh), but quickly, and with a way in for these scripts: it is for
# trying, and never for Joey's PC. It runs in Wine, with the web view that Windows itself has, and with a pretend screen and
# sound device. The pictures of the walk are in ~/.cache/atlas-desktop-client/wine/out.
#
# The first run takes a while: it makes the image (tools/wine/Dockerfile) and fetches the web view from Microsoft (200 MB).
set -eu
HERE="$(cd "$(dirname "$0")/.." && pwd)"
. "$HERE/tools/mingw/mingw.sh"

# What only these are built with. A port through which the page can be driven and photographed: Wine shows windows, and not
# what the web view draws in them. And no files dropped on the window: Wine breaks off over that.
TRIED="$(python3 - "$HERE/app/tauri.conf.json" "$DIFFERENT" <<'PY'
import json, sys
windows = json.load(open(sys.argv[1]))["app"]["windows"]
for window in windows:
    window["dragDropEnabled"] = False
    window["additionalBrowserArgs"] += " --remote-debugging-port=9222 --remote-allow-origins=* --no-sandbox"
print(json.dumps({**json.loads(sys.argv[2]), "app": {"windows": windows}}))
PY
)"

build() {
  with_mingw "$BUILD_APP && cd ../engine && cargo build --target \"\$TARGET\"" -e TAURI_CONFIG="$TRIED"
  mkdir -p "$CACHE/wine/app"
  cp "$CACHE/target-try/$TARGET/debug/atlas-desktop.exe" "$CACHE/wine/app/$PROGRAM_NAME"
  cp "$CACHE/target-try/$TARGET/debug/audio-probe.exe" "$CACHE/wine/app/"
}

ready() {
  [ -f "$CACHE/wine/app/$PROGRAM_NAME" ] || build
  wine_is_ready
}

sound() {
  ready
  wine sound.sh --network none
}

walk() (
  finished="${1:-}"
  if [ "$finished" = finished ]; then
    wine_is_ready
    with_mingw "$BUILD_APP --release" -e TAURI_CONFIG="$TRIED" -e ATLAS_NATIVE=trial-finished
  else
    ready
  fi
  # A Navidrome of its own with made-up songs, as in tools/nas-navidrome.sh. Nothing of Joey's is read, and it has no way out.
  name="atlas-walk-$$"
  songs="${SONGS_IMAGE:-metasauce/beets-flask:latest}" navidrome="${ND_IMAGE:-deluan/navidrome:latest}"
  dir="$(mktemp -d "$HOME/.cache/atlas-walk.XXXXXX")"
  clean() {
    sudo -n docker rm -f "$name" "$name-speaker" >/dev/null 2>&1 || true
    sudo -n docker network rm "$name" >/dev/null 2>&1 || true
    # Navidrome and ffmpeg wrote there as another user.
    sudo -n docker run --rm --network none --entrypoint sh -v "$dir":/w "$navidrome" -c 'rm -rf /w/music /w/data' >/dev/null 2>&1 || true
    rm -rf "$dir/app"
    rmdir "$dir" 2>/dev/null || true
  }
  trap clean EXIT
  mkdir "$dir/music" "$dir/data"
  chmod 777 "$dir/music" "$dir/data"
  sudo -n docker run --rm --network none --entrypoint sh -v "$HERE/tools":/t:ro -v "$dir/music":/music "$songs" \
    -c '/venv/bin/python /t/navidrome/songs.py /music && /venv/bin/python /t/wine/music.py /music'
  sudo -n docker network create --internal "$name" >/dev/null
  sudo -n docker run -d --cpu-shares 64 --cpus 2 --name "$name" --network "$name" -e ND_DEVAUTOCREATEADMINPASSWORD=testpass -e ND_LOGLEVEL=fatal \
    -e ND_ENABLEINSIGHTSCOLLECTOR=false -e ND_SCANNER_PURGEMISSING=never -v "$dir/music":/music:ro -v "$dir/data":/data "$navidrome" >/dev/null
  # A speaker that takes AirPlay, on the same network that leads nowhere (tools/nas-try-airplay.sh).
  sudo -n docker run -d --cpu-shares 64 --cpus 1 --name "$name-speaker" --network "$name" --entrypoint sh mikebrady/shairport-sync:latest -c \
    'mkfifo /tmp/heard; cat /tmp/heard > /dev/null & printf "general = { name = \"Pretend Kitchen\"; output_backend = \"pipe\"; };\npipe = { name = \"/tmp/heard\"; };\n" > /tmp/s.conf; exec /run.sh -c /tmp/s.conf --service-type=classic -vv' >/dev/null
  # It answers once it has looked through the songs.
  for _ in $(seq 60); do
    sudo -n docker run --rm --network "container:$name" --entrypoint curl "$IMAGE" -fs "http://127.0.0.1:4533/rest/search3?u=admin&p=testpass&v=1.16.1&c=walk&f=json&query=Second+Wind" 2>/dev/null | grep -q "Long Way Round" && break
    sleep 1
  done
  if [ "$finished" = finished ]; then
    mkdir "$dir/app"
    cp "$CACHE/target-try/$TARGET/release/atlas-desktop.exe" "$dir/app/$PROGRAM_NAME"
    wine walk.sh --network "container:$name" -v "$dir/app":/wine/app
  else
    wine walk.sh --network "container:$name"
  fi
  sudo -n docker logs "$name-speaker" 2>&1 | grep -q "lead time for first frame .*: [12]\.[0-9]* seconds" || { echo "WRONG the speaker got no music"; sudo -n docker logs "$name-speaker" 2>&1 | tail -n 40; exit 1; }
  echo "ok    the pretend speaker got music from the Windows program"
  echo "pictures: $CACHE/wine/out"
)

update() {
  wine_is_ready
  local dir="$CACHE/wine/updates" native changed
  mkdir -p "$dir"
  # A key of its own, and ATLAS made to believe it and to look on this computer. Not in the same folder as what else is built:
  # none of this must ever get into another ATLAS.exe.
  [ -f "$dir/key.pem" ] || openssl genpkey -algorithm ed25519 -out "$dir/key.pem" 2>/dev/null
  changed="$(sed 's|"https://api.github.com"|"http://127.0.0.1:4580"|' "$HERE/app/src/update.rs")"
  [ "$(cat "$dir/update.rs" 2>/dev/null)" = "$changed" ] || echo "$changed" > "$dir/update.rs"
  grep -q 'http://127.0.0.1:4580' "$dir/update.rs"
  openssl pkey -in "$dir/key.pem" -pubout -outform DER | tail -c 32 | od -An -tx1 | tr -d ' \n' > "$dir/key.pub.new"
  cmp -s "$dir/key.pub.new" "$dir/key.pub" || cp "$dir/key.pub.new" "$dir/key.pub"
  # A third one starts, but its page never says that it works.
  sed 's|^let pageBroke = false;|let pageBroke = true;|' "$HERE/app/ui/updates.js" > "$dir/bad.js"
  grep -q '^let pageBroke = true;' "$dir/bad.js"
  local page
  for native in new old bad; do
    page="$HERE/app/ui/updates.js"
    if [ "$native" = bad ]; then page="$dir/bad.js"; fi
    with_mingw "$BUILD_APP --config 'profile.update-trial.inherits=\"dev\"' --config 'profile.update-trial.strip=true' --profile update-trial" \
      -e TAURI_CONFIG="$TRIED" -e ATLAS_NATIVE="trial-$native" -v "$dir/update.rs":/work/app/src/update.rs:ro -v "$dir/key.pub":/work/app/update-key.pub:ro -v "$page":/work/app/ui/updates.js:ro
    cp "$CACHE/target-try/$TARGET/update-trial/atlas-desktop.exe" "$dir/$native.exe"
  done
  wine update.sh --network none -v "$HERE/app/ui":/ui:ro
}

case "${1:-all}" in
  build | sound | update) "$1" ;;
  walk) walk "${2:-}" ;;
  # One after the other, and not with && between them: a shell overlooks what goes wrong inside of a part then.
  all)
    build
    sound
    walk
    update
    ;;
  *) echo "nas-try-windows: say build, sound, walk or update, or nothing for all of it" >&2; exit 1 ;;
esac

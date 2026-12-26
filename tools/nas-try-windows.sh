#!/usr/bin/env bash
# ATLAS as a real Windows program, on the NAS:
#   tools/nas-try-windows.sh build   makes it
#   tools/nas-try-windows.sh sound   plays four songs of noise through exclusive mode, and compares what came out bit by bit
#   tools/nas-try-windows.sh walk    starts ATLAS, signs in to a throwaway Navidrome, plays, presses the window's keys
#   tools/nas-try-windows.sh         all three
#
# It is made with MinGW, the free compiler, and not Microsoft's, which only Windows has. So this program is for trying, and
# never for Joey's PC: that one is made by tools/package-windows.ps1. What is compiled is the same code. It runs in Wine,
# with the web view that Windows itself has, and with a pretend screen and sound device. The pictures of the walk are in
# ~/.cache/atlas-desktop-client/wine/out.
#
# The first run takes a while: it makes the image (tools/wine/Dockerfile) and fetches the web view from Microsoft (200 MB).
set -eu
HERE="$(cd "$(dirname "$0")/.." && pwd)"
CACHE="${ATLAS_CARGO_CACHE:-$HOME/.cache/atlas-desktop-client}"
IMAGE=atlas-try-windows:3
TARGET=x86_64-pc-windows-gnu
mkdir -p "$CACHE/cargo" "$CACHE/target-try" "$CACHE/rustup" "$CACHE/wine"
CACHE="$(cd "$CACHE" && pwd)"
sudo -n docker image inspect "$IMAGE" >/dev/null 2>&1 || sudo -n docker build -q -t "$IMAGE" "$HERE/tools/wine"
. "$HERE/tools/nas-gently.sh"

build() {
  local channel tools tried
  channel="$(sed -nE 's/^[[:space:]]*channel[[:space:]]*=[[:space:]]*"([^"]+)".*$/\1/p' "$HERE/app/rust-toolchain.toml")"
  tools="/rustup/toolchains/$channel-x86_64-unknown-linux-gnu"
  [ -d "$CACHE$tools/lib/rustlib/$TARGET" ] ||
    sudo -n docker run --rm -u "$(id -u):$(id -g)" -e HOME=/tmp -e RUSTUP_HOME=/rustup -v "$CACHE/rustup":/rustup "$("$HERE/tools/rust-image.sh")" \
      rustup target add --toolchain "$channel" "$TARGET"
  # What only this one is built with. A port through which the page can be driven and photographed: Wine shows windows, and
  # not what the web view draws in them. And no files dropped on the window: Wine breaks off over that.
  tried="$(python3 - "$HERE/app/tauri.conf.json" <<'PY'
import json, sys
windows = json.load(open(sys.argv[1]))["app"]["windows"]
for window in windows:
    window["dragDropEnabled"] = False
    window["additionalBrowserArgs"] += " --remote-debugging-port=9222 --remote-allow-origins=* --no-sandbox"
print(json.dumps({"app": {"windows": windows}}))
PY
)"
  gently --label "atlas=$HERE" -u "$(id -u):$(id -g)" \
    -e TAURI_CONFIG="$tried" -e HOME=/tmp -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/target -e PATH="$tools/bin:/usr/local/bin:/usr/bin:/bin" \
    -e CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc-posix -e AWS_LC_SYS_PREBUILT_NASM=1 \
    -e CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc-posix -e CXX_x86_64_pc_windows_gnu=x86_64-w64-mingw32-g++-posix \
    -v "$CACHE/cargo":/cargo -v "$CACHE/target-try":/target -v "$CACHE/rustup":/rustup:ro -v "$HERE":/work -w /work/app \
    "$IMAGE" sh -c "cargo build --target $TARGET --features tauri/custom-protocol && cd ../engine && cargo build --target $TARGET"
  mkdir -p "$CACHE/wine/app"
  cp "$CACHE/target-try/$TARGET/debug/atlas-desktop.exe" "$CACHE/wine/app/ATLAS.exe"
  cp "$CACHE/target-try/$TARGET/debug/"{audio-probe.exe,WebView2Loader.dll} "$CACHE/wine/app/"
}

# Runs one of the scripts in tools/wine. It is small: it takes its turn with the small checks.
wine() {
  local script="$1"
  shift
  SMALL=yes gently --label "atlas=$HERE" -u "$(id -u):$(id -g)" --shm-size 1g -v "$HERE/tools/wine":/tools/wine:ro -v "$CACHE/wine":/wine "$@" "$IMAGE" bash "/tools/wine/$script"
}

ready() {
  [ -f "$CACHE/wine/app/ATLAS.exe" ] || build
  if [ ! -f "$CACHE/wine/webview2/msedgewebview2.exe" ] || [ ! -f "$CACHE/wine/prefix/system.reg" ] || [ ! -f "$CACHE/wine/home/.asoundrc" ]; then wine ready.sh; fi
}

sound() {
  ready
  wine sound.sh --network none
}

walk() (
  ready
  # A Navidrome of its own with made-up songs, as in tools/nas-navidrome.sh. Nothing of Joey's is read, and it has no way out.
  name="atlas-walk-$$"
  songs="${SONGS_IMAGE:-metasauce/beets-flask:latest}" navidrome="${ND_IMAGE:-deluan/navidrome:latest}"
  dir="$(mktemp -d "$HOME/.cache/atlas-walk.XXXXXX")"
  clean() {
    sudo -n docker rm -f "$name" >/dev/null 2>&1 || true
    sudo -n docker network rm "$name" >/dev/null 2>&1 || true
    # Navidrome and ffmpeg wrote there as another user.
    sudo -n docker run --rm --network none --entrypoint sh -v "$dir":/w "$navidrome" -c 'rm -rf /w/music /w/data' >/dev/null 2>&1 || true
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
  # It answers once it has looked through the songs.
  for _ in $(seq 60); do
    sudo -n docker run --rm --network "container:$name" --entrypoint curl "$IMAGE" -fs "http://127.0.0.1:4533/rest/search3?u=admin&p=testpass&v=1.16.1&c=walk&f=json&query=Second+Wind" 2>/dev/null | grep -q "Long Way Round" && break
    sleep 1
  done
  wine walk.sh --network "container:$name"
  echo "pictures: $CACHE/wine/out"
)

case "${1:-all}" in
  build | sound | walk) "$1" ;;
  all) build && sound && walk ;;
  *) echo "nas-try-windows: say build, sound or walk, or nothing for all three" >&2; exit 1 ;;
esac

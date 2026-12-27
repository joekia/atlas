# Read by the tools that make ATLAS for Windows on the NAS, with MinGW, the free compiler: nas-build-windows.sh makes the
# finished program, and nas-try-windows.sh one to try in Wine. HERE is this repository.
CACHE="${ATLAS_CARGO_CACHE:-$HOME/.cache/atlas-desktop-client}"
IMAGE=atlas-try-windows:3
TARGET=x86_64-pc-windows-gnu
# ATLAS_CHANNEL=canary makes ATLAS Canary, the app beside ATLAS that gets what is new first (tools/publish.py): with its own name,
# identifier and icon, which are in app/canary.conf.json. Tauri lays that over its settings.
PROGRAM_NAME=ATLAS.exe DIFFERENT='{}'
if [ "${ATLAS_CHANNEL:-}" = canary ]; then PROGRAM_NAME="ATLAS Canary.exe" DIFFERENT="$(cat "$HERE/app/canary.conf.json")"; fi
mkdir -p "$CACHE/cargo" "$CACHE/target-try" "$CACHE/rustup" "$CACHE/wine"
CACHE="$(cd "$CACHE" && pwd)"
sudo -n docker image inspect "$IMAGE" >/dev/null 2>&1 || sudo -n docker build -q -t "$IMAGE" "$HERE/tools/wine"
. "$HERE/tools/nas-gently.sh"

# with_mingw <what to run in the container, in app/> [more for docker]
with_mingw() {
  local run="$1" channel tools
  shift
  channel="$(sed -nE 's/^[[:space:]]*channel[[:space:]]*=[[:space:]]*"([^"]+)".*$/\1/p' "$HERE/app/rust-toolchain.toml")"
  tools="/rustup/toolchains/$channel-x86_64-unknown-linux-gnu"
  [ -d "$CACHE$tools/lib/rustlib/$TARGET" ] ||
    sudo -n docker run --rm -u "$(id -u):$(id -g)" -e HOME=/tmp -e RUSTUP_HOME=/rustup -v "$CACHE/rustup":/rustup "$("$HERE/tools/rust-image.sh")" \
      rustup target add --toolchain "$channel" "$TARGET"
  gently --label "atlas=$HERE" -u "$(id -u):$(id -g)" \
    -e TARGET="$TARGET" -e HOME=/tmp -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/target -e PATH="$tools/bin:/usr/local/bin:/usr/bin:/bin" \
    -e CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc-posix -e AWS_LC_SYS_PREBUILT_NASM=1 \
    -e CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc-posix -e CXX_x86_64_pc_windows_gnu=x86_64-w64-mingw32-g++-posix \
    -v "$CACHE/cargo":/cargo -v "$CACHE/target-try":/target -v "$CACHE/rustup":/rustup:ro -v "$HERE":/work -w /work/app \
    "$@" "$IMAGE" sh -euc "$run"
}

# The app itself, with Microsoft's loader in it.
BUILD_APP='sh ../tools/mingw/loader.sh && CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=/work/tools/mingw/atlas-gcc.sh cargo build --locked --target "$TARGET" --features tauri/custom-protocol'

# Runs one of the scripts in tools/wine. It is small: it takes its turn with the small checks.
wine() {
  local script="$1"
  shift
  SMALL=yes gently --label "atlas=$HERE" -u "$(id -u):$(id -g)" --shm-size 1g -v "$HERE/tools/wine":/tools/wine:ro -v "$CACHE/wine":/wine -e PROGRAM_NAME="$PROGRAM_NAME" -e ATLAS_CHANNEL="${ATLAS_CHANNEL:-}" "$@" "$IMAGE" bash "/tools/wine/$script"
}

wine_is_ready() {
  if [ ! -f "$CACHE/wine/webview2/msedgewebview2.exe" ] || [ ! -f "$CACHE/wine/prefix/system.reg" ] || [ ! -f "$CACHE/wine/home/.asoundrc" ]; then wine ready.sh; fi
}

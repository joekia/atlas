#!/usr/bin/env bash
# Type-checks the app (app/, the Tauri shell) and the whole engine for Windows, on the NAS:
#   tools/nas-check-windows.sh
#
# As tools/nas-check-app.sh does for the Mac, and with the same limits: it links nothing, opens no window and proves
# nothing about sound. tools/nas-check-targets.sh checks the engine for Windows without the Navidrome client; this has
# the client in it too. The C compiler, the librarian and Microsoft's resource compiler are the stand-ins in tools/stub.
#
# It builds in a folder of its own, ~/.cache/atlas-desktop-client/target-windows.
set -eu
HERE="$(cd "$(dirname "$0")/.." && pwd)"
IMAGE="$("$HERE/tools/rust-image.sh")"
CACHE="${ATLAS_CARGO_CACHE:-$HOME/.cache/atlas-desktop-client}"
mkdir -p "$CACHE/cargo" "$CACHE/target-windows" "$CACHE/rustup"
CACHE="$(cd "$CACHE" && pwd)"
TARGET=x86_64-pc-windows-msvc
. "$HERE/tools/nas-gently.sh"
gently --label "atlas=$HERE" \
  -u "$(id -u):$(id -g)" \
  -e HOME=/tmp -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/target -e RUSTUP_HOME=/rustup -e TARGET="$TARGET" \
  -e CC_x86_64_pc_windows_msvc=/work/tools/stub/cc -e AR_x86_64_pc_windows_msvc=/work/tools/stub/ar \
  -e RC_x86_64_pc_windows_msvc=/work/tools/stub/rc -e AWS_LC_SYS_PREBUILT_NASM=1 -e AWS_LC_SYS_CMAKE_BUILDER=0 \
  -v "$CACHE/cargo":/cargo -v "$CACHE/target-windows":/target -v "$CACHE/rustup":/rustup \
  -v "$HERE":/work -w /work/app \
  "$IMAGE" sh -c '
    set -e
    rustup toolchain install --profile minimal >/dev/null 2>&1 || true
    rustup target add "$TARGET" >/dev/null 2>&1 || { echo "nas-check-windows: could not fetch Rust for: $TARGET"; exit 1; }
    echo "== $TARGET"
    cargo check --all-targets --target "$TARGET" "$@"' sh "$@"

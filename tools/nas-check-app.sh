#!/usr/bin/env bash
# Type-checks the app (app/, the Tauri shell) for the Mac, on the NAS:
#   tools/nas-check-app.sh
#
# The NAS can't build or run the app: that needs a Mac. It can check that the Rust code is well-formed and fits
# Tauri and Apple's interfaces, and that tauri.conf.json, the capabilities and the icons are as Tauri wants them.
# It links nothing, opens no window, and says nothing about the pages in app/ui/ beyond that the folder is there.
#
# One of Tauri's libraries compiles a little Objective-C for the Mac, and the NAS has no compiler for that. A
# type-check never reads the result, so tools/stub/cc and tools/stub/ar stand in and make empty files.
#
# Windows is not checked: Tauri's build for Windows needs Microsoft's resource compiler (or llvm-rc), which the
# container does not have.
#
# Like nas-check-targets.sh: a throwaway container from the same image, run as you, not root. The whole repo is
# mounted, since the app will use engine/. Build output goes to ~/.cache/atlas-desktop-client/target-app.
set -eu
IMAGE=rust:1.100.1-slim-bookworm
HERE="$(cd "$(dirname "$0")/.." && pwd)"
CACHE="${ATLAS_CARGO_CACHE:-$HOME/.cache/atlas-desktop-client}"
[ -d "$HERE/app" ] || { echo "nas-check-app: no app/ folder in $HERE"; exit 1; }
mkdir -p "$CACHE/cargo" "$CACHE/target-app" "$CACHE/rustup"
CACHE="$(cd "$CACHE" && pwd)"
TARGET=aarch64-apple-darwin
exec sudo -n docker run --rm --init \
  -u "$(id -u):$(id -g)" \
  -e HOME=/tmp -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/target -e RUSTUP_HOME=/rustup -e TARGET="$TARGET" \
  -e CC_aarch64_apple_darwin=/work/tools/stub/cc -e AR_aarch64_apple_darwin=/work/tools/stub/ar \
  -v "$CACHE/cargo":/cargo -v "$CACHE/target-app":/target -v "$CACHE/rustup":/rustup \
  -v "$HERE":/work -w /work/app \
  "$IMAGE" sh -c '
    set -e
    rustup toolchain install --profile minimal >/dev/null 2>&1 || true
    rustup target add "$TARGET" >/dev/null 2>&1 || { echo "nas-check-app: could not fetch Rust for: $TARGET"; exit 1; }
    echo "== $TARGET"
    cargo check --all-targets --target "$TARGET" "$@"' sh "$@"

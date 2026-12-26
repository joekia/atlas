#!/usr/bin/env bash
# Type-checks the engine for the Mac and for Windows, on the NAS:
#   tools/nas-check-targets.sh
#
# The NAS can't build or run a Mac or Windows program. It can check that the code for them is well-formed Rust
# that fits the libraries it calls (cpal, and through it Apple's and Microsoft's sound interfaces). That catches
# most mistakes before the code reaches the Mac. It links nothing, runs nothing, and proves nothing about sound.
#
# The Navidrome client is left out of this check (--no-default-features): its HTTPS library compiles C code for
# the target, and the NAS has no C compiler for the Mac or Windows. tools/nas-cargo.sh test covers the client.
#
# Like nas-cargo.sh: a throwaway container from the same image, run as you, not root. It keeps two more folders
# under ~/.cache/atlas-desktop-client/: rustup (Rust's own files for the Mac and Windows, about 420 MB, fetched
# on the first run) and target-cross (what the check builds).
set -eu
HERE="$(cd "$(dirname "$0")/.." && pwd)"
IMAGE="$("$HERE/tools/rust-image.sh")"
CACHE="${ATLAS_CARGO_CACHE:-$HOME/.cache/atlas-desktop-client}"
[ -d "$HERE/engine" ] || { echo "nas-check-targets: no engine/ folder in $HERE"; exit 1; }
mkdir -p "$CACHE/cargo" "$CACHE/target-cross" "$CACHE/rustup"
CACHE="$(cd "$CACHE" && pwd)"
TARGETS="${*:-aarch64-apple-darwin x86_64-pc-windows-msvc}"
. "$HERE/tools/nas-gently.sh"
gently --label "atlas=$HERE" \
  -u "$(id -u):$(id -g)" \
  -e HOME=/tmp -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/target -e RUSTUP_HOME=/rustup -e TARGETS="$TARGETS" \
  -v "$CACHE/cargo":/cargo -v "$CACHE/target-cross":/target -v "$CACHE/rustup":/rustup \
  -v "$HERE/engine":/work -w /work \
  "$IMAGE" sh -c '
    set -e
    # The Rust version comes from rust-toolchain.toml in this folder.
    rustup toolchain install --profile minimal >/dev/null 2>&1 || true
    rustup target add $TARGETS >/dev/null 2>&1 || { echo "nas-check-targets: could not fetch Rust for: $TARGETS"; exit 1; }
    for target in $TARGETS; do
      echo "== $target"
      cargo check --all-targets --no-default-features --target "$target"
    done'

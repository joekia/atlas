#!/bin/bash
# Run cargo for engine/ on the NAS, inside a throwaway Rust container.
# The NAS has no Rust and no C compiler of its own (docs/PROJECT.md, section 9). On the Mac, use plain cargo.
#
#   tools/nas-cargo.sh test
#   tools/nas-cargo.sh run -- verify tests/fixtures/tone-16-44.flac
#
# What it touches:
#   engine/                          mounted read-write (cargo writes Cargo.lock there)
#   ~/.cache/atlas-desktop-client/   downloaded crates and build output, so nothing built on the NAS lands in the repo
# The container is removed after each run. The image is the official one from Docker Hub, pinned to the Rust
# version in engine/rust-toolchain.toml. Change both together.
set -eu
IMAGE=rust:1.100.1-slim-bookworm
HERE="$(cd "$(dirname "$0")/.." && pwd)"
CACHE="${ATLAS_CARGO_CACHE:-$HOME/.cache/atlas-desktop-client}"
[ -d "$HERE/engine" ] || { echo "nas-cargo: no engine/ folder in $HERE"; exit 1; }
mkdir -p "$CACHE/cargo" "$CACHE/target"
exec sudo -n docker run --rm --init \
  -u "$(id -u):$(id -g)" \
  -e HOME=/tmp -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/target \
  -v "$CACHE/cargo":/cargo -v "$CACHE/target":/target \
  -v "$HERE/engine":/work -w /work \
  "$IMAGE" cargo "$@"

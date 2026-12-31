#!/bin/bash
# Run cargo for engine/ on the NAS, inside a throwaway Rust container. With ATLAS_CRATE=shared, for shared/.
# The NAS has no Rust and no C compiler of its own (docs/PROJECT.md, section 9). On the Mac, use plain cargo.
#
#   tools/nas-cargo.sh test
#   ATLAS_CRATE=shared tools/nas-cargo.sh test
#   tools/nas-cargo.sh run -q -- verify tests/fixtures/tone-16-44.flac
#
# What it touches:
#   engine/                          mounted read-write (cargo writes Cargo.lock there). For shared/ the whole repo is,
#                                    because its tests read the pages and the pretend servers of the engine's tests
#   ~/.cache/atlas-desktop-client/   downloaded crates and build output, so nothing built on the NAS lands in the repo
# The container is removed after each run. The image is the official one from Docker Hub, pinned to the Rust
# version shared by the engine and app (see tools/rust-image.sh).
#
# What the container can't see:
#   - Any other folder on the NAS. A path outside engine/ does not exist in there.
#   - Settings in your shell, such as ND_URL. They are not passed in. Navidrome can't be reached from the NAS
#     shell in any case; `audio-probe ping` and `verify <song id>` are for the Mac.
#
# To check real music files, name a folder and it is mounted read-only at /music, with the network switched off
# for that run (build once without it first, so the crates are already downloaded):
#   ATLAS_MUSIC_DIR=/mnt/Main/media/Music/library tools/nas-cargo.sh run -q --release -- verify "/music/Artist/Album/01 Song.flac"
set -eu
HERE="$(cd "$(dirname "$0")/.." && pwd)"
IMAGE="$("$HERE/tools/rust-image.sh")"
CACHE="${ATLAS_CARGO_CACHE:-$HOME/.cache/atlas-desktop-client}"
[ -d "$HERE/engine" ] || { echo "nas-cargo: no engine/ folder in $HERE"; exit 1; }
mkdir -p "$CACHE/cargo" "$CACHE/target"
CACHE="$(cd "$CACHE" && pwd)"
MUSIC=()
if [ -n "${ATLAS_MUSIC_DIR:-}" ]; then
  [ -d "$ATLAS_MUSIC_DIR" ] || { echo "nas-cargo: ATLAS_MUSIC_DIR is not a folder: $ATLAS_MUSIC_DIR"; exit 1; }
  MUSIC=(--network none -e CARGO_NET_OFFLINE=true -v "$(cd "$ATLAS_MUSIC_DIR" && pwd)":/music:ro)
fi
FOLDER="$HERE/engine" WORK=/work BUILT="$CACHE/target"
case "${ATLAS_CRATE:-engine}" in
  engine) ;;
  shared) FOLDER="$HERE" WORK=/work/shared BUILT="$CACHE/target-shared"; mkdir -p "$BUILT" ;;
  *) echo "nas-cargo: ATLAS_CRATE is engine or shared, not $ATLAS_CRATE"; exit 1 ;;
esac
. "$HERE/tools/nas-gently.sh"
gently --label "atlas=$HERE" \
  -u "$(id -u):$(id -g)" \
  -e HOME=/tmp -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/target \
  -v "$CACHE/cargo":/cargo -v "$BUILT":/target \
  -v "$FOLDER":/work -w "$WORK" \
  "${MUSIC[@]}" \
  "$IMAGE" cargo "$@"

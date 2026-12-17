#!/bin/bash
# Remakes the .flac test files from the test signal in tests/common/mod.rs. NAS only: it uses Docker.
# Only needed when that signal changes, or the list of files (TONES and TONE_32 in tests/common/mod.rs, and the
# list below).
# The encoder is the reference one, `flac`, installed into a throwaway container.
# The new files replace the old ones only when all of them were made.
set -eu
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
IMAGE="$(sed -n 's/^IMAGE=//p' "$ROOT/tools/nas-cargo.sh")"
[ -n "$IMAGE" ] || { echo "make.sh: couldn't read IMAGE from tools/nas-cargo.sh"; exit 1; }
trap 'rm -rf "$HERE/raw"' EXIT

"$ROOT/tools/nas-cargo.sh" test --quiet --test make_fixtures -- --ignored
enc() { echo "flac --silent --force --no-padding --no-seektable --force-raw-format --endian=little --sign=signed --bps=$2 --sample-rate=$3 --channels=$4 -o raw/$1.flac raw/$1.raw"; }
sudo -n docker run --rm -v "$HERE":/f -w /f "$IMAGE" sh -c "
  apt-get update -qq >/dev/null && apt-get install -y -qq flac >/dev/null && flac --version &&
  $(enc tone-16-44 16 44100 2) && $(enc tone-24-96 24 96000 2) && $(enc tone-24-48-mono 24 48000 1) &&
  $(enc tone-32-48 32 48000 2);
  status=\$?; chown -R $(id -u):$(id -g) raw; exit \$status"
mv "$HERE"/raw/*.flac "$HERE"/
ls -l "$HERE"/*.flac

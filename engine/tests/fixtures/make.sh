#!/bin/bash
# Remakes the .flac test files from the test signal in tests/common/mod.rs. NAS only: it uses Docker.
# Only needed when that signal changes, or the list of files (TONES in tests/common/mod.rs, and the list below).
# The encoder is the reference one, `flac`, installed into a throwaway container.
set -eu
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
IMAGE=rust:1.100.1-slim-bookworm
"$ROOT/tools/nas-cargo.sh" test --quiet --test make_fixtures -- --ignored
enc() { echo "flac --silent --force --no-padding --no-seektable --force-raw-format --endian=little --sign=signed --bps=$2 --sample-rate=$3 --channels=$4 -o $1.flac raw/$1.raw"; }
sudo -n docker run --rm -v "$HERE":/f -w /f "$IMAGE" sh -c "
  apt-get update -qq >/dev/null && apt-get install -y -qq flac >/dev/null 2>&1 && flac --version &&
  $(enc tone-16-44 16 44100 2) && $(enc tone-24-96 24 96000 2) && $(enc tone-24-48-mono 24 48000 1) &&
  chown $(id -u):$(id -g) *.flac"
rm -rf "$HERE/raw"
ls -l "$HERE"/*.flac

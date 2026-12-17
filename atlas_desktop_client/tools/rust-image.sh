#!/usr/bin/env bash
# Select the Docker image used by the NAS checks and the fixture encoder.
set -eu
root="$(cd "$(dirname "$0")/.." && pwd)"

channel() {
  sed -nE 's/^[[:space:]]*channel[[:space:]]*=[[:space:]]*"([^"]+)".*$/\1/p' "$1"
}

engine="$(channel "$root/engine/rust-toolchain.toml")"
app="$(channel "$root/app/rust-toolchain.toml")"
if [[ ! "$engine" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ || "$app" != "$engine" ]]; then
  echo "Pin the same Rust release in engine/rust-toolchain.toml and app/rust-toolchain.toml" >&2
  exit 1
fi
printf 'rust:%s-slim-bookworm\n' "$engine"

#!/bin/bash
# How long the tabs and the Settings take from the press to the page, in the trial build, with the pretend server and as many
# songs as a real library has. No sound, and the window opens behind the others. About 45 seconds.
#   compare/clicks.sh [build/trial/ATLAS.app] [ms that the server takes for each answer]
set -euo pipefail
cd "$(dirname "$0")/.."
APP="${1:-$PWD/build/trial/ATLAS.app}" WORK="$(mktemp -d)" PROGRAM="$(ls "${1:-build/trial/ATLAS.app}/Contents/MacOS/" | head -1)"
mkfifo "$WORK/in"
PRETEND_ALBUMS=640 PRETEND_WAIT="${2:-0}" ../shared/target/release/examples/pretend build/songs < "$WORK/in" > "$WORK/address" 2>/dev/null &
SERVER=$!
exec 9> "$WORK/in"
OURS=""
finish() { [ -z "$OURS" ] || { kill "$OURS" 2>/dev/null || true; for _ in $(seq 30); do kill -0 "$OURS" 2>/dev/null || break; sleep 0.1; done; kill -9 "$OURS" 2>/dev/null || true; }; exec 9>&-; wait $SERVER 2>/dev/null || true; rm -rf "$WORK"; }
trap finish EXIT
until [ -s "$WORK/address" ]; do sleep 0.05; done
open -g -n "$APP" --env ATLAS_TRY="$(cat "$WORK/address")" --env ATLAS_TRY_FOLDER="$WORK/app" --env ATLAS_TRY_SHOWS=bar --env ATLAS_TRY_CLICKS="$WORK/said" --args -ApplePersistenceIgnoreState YES
for _ in $(seq 100); do OURS="$(pgrep -f "^$APP/Contents/MacOS/$PROGRAM" | head -1 || true)"; [ -n "$OURS" ] && break; sleep 0.1; done
for _ in $(seq 120); do [ -s "$WORK/said" ] && break; sleep 0.5; done
cat "$WORK/said"

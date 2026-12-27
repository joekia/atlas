#!/bin/bash
# Makes what was tried in ATLAS Canary the ATLAS in Applications. Nothing is built: it is the one that canary.sh built beside the
# Canary that is there, from the same commit.
#   swift/release.sh          Canary's version becomes ATLAS. The ATLAS before it is kept
#   swift/release.sh --back   the ATLAS before it is back
# ATLAS keeps its sign-in, settings and downloads. The first time, today's older app is moved aside (swift/install-mac.sh).
set -euo pipefail
cd "$(dirname "$0")"
APPS="${ATLAS_APPS:-/Applications}" KEEP="${ATLAS_KEEP:-$PWD/canary.noindex}"
say() { echo "release: $*"; }
stop() { say "$*" >&2; exit 1; }
from() { cat "$1/Contents/Resources/commit.txt" 2>/dev/null || true; }
case "${1:-}" in
  "")
    APP="$KEEP/ready/ATLAS.kept" COMMIT="$(from "$APPS/ATLAS Canary.app")"
    [ -n "$COMMIT" ] || stop "there is no ATLAS Canary in $APPS yet. Run swift/canary.sh first"
    [ "$(from "$APP")" = "$COMMIT" ] || stop "the ATLAS that is ready is not the version that Canary has. Run swift/canary.sh again"
    [ "$(from "$APPS/ATLAS.app")" != "$COMMIT" ] || { say "ATLAS is that version already (${COMMIT:0:7})"; exit 0; } ;;
  --back)
    APP="$KEEP/before/ATLAS.kept"
    [ -e "$APP" ] || stop "there is no ATLAS from before" ;;
  *) stop "say nothing, or --back" ;;
esac
ATLAS_BUILT="$APP" ATLAS_KEEP="$KEEP" ./install-mac.sh
NOW="$(from "$APPS/ATLAS.app")"
say "ATLAS is ${NOW:+at ${NOW:0:7} }now. Open it from Applications"

#!/bin/bash
# Undo flaskcopy1: puts beets' config back exactly as it was (import copy no, move yes) and restarts beets-flask.
# beets-flask will refuse to load again, as before.
set -u
BEETS=${STEP_BEETS:-/mnt/Main/apps/beets/config/beets}
BK="$BEETS/backups/flaskcopy1"
[ "$(id -u)" = 0 ] || [ -n "${STEP_TEST:-}" ] || { echo "Run this with sudo."; exit 1; }
[ -f "$BK/config.yaml" ] || { echo "No backup at $BK, so there's nothing to roll back."; exit 1; }
cat "$BK/config.yaml" > "$BEETS/config.yaml" && cmp -s "$BK/config.yaml" "$BEETS/config.yaml" \
  || { echo "STOP: couldn't restore beets' config. The backup is still at $BK."; exit 1; }
mv "$BK" "$BK.rolled-back-$(date +%Y%m%d-%H%M%S)"
docker restart ix-navidrome-beets-1 >/dev/null
echo "Rolled back: beets' import is copy no / move yes again (beets-flask will refuse to load, as before)."
echo "Done: rollback flaskcopy1"

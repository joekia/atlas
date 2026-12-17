#!/bin/bash
# Undo slskdscan1: put back the slskd.yml from before it (slskd.yml.before-slskdscan1, beside it). slskd reads the
# file again by itself and stops rescanning on its own; what it already scanned stays shared until the next rescan.
# Refuses if slskd.yml was changed after slskdscan1 went in. Nothing here prints the file (it holds an API key).
# Run with sudo.
set -u
DATA=${STEP_DATA:-/mnt/Main/apps/slskd/data}
C=${STEP_CONTAINER:-ix-slskd-slskd-1}
YML="$DATA/slskd.yml"
OLD="$DATA/slskd.yml.before-slskdscan1"
NEW="$DATA/slskd.yml.slskdscan1"
stop() { echo "STOP: $1"; echo "Nothing was changed."; exit 1; }

[ "$(id -u)" = 0 ] || [ -n "${STEP_TEST:-}" ] || stop "Run this with sudo."
[ -s "$OLD" ] && [ -s "$NEW" ] || stop "There's no slskdscan1 backup at $OLD, so slskdscan1 isn't installed."
cmp -s "$YML" "$NEW" || stop "$YML has changed since slskdscan1 was installed. Look at it first."
SINCE=$(date -u +%Y-%m-%dT%H:%M:%SZ)
cat "$OLD" > "$YML" && cmp -s "$OLD" "$YML" || { echo "STOP: couldn't put $YML back. The backup is still at $OLD."; exit 1; }
STAMP=$(date +%Y%m%d-%H%M%S)
mv "$OLD" "$OLD.undone-$STAMP"; mv "$NEW" "$NEW.undone-$STAMP"
SAID=""
for i in $(seq 1 30); do
  sleep 1
  SAID=$(docker logs --since "$SINCE" "$C" 2>&1 | grep -o -E 'Options updated successfully|Options \(re\)configuration rejected' | head -1)
  [ -n "$SAID" ] && break
done
echo "slskd's log: ${SAID:-nothing yet (it reads the file when it next starts)}"
echo "Undone: slskdscan1. slskd.yml is as it was; slskd rescans only when told to again."

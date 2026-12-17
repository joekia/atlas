#!/bin/bash
# Undo safety1: puts beets' config and beets-flask's config back exactly as they were and removes the snapshot tasks
# it added. Snapshots those tasks already took stay until you delete them (Storage, Snapshots).
set -u
BEETS=${STEP_BEETS:-/mnt/Main/apps/beets/config/beets}
BFCFG=${STEP_BF_CFG:-$(dirname "$BEETS")/beets-flask/config.yaml}
BK="$BEETS/backups/safety1"
[ "$(id -u)" = 0 ] || { echo "Run this with sudo."; exit 1; }
[ -d "$BK" ] || { echo "No backup at $BK, so there's nothing to roll back."; exit 1; }
cp "$BK/config.yaml" "$BEETS/config.yaml" && cp "$BK/beets-flask-config.yaml" "$BFCFG" || { echo "STOP: couldn't restore the configs. The backup is still at $BK."; exit 1; }
if [ -f "$BK/tasks.txt" ]; then
  while read -r id ds; do
    midclt call pool.snapshottask.delete "$id" >/dev/null 2>&1 && echo "Removed the snapshot task for $ds." || echo "Couldn't remove snapshot task $id ($ds); remove it in Data Protection, Periodic Snapshot Tasks."
  done < "$BK/tasks.txt"
fi
mv "$BK" "$BK.rolled-back-$(date +%Y%m%d-%H%M%S)"
docker restart ix-navidrome-beets-1 >/dev/null
echo "Rolled back: beets copies on import again and beets-flask previews Review and auto-imports Drop, as before."

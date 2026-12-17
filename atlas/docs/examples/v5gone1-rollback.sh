#!/bin/bash
# Undo v5gone1: puts back what it removed from Atlas's folder (the 0.5 app's pages, the old build's data folder, the
# old discography files), from backups/v5gone1/removed.tgz. Atlas 0.6.24 and later read none of it, so this only
# matters if you go back to an older Atlas, and an older Atlas rebuilds its data folder by itself anyway.
set -u
BEETS=${STEP_BEETS:-/mnt/Main/apps/beets/config/beets}
A="$BEETS/atlas"
BK="$BEETS/backups/v5gone1"
[ "$(id -u)" = 0 ] || [ -n "${STEP_TEST:-}" ] || { echo "Run this with sudo."; exit 1; }
[ -f "$BK/removed.tgz" ] && [ -f "$BK/removed.txt" ] || { echo "No archive at $BK, so there's nothing to put back."; exit 1; }
[ -d "$A" ] || { echo "STOP: can't find Atlas's folder at $A. Nothing was changed."; exit 1; }
for d in app app.prev data data.new data.old; do
  if grep -qx "$d" "$BK/removed.txt" && [ -e "$A/$d" ]; then
    echo "STOP: atlas/$d is there again, and this would mix the old files into it. Nothing was changed."
    exit 1
  fi
done
tar xzf "$BK/removed.tgz" -C "$A" --skip-old-files || { echo "STOP: couldn't unpack $BK/removed.tgz. The archive is still there."; exit 1; }
MISSING=0
while IFS= read -r f; do [ -e "$A/$f" ] || MISSING=$((MISSING + 1)); done < "$BK/removed.txt"
[ "$MISSING" = 0 ] || { echo "STOP: $MISSING of the removed files and folders did not come back. The archive is still at $BK."; exit 1; }
N=$(tar tzf "$BK/removed.tgz" | wc -l)
mv "$BK" "$BK.rolled-back-$(date +%Y%m%d-%H%M%S)"
echo "Put back: $N files and folders in atlas/ (the 0.5 app's pages, the old data folder, the old discography files)."
echo "Done: rollback v5gone1"

#!/bin/bash
# Undo slskdkey1: take Atlas's key out of slskd.yml (the lines between "# >>> atlas" and "# <<< atlas") and delete
# Atlas's copy (atlas/slskd.json). Everything else in slskd.yml stays as it is now. slskd reads the file again by
# itself; Atlas's Soulseek page then says it has no key. Nothing here prints a key. Run with sudo.
set -u
DATA=${STEP_DATA:-/mnt/Main/apps/slskd/data}
BEETS=${STEP_BEETS:-/mnt/Main/apps/beets/config/beets}
C=${STEP_CONTAINER:-ix-slskd-slskd-1}
YML="$DATA/slskd.yml"
OLD="$DATA/slskd.yml.before-slskdkey1"
NEW="$DATA/slskd.yml.slskdkey1"
KEYF="$BEETS/atlas/slskd.json"
stop() { echo "STOP: $1"; echo "Nothing was changed."; exit 1; }

[ "$(id -u)" = 0 ] || [ -n "${STEP_TEST:-}" ] || stop "Run this with sudo."
[ -f "$YML" ] || stop "Can't find $YML."
S=$(grep -c -E '^ *# >>> atlas \(slskdkey1' "$YML"); E=$(grep -c -x '      # <<< atlas' "$YML")
if [ "$S" = 0 ] && [ "$E" = 0 ]; then
  echo "slskd.yml has no Atlas key in it (already taken out, or deepcrate's rollback took it with its own block)."
else
  [ "$S" = 1 ] && [ "$E" = 1 ] || stop "$YML has Atlas's marker lines more or less than once. Look at it first."
  TMP="$DATA/slskd.yml.undo-slskdkey1"
  awk '/^ *# >>> atlas \(slskdkey1/ { skip = 1 } !skip { print } $0 == "      # <<< atlas" { skip = 0 }' "$YML" > "$TMP" \
    && [ "$(($(wc -l < "$YML") - $(wc -l < "$TMP")))" = 6 ] || { rm -f "$TMP"; stop "Couldn't prepare slskd.yml without Atlas's key."; }
  SINCE=$(date -u +%Y-%m-%dT%H:%M:%SZ)
  # cat into the file, not a copy over it: the file keeps its owner and permissions.
  cat "$TMP" > "$YML" && cmp -s "$TMP" "$YML" || { rm -f "$TMP"; echo "STOP: couldn't write $YML. Look at it first."; exit 1; }
  rm -f "$TMP"
  SAID=""
  for i in $(seq 1 30); do
    sleep 1
    SAID=$(docker logs --since "$SINCE" "$C" 2>&1 | grep -o -E 'Options updated successfully|Options \(re\)configuration rejected' | head -1)
    [ -n "$SAID" ] && break
  done
  echo "Took Atlas's key out of $YML. slskd's log: ${SAID:-nothing yet (it reads the file when it next starts)}"
fi
rm -f "$KEYF" && echo "Deleted $KEYF."
STAMP=$(date +%Y%m%d-%H%M%S)
[ -e "$OLD" ] && mv "$OLD" "$OLD.undone-$STAMP"
[ -e "$NEW" ] && mv "$NEW" "$NEW.undone-$STAMP"
echo "Undone: slskdkey1. Atlas has no key for slskd now; its Soulseek page says so."

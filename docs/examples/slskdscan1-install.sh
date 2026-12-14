#!/bin/bash
# Make slskd rescan the folders it shares once a day (/mnt/Main/apps/slskd/data/slskd.yml).
# - slskd only rescanned when told to, and nothing told it to after Nov 19, 2026: it kept offering the library as it
#   was that day (538 files) and the old copies of albums replaced since, which time out when someone downloads them.
# - Adds shares.cache.retention: 1440 to the end of slskd.yml. slskd reads the file again by itself (nothing restarts)
#   and then checks every hour: when its last scan is more than a day old, it scans again. The first scan comes within
#   the hour. Folders starting with a dot (Doctor's .doctor-trash) are skipped by slskd's scan.
# - slskd.yml holds the API key deepcrate uses, so nothing here prints it, and the backup stays beside it in slskd's
#   own folder (slskd.yml.before-slskdscan1). Rollback in the beets folder: scripts/rollback-slskdscan1.sh.
# - Reads back: slskd's log says it took the new setting. If it refuses it, the old file goes back.
# Run with sudo. Nothing changes unless every check passes.
set -u
DATA=${STEP_DATA:-/mnt/Main/apps/slskd/data}
BEETS=${STEP_BEETS:-/mnt/Main/apps/beets/config/beets}
C=${STEP_CONTAINER:-ix-slskd-slskd-1}
WAS=${STEP_WAS:-42ad15b4e04f2dfcc98fbff784b3a0eff837d7293cd7b2acec9caeff51109ab1}
MINUTES=${STEP_MINUTES:-1440}
YML="$DATA/slskd.yml"
OLD="$DATA/slskd.yml.before-slskdscan1"
NEW="$DATA/slskd.yml.slskdscan1"
UNDO="$BEETS/scripts/rollback-slskdscan1.sh"
HERE=$(cd "$(dirname "$0")" && pwd)
stop() { echo "STOP: $1"; echo "Nothing was changed."; exit 1; }
sha() { sha256sum "$1" 2>/dev/null | cut -c1-64; }

[ "$(id -u)" = 0 ] || [ -n "${STEP_TEST:-}" ] || stop "Run this with sudo."
[ -e "$OLD" ] && { echo "Already installed (backup is at $OLD). Undo: sudo bash $UNDO"; exit 0; }
[ -s "$HERE/rollback.sh" ] || stop "rollback.sh is missing from the package."
[ -d "$BEETS/scripts" ] || stop "Can't find $BEETS/scripts."
[ -f "$YML" ] || stop "Can't find $YML."
[ "$(sha "$YML")" = "$WAS" ] || stop "$YML isn't the version this was made for (it has been changed). Look at it first."
grep -q '^shares:' "$YML" && stop "$YML already has a shares: section."
[ "$(tail -c1 "$YML" | od -An -c | tr -d ' ')" = '\n' ] || stop "$YML doesn't end with a new line."
docker ps --format '{{.Names}}' | grep -qx "$C" || stop "slskd's container ($C) isn't running, so it couldn't check the new setting."
docker exec "$C" grep -q -a 'share-cache-retention' /slskd/slskd || stop "This slskd has no share-cache-retention setting."
echo "Checks passed: slskd.yml is the version this was made for, and this slskd has the rescan setting."

cp -a "$YML" "$OLD" && [ "$(sha "$OLD")" = "$WAS" ] || { rm -f "$OLD"; stop "Couldn't make the backup at $OLD."; }
{ cat "$OLD"; printf '\n# slskdscan1: rescan the shared folders when the last scan is more than a day old (slskd checks every hour).\n'
  printf 'shares:\n  cache:\n    retention: %s\n' "$MINUTES"; } > "$NEW" && chown --reference="$OLD" "$NEW" && chmod --reference="$OLD" "$NEW" \
  || { rm -f "$OLD" "$NEW"; stop "Couldn't prepare the new file."; }
back() { cat "$OLD" > "$YML"; }
cp "$HERE/rollback.sh" "$UNDO" && chmod 755 "$UNDO" || { rm -f "$OLD" "$NEW" "$UNDO"; stop "Couldn't save the rollback script."; }
SINCE=$(date -u +%Y-%m-%dT%H:%M:%SZ)
# cat into the file, not a copy over it: the file keeps its owner and permissions.
cat "$NEW" > "$YML" && cmp -s "$NEW" "$YML" || { back; rm -f "$OLD" "$NEW" "$UNDO"; stop "Couldn't write $YML (old file put back)."; }
echo "Installed: shares.cache.retention: $MINUTES at the end of $YML. Backup: $OLD"

SAID=""
for i in $(seq 1 30); do
  sleep 1
  SAID=$(docker logs --since "$SINCE" "$C" 2>&1 | grep -o -E 'Options updated successfully|Options \(re\)configuration rejected' | head -1)
  [ -n "$SAID" ] && break
done
if [ "$SAID" = "Options updated successfully" ]; then
  echo "Read back: slskd took the new setting (its log: \"Options updated successfully\")."
else
  back; mv "$OLD" "$OLD.failed-$(date +%Y%m%d-%H%M%S)"; rm -f "$NEW" "$UNDO"
  echo "FAILED: slskd didn't take the new setting, so the old slskd.yml is back."
  echo "  slskd's log since the change:"; docker logs --since "$SINCE" "$C" 2>&1 | grep -E 'Options|Invalid|Shares|Cache|Retention' | head -8 | sed 's/^/    /'
  exit 1
fi
echo "slskd checks every hour, so its first rescan comes within the hour; after that, about once a day."
echo "Done: slskdscan1. Undo: sudo bash $UNDO"

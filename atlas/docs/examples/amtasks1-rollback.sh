#!/bin/bash
# Undo amtasks1: take back atlas_ro's SELECT on AudioMuse's task_status table. Doctor then goes back to swapping the
# mood playlists right after AudioMuse refreshes them. Run with sudo.
set -u
BEETS=${STEP_BEETS:-/mnt/Main/apps/beets/config/beets}
PG=${STEP_PG:-audiomuse-postgres}
ROLE=atlas_ro
TABLE=public.task_status
BK="$BEETS/backups/amtasks1"
q() { docker exec "$PG" sh -c 'psql -X -v ON_ERROR_STOP=1 -U "$POSTGRES_USER" -d "${POSTGRES_DB:-$POSTGRES_USER}" -At -c "$1"' sh "$1"; }

[ "$(id -u)" = 0 ] || { echo "STOP: Run this with sudo."; exit 1; }
[ -e "$BK" ] || { echo "STOP: amtasks1 isn't installed (no $BK). Nothing was changed."; exit 1; }
q "revoke select on table $TABLE from $ROLE" >/dev/null || { echo "FAILED: the REVOKE didn't go through."; exit 1; }
[ "$(q "select has_table_privilege('$ROLE', '$TABLE', 'select')")" = f ] || { echo "FAILED: $ROLE can still read $TABLE."; exit 1; }
mv "$BK" "$BK.rolled-back-$(date +%Y%m%d-%H%M%S)"
echo "Rolled back amtasks1: $ROLE can't read $TABLE any more."

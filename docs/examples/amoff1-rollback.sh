#!/bin/bash
# Undo amoff1: AudioMuse's weekly Clustering task goes back to what it was, and the mixes are made again with the songs
# they had. Doctor gives them their readable names within ten seconds. Run with sudo.
set -u
BEETS=${STEP_BEETS:-/mnt/Main/apps/beets/config/beets}
PG=${STEP_PG:-audiomuse-postgres}
DOCTOR=${STEP_DOCTOR:-ix-navidrome-doctor-1}
BK="$BEETS/backups/amoff1"
q() { docker exec "$PG" sh -c 'psql -X -q -v ON_ERROR_STOP=1 -U "$POSTGRES_USER" -d "${POSTGRES_DB:-$POSTGRES_USER}" -At -c "$1"' sh "$1"; }

[ "$(id -u)" = 0 ] || { echo "STOP: Run this with sudo."; exit 1; }
[ -f "$BK/mixes.json" ] || { echo "STOP: amoff1 isn't installed (no $BK). Nothing was changed."; exit 1; }
WAS=$([ "$(cat "$BK/clustering-was.txt")" = t ] && echo true || echo false)
q "update cron set enabled = $WAS where task_type = 'clustering'" >/dev/null || { echo "FAILED: AudioMuse's task couldn't be changed."; exit 1; }
docker exec -i "$DOCTOR" /venv/bin/python -c "$(cat "$BK/amoff1-lists.py")" restore < "$BK/mixes.json" || { echo "FAILED: not every mix could be made again. Run this once more."; exit 1; }
mv "$BK" "$BK.rolled-back-$(date +%Y%m%d-%H%M%S)"
echo "Rolled back amoff1."

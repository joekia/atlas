#!/bin/bash
# No more AudioMuse playlists (Joey, Dec 22, 2026: "disable AudioMuse playlists (too much bloat)").
# - Switches off AudioMuse's weekly "Clustering" task, the one that makes the mixes. One value in its cron table.
#   Its weekly "Analysis" stays on: the sound map, the songs' keys and autoplay live on it.
# - Deletes the mixes that are there now from Navidrome: only the ones on Doctor's own list, never one Joey renamed.
# - Saves the task as it was and every mix with its songs to backups/amoff1/, and installs scripts/rollback-amoff1.sh.
# Run with sudo. Nothing changes unless every check passes.
set -u
BEETS=${STEP_BEETS:-/mnt/Main/apps/beets/config/beets}
PG=${STEP_PG:-audiomuse-postgres}
DOCTOR=${STEP_DOCTOR:-ix-navidrome-doctor-1}
BK="$BEETS/backups/amoff1"
HERE=$(cd "$(dirname "$0")" && pwd)
stop() { echo "STOP: $1"; echo "Nothing was changed."; exit 1; }
q() { docker exec "$PG" sh -c 'psql -X -q -v ON_ERROR_STOP=1 -U "$POSTGRES_USER" -d "${POSTGRES_DB:-$POSTGRES_USER}" -At -c "$1"' sh "$1"; }
lists() { docker exec -i "$DOCTOR" /venv/bin/python -c "$(cat "$HERE/amoff1-lists.py")" "$1"; }

[ "$(id -u)" = 0 ] || stop "Run this with sudo."
[ -e "$BK" ] && { echo "Already installed (marker at $BK). Undo: sudo bash $BEETS/scripts/rollback-amoff1.sh"; exit 0; }
[ -d "$BEETS/scripts" ] || stop "Can't find beets' scripts folder at $BEETS/scripts."
for f in amoff1-rollback.sh amoff1-lists.py; do [ -f "$HERE/$f" ] || stop "$f is missing next to this script."; done
for c in "$PG" "$DOCTOR"; do [ "$(docker inspect -f '{{.State.Running}}' "$c" 2>/dev/null)" = true ] || stop "The $c container isn't running."; done
[ "$(q "select count(*) from cron where task_type = 'clustering'")" = 1 ] || stop "AudioMuse doesn't have exactly one Clustering task."
WAS=$(q "select enabled from cron where task_type = 'clustering'") || stop "Couldn't read AudioMuse's Clustering task."
OTHERS=$(q "select id, task_type, cron_expr, enabled from cron where task_type <> 'clustering' order by id") || stop "Couldn't read AudioMuse's other tasks."
SAVED=$(lists save </dev/null) || stop "Couldn't read the mixes from Navidrome."
N=$(echo "$SAVED" | python3 -I -c 'import json,sys; print(len(json.load(sys.stdin)))') || stop "The list of mixes can't be read."
echo "Checks passed. Clustering is $([ "$WAS" = t ] && echo on || echo off), and there are $N mixes."

mkdir -p "$BK" || stop "Couldn't make $BK."
echo "$WAS" > "$BK/clustering-was.txt"
echo "$SAVED" > "$BK/mixes.json"
cp "$HERE/amoff1-lists.py" "$BK/" && cp "$HERE/amoff1-rollback.sh" "$BEETS/scripts/rollback-amoff1.sh" || { rm -rf "$BK"; stop "Couldn't write the backup."; }
fail() { echo "FAILED: $1"; echo "Undo what was done: sudo bash $BEETS/scripts/rollback-amoff1.sh"; exit 1; }
q "update cron set enabled = false where task_type = 'clustering'" >/dev/null || fail "AudioMuse's task couldn't be switched off."
[ "$(q "select enabled from cron where task_type = 'clustering'")" = f ] || fail "read back: Clustering is still on."
[ "$(q "select id, task_type, cron_expr, enabled from cron where task_type <> 'clustering' order by id")" = "$OTHERS" ] || fail "read back: another task changed."
lists delete < "$BK/mixes.json" || fail "not every mix could be deleted."
echo "Read back: Clustering is off, AudioMuse's other tasks are as they were."
echo "Done: amoff1. Undo: sudo bash $BEETS/scripts/rollback-amoff1.sh"

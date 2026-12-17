#!/bin/bash
# Let Atlas see when AudioMuse is clustering: give Atlas's read-only AudioMuse user (atlas_ro) SELECT on AudioMuse's
# task_status table, the same way it already reads score, embedding, track_server_map and map_projection_data.
# Doctor 2.15 asks Atlas whether a clustering run is going, and renames the mood playlists back to their AudioMuse
# names just before AudioMuse's own cleanup deletes them.
# - One GRANT SELECT on one table. No other privilege, role or table changes.
# - Writes the grants atlas_ro had before to backups/amtasks1/, and installs scripts/rollback-amtasks1.sh.
# - Reads back that atlas_ro can now read task_status and still can't write it.
# Run with sudo. Nothing changes unless every check passes.
set -u
BEETS=${STEP_BEETS:-/mnt/Main/apps/beets/config/beets}
PG=${STEP_PG:-audiomuse-postgres}
ROLE=atlas_ro
TABLE=public.task_status
BK="$BEETS/backups/amtasks1"
HERE=$(cd "$(dirname "$0")" && pwd)
stop() { echo "STOP: $1"; echo "Nothing was changed."; exit 1; }
q() { docker exec "$PG" sh -c 'psql -X -v ON_ERROR_STOP=1 -U "$POSTGRES_USER" -d "${POSTGRES_DB:-$POSTGRES_USER}" -At -c "$1"' sh "$1"; }

[ "$(id -u)" = 0 ] || stop "Run this with sudo."
[ -e "$BK" ] && { echo "Already installed (marker at $BK). Undo: sudo bash $BEETS/scripts/rollback-amtasks1.sh"; exit 0; }
[ -d "$BEETS/scripts" ] || stop "Can't find beets' scripts folder at $BEETS/scripts."
[ -f "$HERE/amtasks1-rollback.sh" ] || stop "amtasks1-rollback.sh is missing next to this script."
[ "$(docker inspect -f '{{.State.Running}}' "$PG" 2>/dev/null)" = true ] || stop "The $PG container isn't running."
[ "$(q "select to_regclass('$TABLE') is not null")" = t ] || stop "AudioMuse's database has no $TABLE table."
[ "$(q "select count(*) from pg_roles where rolname = '$ROLE'")" = 1 ] || stop "There's no $ROLE role in AudioMuse's database."
[ "$(q "select rolsuper or rolcreaterole or rolcreatedb from pg_roles where rolname = '$ROLE'")" = f ] \
  || stop "$ROLE has more than read rights (superuser or create). Look before changing anything."
[ "$(q "select has_table_privilege('$ROLE', '$TABLE', 'select')")" = t ] \
  && { echo "$ROLE can already read $TABLE. Nothing to do."; exit 0; }
[ "$(q "select has_table_privilege('$ROLE', '$TABLE', 'insert,update,delete,truncate')")" = f ] \
  || stop "$ROLE can already write $TABLE. Look before changing anything."
BEFORE=$(q "select table_name || ' ' || privilege_type from information_schema.role_table_grants where grantee = '$ROLE' order by 1") \
  || stop "Couldn't read $ROLE's current grants."
echo "Checks passed. $ROLE reads: $(echo "$BEFORE" | awk '{print $1}' | sort -u | tr '\n' ' ')"

mkdir -p "$BK" || stop "Couldn't make $BK."
echo "$BEFORE" > "$BK/grants-before.txt"
fail() { echo "FAILED: $1"; echo "Undo what was done: sudo bash $HERE/amtasks1-rollback.sh"; exit 1; }
q "grant select on table $TABLE to $ROLE" >/dev/null || fail "the GRANT didn't go through."
[ "$(q "select has_table_privilege('$ROLE', '$TABLE', 'select')")" = t ] || fail "read back: $ROLE still can't read $TABLE."
[ "$(q "select has_table_privilege('$ROLE', '$TABLE', 'insert,update,delete,truncate')")" = f ] || fail "read back: $ROLE can write $TABLE."
cp "$HERE/amtasks1-rollback.sh" "$BEETS/scripts/rollback-amtasks1.sh" || fail "couldn't install the rollback script."
echo "Read back: $ROLE can read $TABLE, and can't write it."
echo "Done: amtasks1. Undo: sudo bash $BEETS/scripts/rollback-amtasks1.sh"

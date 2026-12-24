#!/bin/bash
# What "Talk a vibe" (vibe1) needs besides Atlas's own files. Joey, Dec 23, 2026, asked "May I give Atlas read-only access
# to it in AudioMuse's database?": "Yes, read only".
# - One GRANT SELECT on one more table, clap_embedding (what each song sounds like, as numbers), for Atlas's read-only
#   AudioMuse user atlas_ro. It reads score, embedding, track_server_map, map_projection_data and task_status already.
# - The word half of AudioMuse's own model goes to atlas/vibe/model/ (240 MB), taken out of AudioMuse's image on this
#   NAS, in a container without a network. Nothing is downloaded. Checked against known checksums.
# - Writes the grants atlas_ro had before to backups/vibemodel1/, and installs scripts/rollback-vibemodel1.sh.
# - Reads back that atlas_ro can now read the table and still can't write it.
# Run with sudo. Nothing changes unless every check passes.
set -u
BEETS=${STEP_BEETS:-/mnt/Main/apps/beets/config/beets}
PG=${STEP_PG:-audiomuse-postgres}
AM=${STEP_AM:-audiomuse-worker}
ROLE=atlas_ro
TABLE=public.clap_embedding
BK="$BEETS/backups/vibemodel1"
TO="$BEETS/atlas/vibe/model"
HERE=$(cd "$(dirname "$0")" && pwd)
TMP=
stop() { [ -n "$TMP" ] && rm -rf "$TMP"; echo "STOP: $1"; echo "Nothing was changed."; exit 1; }
q() { docker exec "$PG" sh -c 'psql -X -v ON_ERROR_STOP=1 -U "$POSTGRES_USER" -d "${POSTGRES_DB:-$POSTGRES_USER}" -At -c "$1"' sh "$1"; }
SUMS="5ad0987891614f3c0f33568537c65546b4e5ad22fa31a9997a5c863b291a087c  words.bin
9e7f63c2d15d666b52e21d250d2e513b87c9b713cfa6987a82ed89e5e6e50655  vocab.json
1ce1664773c50f3e0cc8842619a93edc4624525b728b188a9e0be33b7726adc5  merges.txt
68847e1ba8cd96b0c19625fb403cc05bdd5fb5859300489e062d4894f5f9fc45  words.json"

[ "$(id -u)" = 0 ] || stop "Run this with sudo."
[ -e "$BK" ] && { echo "Already installed (marker at $BK). Undo: sudo bash $BEETS/scripts/rollback-vibemodel1.sh"; exit 0; }
[ -d "$BEETS/scripts" ] && [ -d "$BEETS/atlas" ] || stop "Can't find beets' scripts and atlas folders in $BEETS."
[ -e "$TO" ] && stop "$TO is there already. Look before changing anything."
for f in vibemodel1-rollback.sh vibemodel1-words.py; do [ -f "$HERE/$f" ] || stop "$f is missing next to this script."; done
[ "$(docker inspect -f '{{.State.Running}}' "$PG" 2>/dev/null)" = true ] || stop "The $PG container isn't running."
IMAGE=$(docker inspect -f '{{.Image}}' "$AM" 2>/dev/null) && [ -n "$IMAGE" ] || stop "Can't find AudioMuse's container $AM."
[ "$(q "select to_regclass('$TABLE') is not null")" = t ] || stop "AudioMuse's database has no $TABLE table."
[ "$(q "select count(*) from pg_roles where rolname = '$ROLE'")" = 1 ] || stop "There's no $ROLE role in AudioMuse's database."
[ "$(q "select rolsuper or rolcreaterole or rolcreatedb from pg_roles where rolname = '$ROLE'")" = f ] \
  || stop "$ROLE has more than read rights (superuser or create). Look before changing anything."
[ "$(q "select has_table_privilege('$ROLE', '$TABLE', 'insert,update,delete,truncate')")" = f ] \
  || stop "$ROLE can already write $TABLE. Look before changing anything."
BEFORE=$(q "select table_name || ' ' || privilege_type from information_schema.role_table_grants where grantee = '$ROLE' order by 1") \
  || stop "Couldn't read $ROLE's current grants."
FREE=$(df -Pk "$BEETS/atlas" | awk 'NR==2 {print $4}')
[ "${FREE:-0}" -gt 1048576 ] || stop "Less than 1 GB free at $BEETS/atlas."
TMP=$(mktemp -d "$BEETS/atlas/.vibemodel1.XXXXXX") || stop "Couldn't make a folder in $BEETS/atlas."
docker run --rm --network none --user 0:0 --entrypoint python3 -v "$HERE/vibemodel1-words.py:/words.py:ro" -v "$TMP:/out" "$IMAGE" /words.py \
  || stop "The model couldn't be read out of AudioMuse's image."
(cd "$TMP" && echo "$SUMS" | sha256sum -c --quiet) || stop "The model isn't the one this was tried with. AudioMuse may have a newer one."
echo "Checks passed. $ROLE reads: $(echo "$BEFORE" | awk '{print $1}' | sort -u | tr '\n' ' ')"

mkdir -p "$BK" || stop "Couldn't make $BK."
echo "$BEFORE" > "$BK/grants-before.txt"
fail() { echo "FAILED: $1"; echo "Undo what was done: sudo bash $HERE/vibemodel1-rollback.sh"; exit 1; }
OWNER=$(stat -c '%u:%g' "$BEETS/atlas")
mkdir -p "$BEETS/atlas/vibe" && mv "$TMP" "$TO" && chown -R "$OWNER" "$BEETS/atlas/vibe" || fail "the model couldn't be put at $TO."
[ "$(q "select has_table_privilege('$ROLE', '$TABLE', 'select')")" = t ] || q "grant select on table $TABLE to $ROLE" >/dev/null || fail "the GRANT didn't go through."
[ "$(q "select has_table_privilege('$ROLE', '$TABLE', 'select')")" = t ] || fail "read back: $ROLE still can't read $TABLE."
[ "$(q "select has_table_privilege('$ROLE', '$TABLE', 'insert,update,delete,truncate')")" = f ] || fail "read back: $ROLE can write $TABLE."
cp "$HERE/vibemodel1-rollback.sh" "$BEETS/scripts/rollback-vibemodel1.sh" || fail "couldn't install the rollback script."
echo "Read back: $ROLE can read $TABLE, and can't write it. The model is at $TO ($(du -sh --apparent-size "$TO" | cut -f1))."
echo "Done: vibemodel1. Undo: sudo bash $BEETS/scripts/rollback-vibemodel1.sh"

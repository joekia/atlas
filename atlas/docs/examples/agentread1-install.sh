#!/bin/bash
# Give the agent account (Claude Code on the NAS) read-only access to beets' config folder, so it can run the
# read-only checks (fingerprint, library.db lookups, logs) itself.
# - Adds one "read" entry for agent to every folder and file under beets' config folder, and a "pass through" entry
#   (no listing) on the folder above it. New files get the read entry by inheritance.
# - Nothing else in any ACL changes: no entries are replaced or removed, no owners or modes change.
# - agent gets no write access anywhere here; the install checks that and stops if it could write.
# - Snapshots both datasets first (agentread1-before), as a backup of the ACLs.
# Run with sudo. Nothing changes unless every check passes.
set -u
BEETS=${STEP_BEETS:-/mnt/Main/apps/beets/config/beets}
CONFIG=$(dirname "$BEETS")
U=${STEP_USER:-agent}
TEST=${STEP_TEST:-}
SNAP=agentread1-before
BK="$BEETS/backups/agentread1"
DIR_ACE="user:$U:r-x---a-R-c---:fd-----:allow"
FILE_ACE="user:$U:r-----a-R-c---:-------:allow"
PASS_ACE="user:$U:--x---a-R-c---:-------:allow"
HERE=$(cd "$(dirname "$0")" && pwd)
LOG=$(mktemp)
stop() { rm -f "$LOG"; echo "STOP: $1"; echo "Nothing was changed."; exit 1; }
as_user() { if [ -n "$TEST" ]; then return 1; fi; sudo -u "$U" "$@"; }

if [ -z "$TEST" ]; then [ "$(id -u)" = 0 ] || stop "Run this with sudo."; fi
[ -e "$BK" ] && { rm -f "$LOG"; echo "Already installed (marker at $BK). Undo: sudo bash $BEETS/scripts/rollback-agentread1.sh"; exit 0; }
[ -d "$BEETS" ] || stop "Can't find beets' config folder at $BEETS."
[ -f "$HERE/rollback.sh" ] || stop "rollback.sh is missing from the package."
command -v nfs4xdr_setfacl >/dev/null && command -v nfs4xdr_getfacl >/dev/null || stop "nfs4xdr_setfacl isn't here."
id "$U" >/dev/null 2>&1 || stop "There's no user called $U."
[ "$(id -u "$U")" -ge 1000 ] || stop "$U has a system user id ($(id -u "$U")); expected a normal account."
for g in builtin_administrators builtin_users apps root wheel; do
  id -nG "$U" | tr ' ' '\n' | grep -qx "$g" && stop "$U is in the $g group; it should only be in its own group."
done
nfs4xdr_getfacl "$BEETS" >/dev/null 2>&1 || stop "$BEETS doesn't have NFSv4 ACLs."
nfs4xdr_getfacl "$BEETS" | grep -q "user:$U:" && stop "$BEETS already has an entry for $U. Look before changing anything."
nfs4xdr_getfacl "$CONFIG" | grep -q "user:$U:" && stop "$CONFIG already has an entry for $U. Look before changing anything."
nfs4xdr_setfacl --test -a "$DIR_ACE" "$BEETS" >/dev/null 2>&1 || stop "nfs4xdr_setfacl rejected the test entry."
as_user test -r "$BEETS/library.db" && stop "$U can already read library.db, so something else gives it access. Look first."
DS_BEETS=$(df --output=source "$BEETS" 2>/dev/null | tail -1)
DS_CONFIG=$(df --output=source "$CONFIG" 2>/dev/null | tail -1)
if [ -z "$TEST" ]; then
  zfs list -H -o name "$DS_BEETS" >/dev/null 2>&1 || stop "Can't find the ZFS dataset for $BEETS."
  zfs list -H -o name "$DS_CONFIG" >/dev/null 2>&1 || stop "Can't find the ZFS dataset for $CONFIG."
  [ -n "$(zfs list -H -o name -r "$DS_BEETS" | sed 1d)" ] && stop "$DS_BEETS has child datasets; this package expects none."
  zfs list -H -t snapshot -o name "$DS_BEETS@$SNAP" >/dev/null 2>&1 && stop "Snapshot $DS_BEETS@$SNAP already exists."
fi
TOTAL=$(find "$BEETS" -xdev \( -type d -o -type f \) | wc -l | tr -d ' ')
echo "Checks passed. $TOTAL folders and files under $BEETS."

if [ -z "$TEST" ]; then
  if [ "$DS_CONFIG" = "$DS_BEETS" ]; then zfs snapshot "$DS_BEETS@$SNAP"; else zfs snapshot "$DS_CONFIG@$SNAP" "$DS_BEETS@$SNAP"; fi \
    || stop "Couldn't take the snapshots."
  echo "Snapshot: $DS_BEETS@$SNAP (and $DS_CONFIG@$SNAP)"
fi

# From here on things change; a failure prints what to do instead of "Nothing was changed".
fail() { echo "FAILED: $1"; echo "Undo what was added: sudo bash $HERE/rollback.sh"; rm -f "$LOG"; exit 1; }
nfs4xdr_setfacl -a "$PASS_ACE" "$CONFIG" >>"$LOG" 2>&1 || fail "couldn't add the pass-through entry on $CONFIG."
find "$BEETS" -xdev -type d -exec nfs4xdr_setfacl -a "$DIR_ACE" {} + >>"$LOG" 2>&1
find "$BEETS" -xdev -type f -exec nfs4xdr_setfacl -a "$FILE_ACE" {} + >>"$LOG" 2>&1
mkdir -p "$BEETS/scripts" "$BK" || fail "couldn't make $BK."
cp "$HERE/rollback.sh" "$BEETS/scripts/rollback-agentread1.sh" || fail "couldn't copy the rollback script."
date -u +%Y-%m-%dT%H:%M:%SZ > "$BK/installed"

# Read back: every folder and file now has a read entry for agent (files that vanished meanwhile don't count).
MISSING=$(find "$BEETS" -xdev \( -type d -o -type f \) -print0 | while IFS= read -r -d '' f; do
  nfs4xdr_getfacl "$f" 2>/dev/null | grep -qE "user:$U:r-[-x]---a-R-c---:" || { [ -e "$f" ] && echo "$f"; }
done)
if [ -n "$MISSING" ]; then
  echo "$MISSING" | head -5
  fail "$(echo "$MISSING" | wc -l | tr -d ' ') item(s) didn't get the entry."
fi
nfs4xdr_getfacl "$CONFIG" | grep -q "$PASS_ACE" || fail "the pass-through entry on $CONFIG didn't read back."
echo "Read back: all $TOTAL items have $U's read entry."

if [ -z "$TEST" ]; then
  as_user test -r "$BEETS/library.db" || fail "$U still can't read library.db."
  as_user head -c 16 "$BEETS/library.db" >/dev/null || fail "$U can't read library.db's contents."
  as_user ls "$BEETS/scripts" >/dev/null || fail "$U can't list scripts/."
  if as_user touch "$BEETS/.agentread1-writetest" 2>/dev/null; then rm -f "$BEETS/.agentread1-writetest"; fail "$U could WRITE in $BEETS."; fi
  if as_user ls "$CONFIG" >/dev/null 2>&1; then echo "Note: $U can list $CONFIG (something else allows it)."; fi
  echo "Checked as $U: reads library.db and scripts/, can't write in $BEETS."
fi
rm -f "$LOG"
echo "Undo: sudo bash $BEETS/scripts/rollback-agentread1.sh"
echo "Done: agentread1"

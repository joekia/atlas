#!/bin/bash
# Undo agentread1: removes agent's read and pass-through entries (and entries inherited from them) from beets'
# config folder and the folder above it. Every other ACL entry stays as it is. The agentread1-before snapshots stay
# until you delete them (Datasets, Snapshots).
set -u
BEETS=${STEP_BEETS:-/mnt/Main/apps/beets/config/beets}
CONFIG=$(dirname "$BEETS")
U=${STEP_USER:-agent}
BK="$BEETS/backups/agentread1"
if [ -z "${STEP_TEST:-}" ]; then [ "$(id -u)" = 0 ] || { echo "Run this with sudo."; exit 1; }; fi
command -v nfs4xdr_setfacl >/dev/null || { echo "STOP: nfs4xdr_setfacl isn't here. Nothing was changed."; exit 1; }
strip() {
  nfs4xdr_getfacl "$1" 2>/dev/null | sed -n "s/^ *\(user:$U:$2:[^:]*:allow\)$/\1/p" | while read -r e; do
    nfs4xdr_setfacl -x "$e" "$1" >/dev/null 2>&1 || echo "Couldn't remove $e from $1"
  done
}
strip "$CONFIG" '--x---a-R-c---'
find "$BEETS" -xdev \( -type d -o -type f \) -print0 | while IFS= read -r -d '' f; do strip "$f" 'r-[-x]---a-R-c---'; done
LEFT=$(find "$BEETS" -xdev \( -type d -o -type f \) -print0 | while IFS= read -r -d '' f; do
  nfs4xdr_getfacl "$f" 2>/dev/null | grep -qE "user:$U:r-[-x]---a-R-c---:" && echo "$f"; done | wc -l | tr -d ' ')
[ "$LEFT" = 0 ] || { echo "STOP: $LEFT item(s) still have agent's read entry. Run this again, or paste this output."; exit 1; }
[ -d "$BK" ] && mv "$BK" "$BK.rolled-back-$(date +%Y%m%d-%H%M%S)"
echo "Rolled back: $U has no read access to $BEETS any more."

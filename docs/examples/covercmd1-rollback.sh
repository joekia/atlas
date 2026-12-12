#!/bin/bash
# Undo covercmd1: put back the fixcover.sh and fixanimcover.sh from before it (in backups/covercmd1). They call
# cover_check.py, static_cover.py and cover_upgrade.py in the beets folder, which are all still there.
# Refuses if either file was changed after covercmd1 went in. Run with sudo.
set -u
BEETS=${STEP_BEETS:-/mnt/Main/apps/beets/config/beets}
ND=${STEP_ND:-/mnt/Main/apps/navidrome}
BK="$BEETS/backups/covercmd1"
stop() { echo "STOP: $1"; echo "Nothing was changed."; exit 1; }

[ "$(id -u)" = 0 ] || [ -n "${STEP_TEST:-}" ] || stop "Run this with sudo."
[ -s "$BK/fixcover.sh" ] && [ -s "$BK/fixanimcover.sh" ] || stop "There's no covercmd1 backup at $BK, so covercmd1 isn't installed."
for f in fixcover.sh fixanimcover.sh; do
  cmp -s "$ND/$f" "$BK/new/$f" || stop "$ND/$f has changed since covercmd1 was installed. Look at it first."
done
for f in fixcover.sh fixanimcover.sh; do
  cat "$BK/$f" > "$ND/$f" && cmp -s "$BK/$f" "$ND/$f" || { echo "STOP: couldn't put $ND/$f back. The backup is still at $BK."; exit 1; }
done
mv "$BK" "$BK.undone-$(date +%Y%m%d-%H%M%S)"
echo "Undone: covercmd1. fixcover and fixanimcover are the old commands again (every album the name matches, no questions)."

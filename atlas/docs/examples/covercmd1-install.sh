#!/bin/bash
# Swap in the new fixcover and fixanimcover commands (/mnt/Main/apps/navidrome/fixcover.sh and fixanimcover.sh).
# - The old two did every album the name matched and had no way to ask anything. The new two hand what was typed to
#   scripts/fixcover.py in the beets folder, which asks which album and which Apple Music edition. That file came
#   with the coverpick1 release; this checks it is there and that it runs in the beets container.
# - The aliases in truenas_admin's shell stay as they are: they run these two files by path.
# - The files keep their owner and permissions. Backup in backups/covercmd1/, rollback in
#   scripts/rollback-covercmd1.sh. Nothing restarts.
# - Reads back: both files are byte for byte the new ones, and each, run through docker as the alias runs it,
#   answers from fixcover.py.
# Run with sudo. Nothing changes unless every check passes.
set -u
BEETS=${STEP_BEETS:-/mnt/Main/apps/beets/config/beets}
ND=${STEP_ND:-/mnt/Main/apps/navidrome}
BF=ix-navidrome-beets-1
BK="$BEETS/backups/covercmd1"
UNDO="$BEETS/scripts/rollback-covercmd1.sh"
HERE=$(cd "$(dirname "$0")" && pwd)
WAS_FIX=7b2a64f9b47bde297e4b3672bad90051f82738b0e54e979b13d9b58433a9d623
WAS_ANIM=01ab32c15f45921f73f975525bebedcc56719439502e67fab534be032b03e064
stop() { echo "STOP: $1"; echo "Nothing was changed."; exit 1; }
sha() { sha256sum "$1" 2>/dev/null | cut -c1-64; }

[ "$(id -u)" = 0 ] || [ -n "${STEP_TEST:-}" ] || stop "Run this with sudo."
[ -e "$BK" ] && { echo "Already installed (backup is at $BK). Undo: sudo bash $UNDO"; exit 0; }
for f in fixcover.sh fixanimcover.sh rollback.sh; do [ -s "$HERE/$f" ] || stop "$f is missing from the package."; done
sh -n "$HERE/fixcover.sh" && sh -n "$HERE/fixanimcover.sh" || stop "The shell can't read the new commands."
[ -d "$BEETS/scripts" ] && [ -d "$BEETS/backups" ] || stop "Can't find $BEETS/scripts and $BEETS/backups."
[ -f "$ND/fixcover.sh" ] && [ -f "$ND/fixanimcover.sh" ] || stop "Can't find fixcover.sh and fixanimcover.sh in $ND."
[ "$(sha "$ND/fixcover.sh")" = "$WAS_FIX" ] || stop "$ND/fixcover.sh isn't the version this was made for (it has been changed). Look at it first."
[ "$(sha "$ND/fixanimcover.sh")" = "$WAS_ANIM" ] || stop "$ND/fixanimcover.sh isn't the version this was made for (it has been changed). Look at it first."
grep -q 'def editions' "$BEETS/scripts/fixcover.py" 2>/dev/null || stop "scripts/fixcover.py isn't in the beets folder. Install the coverpick1 release first."
grep -q -e '--apple-id' "$BEETS/scripts/cover_upgrade.py" 2>/dev/null || stop "scripts/cover_upgrade.py can't take an Apple Music id yet. Install the coverpick1 release first."
docker ps --format '{{.Names}}' | grep -qx "$BF" || stop "The beets container ($BF) isn't running, so the new commands can't be tried."
# With nothing typed after it, fixcover.py only prints how to use it: that it does shows its imports load there.
TRY=$(docker exec -i -u beetle -e BEETSDIR=/config/beets "$BF" /venv/bin/python3 /config/beets/scripts/fixcover.py </dev/null 2>&1 | head -1)
case "$TRY" in "usage: fixcover"*) ;; *) stop "fixcover.py doesn't run in the beets container: $TRY";; esac
echo "Checks passed: both commands are the versions this was made for, and fixcover.py runs in the beets container."

mkdir -p "$BK/new" && cp -a "$ND/fixcover.sh" "$ND/fixanimcover.sh" "$BK/" && cp "$HERE/fixcover.sh" "$HERE/fixanimcover.sh" "$BK/new/" \
  || { rm -rf "$BK"; stop "Couldn't make the backup at $BK."; }
[ "$(sha "$BK/fixcover.sh")" = "$WAS_FIX" ] && [ "$(sha "$BK/fixanimcover.sh")" = "$WAS_ANIM" ] || { rm -rf "$BK"; stop "The backup doesn't match the originals."; }
back() { cat "$BK/fixcover.sh" > "$ND/fixcover.sh"; cat "$BK/fixanimcover.sh" > "$ND/fixanimcover.sh"; }
# cat into the file, not a copy over it: the file keeps its owner and permissions.
for f in fixcover.sh fixanimcover.sh; do
  cat "$HERE/$f" > "$ND/$f" && cmp -s "$HERE/$f" "$ND/$f" || { back; rm -rf "$BK"; stop "Couldn't write $ND/$f (both put back)."; }
done
cp "$HERE/rollback.sh" "$UNDO" && chmod 755 "$UNDO" || { back; rm -rf "$BK"; stop "Couldn't save the rollback script (both put back)."; }
echo "Installed: $ND/fixcover.sh and fixanimcover.sh. Backup: $BK"

A=$("$ND/fixcover.sh" </dev/null 2>&1 | head -1)
B=$("$ND/fixanimcover.sh" -c "an album name that nothing matches" </dev/null 2>&1 | head -1)
if [ "${A#usage: fixcover}" != "$A" ] && [ "$B" = "No album matches 'an album name that nothing matches'." ]; then
  echo "Read back: fixcover and fixanimcover both answer from fixcover.py."
else
  back; mv "$BK" "$BK.failed-$(date +%Y%m%d-%H%M%S)"; rm -f "$UNDO"
  echo "FAILED: the new commands didn't answer as expected, so the old ones are back."
  echo "  fixcover: $A"; echo "  fixanimcover: $B"
  exit 1
fi
echo "Done: covercmd1. Undo: sudo bash $UNDO"

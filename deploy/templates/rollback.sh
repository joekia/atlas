#!/bin/bash
# Undo release __NAME__: put back exactly the files it replaced, from backups/__NAME__, and restart what it touched.
# Refuses if any of those files changed after __NAME__ went in (a later release): undo that one first.
set -u
NAME="__NAME__"
BEETS=${STEP_BEETS:-/mnt/Main/apps/beets/config/beets}
PY3=${STEP_PY3:-python3}
BK="$BEETS/backups/$NAME"
MAN="$BK/manifest.tsv"
[ "$(id -u)" = 0 ] || [ -n "${STEP_ALLOW_NONROOT:-}" ] || { echo "Run this with sudo."; exit 1; }
[ -f "$MAN" ] || { echo "No backup at $BK, so there's nothing to roll back."; exit 1; }
hf() { "$PY3" "$BK/nashash.py" file "$1"; }
ht() { "$PY3" "$BK/nashash.py" tree "$1"; }
now_of() { if [ "$1" = app ]; then ht "$BEETS/$2"; else hf "$BEETS/$2"; fi; }

while IFS="$(printf '\t')" read -r kind dest before after cname py <&3; do
  [ -n "$kind" ] || continue
  [ "$(now_of "$kind" "$dest")" = "$after" ] || { echo "STOP: $dest has changed since $NAME was installed (a later release?). Undo that one first. Nothing was changed."; exit 1; }
done 3< "$MAN"

CONTAINERS=""
while IFS="$(printf '\t')" read -r kind dest before after cname py <&3; do
  [ -n "$kind" ] || continue
  case " $CONTAINERS " in *" $cname "*) ;; *) CONTAINERS="$CONTAINERS $cname";; esac
  if [ "$kind" = app ]; then
    rm -rf "$BEETS/$dest.old-$NAME"
    mv "$BEETS/$dest" "$BEETS/$dest.old-$NAME" || { echo "STOP: couldn't move the current $dest aside. The backup is still at $BK."; exit 1; }
    if [ "$before" != none ]; then
      cp -a "$BK/files/$dest" "$BEETS/$dest" || { mv "$BEETS/$dest.old-$NAME" "$BEETS/$dest"; echo "STOP: couldn't restore $dest. The backup is still at $BK."; exit 1; }
    fi
    rm -rf "$BEETS/$dest.old-$NAME"
  elif [ "$before" = none ]; then
    rm -f "$BEETS/$dest"
  else
    cp "$BK/files/$dest" "$BEETS/$dest" || { echo "STOP: couldn't restore $dest. The backup is still at $BK."; exit 1; }
  fi
  [ "$(now_of "$kind" "$dest")" = "$before" ] || echo "Warning: $dest doesn't match what was there before $NAME."
done 3< "$MAN"

mv "$BK" "$BK.rolled-back-$(date +%Y%m%d-%H%M%S)"
docker restart $CONTAINERS >/dev/null || echo "Note: docker restart reported a problem for:$CONTAINERS"
echo "Rolled back $NAME and restarted:$CONTAINERS."
echo "Give this output to Claude so the repo's record of the NAS goes back too."

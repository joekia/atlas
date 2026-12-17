#!/bin/bash
# Take away what the 0.5 app left in Atlas's folder, now that nothing reads it. Needs Atlas 0.6.24 (release onefile1).
# - atlas/app and atlas/app.prev: the 0.5 app's pages, which v5off1 stopped serving.
# - atlas/data (and a half-made data.new or data.old): the files a build wrote for the 0.5 app. Since 0.6.24 a build
#   writes one file, atlas/lib.json, and the server reads only that.
# - atlas/mb/rg-*.json: the discographies kept for the 0.5 artist page.
# Everything removed goes into one archive first (backups/v5gone1/removed.tgz); rollback-v5gone1.sh puts it back.
# Covers, photos, the listening history and the rest of Atlas's folder are not touched. Nothing restarts.
# Run with sudo. Nothing changes unless every check passes.
set -u
BEETS=${STEP_BEETS:-/mnt/Main/apps/beets/config/beets}
BASE=${STEP_BASE:-http://127.0.0.1:8030}
AT=ix-navidrome-atlas-1
NEED=0.6.24
A="$BEETS/atlas"
BK="$BEETS/backups/v5gone1"
UNDO="$BEETS/scripts/rollback-v5gone1.sh"
HERE=$(cd "$(dirname "$0")" && pwd)
stop() { echo "STOP: $1"; echo "Nothing was changed."; exit 1; }

[ "$(id -u)" = 0 ] || [ -n "${STEP_TEST:-}" ] || stop "Run this with sudo."
[ -e "$BK" ] && { echo "Already done (the archive is at $BK). Undo: sudo bash $UNDO"; exit 0; }
[ -d "$A" ] || stop "Can't find Atlas's folder at $A."
[ -d "$BEETS/scripts" ] && [ -d "$BEETS/backups" ] || stop "Can't find $BEETS/scripts and $BEETS/backups."
[ -f "$HERE/rollback.sh" ] || stop "rollback.sh is missing from the package."
docker ps --format '{{.Names}}' | grep -qx "$AT" || stop "Atlas ($AT) isn't running, so there's no way to check that it has stopped using these files."

# Atlas itself says which version it is and how many albums it serves; lib.json has to hold the same library.
ASK='import json, sys, urllib.request as u
need, lib, base = sys.argv[1], sys.argv[2], sys.argv[3]
o = u.build_opener(u.ProxyHandler({}))
num = lambda v: tuple(int(x) for x in v.split("."))
try:
    ver = json.load(o.open(base + "/api/status", timeout=20)).get("version") or "0"
    if num(ver) < num(need):
        sys.exit("Atlas is version %s. It reads the old files until %s is installed." % (ver, need))
    snap = json.load(open(lib, encoding="utf-8"))
    served = json.load(o.open(base + "/api/lib", timeout=120))
except (OSError, ValueError) as e:
    sys.exit("Atlas or its lib.json could not be read (%s)." % e)
if not snap.get("albums") or len(served.get("albums") or []) != len(snap["albums"]):
    sys.exit("Atlas serves %d albums but lib.json holds %d." % (len(served.get("albums") or []), len(snap.get("albums") or [])))
print(len(snap["albums"]))'
ALBUMS=$(docker exec "$AT" python3 -c "$ASK" "$NEED" /config/beets/atlas/lib.json "$BASE" 2>&1 </dev/null) || stop "$(printf '%s' "$ALBUMS" | tail -1)"

cd "$A" || stop "Can't open $A."
LIST=""
for d in app app.prev data data.new data.old; do
  [ -L "$d" ] && stop "atlas/$d is a link, not a folder. Look at it first."
  [ -d "$d" ] && LIST="$LIST $d"
done
RG=$(find mb -maxdepth 1 -type f -name 'rg-*.json' 2>/dev/null | wc -l)
[ -n "$LIST" ] || [ "$RG" != 0 ] || { echo "Nothing to remove: the 0.5 app's leftovers are already gone."; exit 0; }

TMPD="$BK.tmp"
rm -rf "${BK:?}.tmp"
mkdir "$TMPD" || stop "Can't write to $BEETS/backups."
{ for d in $LIST; do printf '%s\n' "$d"; done; find mb -maxdepth 1 -type f -name 'rg-*.json' 2>/dev/null | sort; } > "$TMPD/removed.txt"
WANT=$( { for d in $LIST; do find "$d"; done; find mb -maxdepth 1 -type f -name 'rg-*.json' 2>/dev/null; } | wc -l)
tar czf "$TMPD/removed.tgz" --files-from "$TMPD/removed.txt" 2>/dev/null || { rm -rf "$TMPD"; stop "Couldn't archive the files."; }
GOT=$(tar tzf "$TMPD/removed.tgz" 2>/dev/null | wc -l)
[ "$WANT" != 0 ] && [ "$WANT" = "$GOT" ] || { rm -rf "$TMPD"; stop "The archive holds $GOT files and folders, but there are $WANT to remove."; }
SIZE=$(du -shc $LIST $(find mb -maxdepth 1 -type f -name 'rg-*.json' 2>/dev/null) 2>/dev/null | tail -1 | cut -f1)
cp "$HERE/rollback.sh" "$UNDO" && chmod 755 "$UNDO" || { rm -rf "$TMPD"; rm -f "$UNDO"; stop "Couldn't put the undo script in $BEETS/scripts."; }
mv "$TMPD" "$BK" || { rm -rf "$TMPD"; rm -f "$UNDO"; stop "Couldn't keep the archive in $BEETS/backups."; }
echo "Checks passed: Atlas is $NEED or newer and serves $ALBUMS albums from lib.json. Archived $GOT files and folders ($SIZE)."

for d in $LIST; do rm -rf "${A:?}/$d"; done
find mb -maxdepth 1 -type f -name 'rg-*.json' -delete 2>/dev/null

LEFT=""
for d in $LIST; do [ -e "$A/$d" ] && LEFT="$LEFT atlas/$d"; done
[ "$(find mb -maxdepth 1 -type f -name 'rg-*.json' 2>/dev/null | wc -l)" = 0 ] || LEFT="$LEFT atlas/mb/rg-*.json"
if [ -z "$LEFT" ]; then
  echo "Removed:$(for d in $LIST; do printf ' atlas/%s' "$d"; done)$([ "$RG" = 0 ] || printf ' and %s old discography files in atlas/mb' "$RG")."
else
  echo "WARNING: still there:$LEFT. Paste this output back."
fi
AFTER=$(docker exec "$AT" python3 -c "$ASK" "$NEED" /config/beets/atlas/lib.json "$BASE" 2>&1 </dev/null)
if [ "$AFTER" = "$ALBUMS" ]; then
  echo "Atlas still serves its library: $AFTER albums."
else
  echo "WARNING: Atlas didn't answer as before ($(printf '%s' "$AFTER" | tail -1)). To put everything back: sudo bash $UNDO"
fi
echo "Archive: $BK/removed.tgz ($(du -h "$BK/removed.tgz" | cut -f1))"
echo "Undo: sudo bash $UNDO"
echo "Done: v5gone1"

#!/bin/bash
# Let beets-flask start again: beets' import setting back to copy: yes / move: no.
# - beets-flask refuses to load unless import.copy is true and import.move false. Since safety1 (copy: no / move: yes)
#   its Inbox pages have been failing with "Input should be False in section 'import.move'".
# - The Atlas Inbox is unaffected: atlas_beets.py import forces move itself, whatever config.yaml says.
# - An import made in beets-flask itself (or with the beet command) copies again, leaving the folder in Review.
# - Only those two lines change; the rest of config.yaml reads back identical. safety1's other changes stay
#   (beets-flask Review off, Drop preview, snapshot tasks).
# Run with sudo. Nothing changes unless every check passes.
set -u
BEETS=${STEP_BEETS:-/mnt/Main/apps/beets/config/beets}
WAIT=${STEP_WAIT:-25}
DOC=ix-navidrome-doctor-1
BF=ix-navidrome-beets-1
BK="$BEETS/backups/flaskcopy1"
HERE=$(cd "$(dirname "$0")" && pwd)
TMP=$(mktemp -d)
stop() { rm -rf "$TMP"; echo "STOP: $1"; echo "Nothing was changed."; exit 1; }

[ "$(id -u)" = 0 ] || [ -n "${STEP_TEST:-}" ] || stop "Run this with sudo."
[ -e "$BK" ] && { rm -rf "$TMP"; echo "Already installed (backup is at $BK). Undo: sudo bash $BEETS/scripts/rollback-flaskcopy1.sh"; exit 0; }
[ -f "$BEETS/config.yaml" ] || stop "Can't find beets' config at $BEETS/config.yaml."
[ -f "$HERE/rollback.sh" ] || stop "rollback.sh is missing from the package."
[ -d "$BEETS/scripts" ] || stop "Can't find $BEETS/scripts."
docker ps --format '{{.Names}}' | grep -qx "$DOC" || stop "Doctor ($DOC) isn't running (its Python checks the edit)."
docker ps -a --format '{{.Names}}' | grep -qx "$BF" || stop "There's no beets-flask container ($BF)."

EDIT='import re, sys, yaml
src = sys.stdin.read()
old = yaml.safe_load(src) or {}
imp = old.get("import") or {}
if imp.get("copy") is not False or imp.get("move") is not True:
    sys.exit("beets is not set the way safety1 left it (copy=%r, move=%r)" % (imp.get("copy"), imp.get("move")))
for k in ("link", "hardlink", "reflink"):
    if imp.get(k):
        sys.exit("import.%s is on; beets-flask would refuse that too. Look first." % k)
lines = src.splitlines(True)
i = next((n for n, l in enumerate(lines) if l.startswith("import:")), None)
if i is None:
    sys.exit("no import block")
done = {}
for n in range(i + 1, len(lines)):
    l = lines[n]
    if l.strip() and not l[0].isspace():
        break
    m = re.match(r"^(\s+)(copy|move):\s*\S+\s*(#.*)?$", l)
    if m:
        done[m.group(2)] = done.get(m.group(2), 0) + 1
        lines[n] = "%s%s: %s\n" % (m.group(1), m.group(2), "true" if m.group(2) == "copy" else "false")
if done != {"copy": 1, "move": 1}:
    sys.exit("expected one copy line and one move line in the import block (found %r)" % done)
out = "".join(lines)
new = yaml.safe_load(out)
want = dict(old); want["import"] = dict(imp, copy=True, move=False)
if new != want:
    sys.exit("the edited config did not read back as expected")
sys.stdout.write(out)'
docker exec -i "$DOC" /venv/bin/python -c "$EDIT" < "$BEETS/config.yaml" > "$TMP/config.yaml" 2> "$TMP/err" \
  || stop "Couldn't make the change: $(tail -1 "$TMP/err")"
[ -s "$TMP/config.yaml" ] || stop "The edited config came out empty."
CHANGED=$(diff "$BEETS/config.yaml" "$TMP/config.yaml" | grep -c '^[<>]')
[ "$CHANGED" = 4 ] || stop "Expected exactly two lines to change, but $((CHANGED / 2)) would."
echo "Checks passed. The change:"
diff "$BEETS/config.yaml" "$TMP/config.yaml" | grep '^[<>]' | sed 's/^</  was:/; s/^>/  now:/'

mkdir -p "$BK" && cp -a "$BEETS/config.yaml" "$BK/config.yaml" || { rm -rf "$BK"; stop "Couldn't back up beets' config."; }
cat "$TMP/config.yaml" > "$BEETS/config.yaml" || { cat "$BK/config.yaml" > "$BEETS/config.yaml"; rm -rf "$BK"; stop "Couldn't write beets' config (put back)."; }
cmp -s "$TMP/config.yaml" "$BEETS/config.yaml" || { cat "$BK/config.yaml" > "$BEETS/config.yaml"; rm -rf "$BK"; stop "beets' config didn't read back as written (put back)."; }
cp "$HERE/rollback.sh" "$BEETS/scripts/rollback-flaskcopy1.sh" && chmod 755 "$BEETS/scripts/rollback-flaskcopy1.sh"
rm -rf "$TMP"
echo "beets' config: import copy yes, move no. Backup: $BK/config.yaml"

SINCE=$(date -u +%Y-%m-%dT%H:%M:%SZ)
docker restart "$BF" >/dev/null && echo "Restarted beets-flask. Waiting ${WAIT}s for it to start..." || echo "Couldn't restart beets-flask; restart it in TrueNAS (Apps, navidrome)."
sleep "$WAIT"
ERRS=$(docker logs --since "$SINCE" "$BF" 2>&1 | grep -c "MultiConfigurationError")
echo "beets-flask's log since the restart (last 12 lines):"
docker logs --since "$SINCE" "$BF" 2>&1 | tail -12 | sed 's/^/  /'
if [ "$ERRS" = 0 ]; then echo "No config errors since the restart."; else echo "WARNING: $ERRS config error(s) since the restart. Paste this output back."; fi
echo "Undo: sudo bash $BEETS/scripts/rollback-flaskcopy1.sh"
echo "Done: flaskcopy1"

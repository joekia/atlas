#!/bin/bash
# Switch on beets' engtitles plugin: English names next to foreign titles, "ラブソング (Love Song)".
# - Adds one line, "- engtitles", to the plugins list in beets' config.yaml, after genrecap. The rest of config.yaml
#   reads back identical.
# - From then on, every import gives an album whose title or song titles aren't in Latin letters its English names
#   from MusicBrainz (a pseudo-release), when MusicBrainz has them, in the albumversion and subtitle tags. Titles and
#   folders never change. `beet engtitles -p` previews the same for albums already in the library.
# - The plugin file came with the engtitles1 release; this checks it's there and that Doctor's Python reads it.
# - Backup in backups/engcfg1/, rollback in scripts/rollback-engcfg1.sh. Reads back that beets (in Doctor) loads it.
#   beets-flask picks it up the next time it restarts.
# Run with sudo. Nothing changes unless every check passes.
set -u
BEETS=${STEP_BEETS:-/mnt/Main/apps/beets/config/beets}
DOC=ix-navidrome-doctor-1
BF=ix-navidrome-beets-1
BK="$BEETS/backups/engcfg1"
HERE=$(cd "$(dirname "$0")" && pwd)
TMP=$(mktemp -d)
stop() { rm -rf "$TMP"; echo "STOP: $1"; echo "Nothing was changed."; exit 1; }

[ "$(id -u)" = 0 ] || stop "Run this with sudo."
[ -e "$BK" ] && { rm -rf "$TMP"; echo "Already installed (backup is at $BK). Undo: sudo bash $BEETS/scripts/rollback-engcfg1.sh"; exit 0; }
[ -f "$BEETS/config.yaml" ] || stop "Can't find beets' config at $BEETS/config.yaml."
[ -f "$HERE/engcfg1-rollback.sh" ] || stop "engcfg1-rollback.sh is missing next to this script."
[ -d "$BEETS/scripts" ] || stop "Can't find $BEETS/scripts."
[ -f "$BEETS/plugins/engtitles.py" ] || stop "The plugin isn't there ($BEETS/plugins/engtitles.py). Install the engtitles1 release first."
grep -q "def register_fields" "$BEETS/plugins/engtitles.py" || stop "$BEETS/plugins/engtitles.py isn't the engtitles1 plugin."
docker ps --format '{{.Names}}' | grep -qx "$DOC" || stop "Doctor ($DOC) isn't running (its Python checks the edit)."
docker exec -i "$DOC" /venv/bin/python -c 'import sys; compile(sys.stdin.read(), "engtitles.py", "exec")' \
  < "$BEETS/plugins/engtitles.py" || stop "Doctor's Python can't read the plugin."

EDIT='import re, sys, yaml
src = sys.stdin.read()
old = yaml.safe_load(src) or {}
plugins = old.get("plugins")
if not isinstance(plugins, list):
    sys.exit("plugins is not a list in config.yaml (%r); look first" % type(plugins).__name__)
for bad, why in (("engtitles", "engtitles is already on"), ("mbpseudo", "mbpseudo is on; look first")):
    if bad in plugins:
        sys.exit(why)
if "genrecap" not in plugins:
    sys.exit("genrecap is not in the plugins list; look first")
lines = src.splitlines(True)
i = [n for n, l in enumerate(lines) if l.split("#")[0].strip() == "plugins:"]
if len(i) != 1:
    sys.exit("expected one plugins: line, found %d" % len(i))
hit = None
for n in range(i[0] + 1, len(lines)):
    l = lines[n]
    if l.strip() and not l[0].isspace() and not l.startswith("-"):
        break
    m = re.match(r"^(\s*)-\s+genrecap\s*(#.*)?$", l)
    if m:
        hit = (n, m.group(1))
if hit is None:
    sys.exit("found no \"- genrecap\" line under plugins:")
lines.insert(hit[0] + 1, "%s- engtitles\n" % hit[1])
out = "".join(lines)
k = plugins.index("genrecap") + 1
want = dict(old)
want["plugins"] = plugins[:k] + ["engtitles"] + plugins[k:]
if yaml.safe_load(out) != want:
    sys.exit("the edited config did not read back as expected")
sys.stdout.write(out)'
docker exec -i "$DOC" /venv/bin/python -c "$EDIT" < "$BEETS/config.yaml" > "$TMP/config.yaml" 2> "$TMP/err" \
  || stop "Couldn't make the change: $(tail -1 "$TMP/err")"
[ -s "$TMP/config.yaml" ] || stop "The edited config came out empty."
CHANGED=$(diff "$BEETS/config.yaml" "$TMP/config.yaml" | grep -c '^[<>]')
[ "$CHANGED" = 1 ] || stop "Expected exactly one line to be added, but $CHANGED lines would change."
echo "Checks passed. The change:"
diff "$BEETS/config.yaml" "$TMP/config.yaml" | grep '^[<>]' | sed 's/^>/  added:/'

mkdir -p "$BK" && cp -a "$BEETS/config.yaml" "$BK/config.yaml" || { rm -rf "$BK"; stop "Couldn't back up beets' config."; }
cat "$TMP/config.yaml" > "$BEETS/config.yaml" || { cat "$BK/config.yaml" > "$BEETS/config.yaml"; rm -rf "$BK"; stop "Couldn't write beets' config (put back)."; }
cmp -s "$TMP/config.yaml" "$BEETS/config.yaml" || { cat "$BK/config.yaml" > "$BEETS/config.yaml"; rm -rf "$BK"; stop "beets' config didn't read back as written (put back)."; }
cp "$HERE/engcfg1-rollback.sh" "$BEETS/scripts/rollback-engcfg1.sh" && chmod 755 "$BEETS/scripts/rollback-engcfg1.sh"
rm -rf "$TMP"
echo "beets' config: engtitles is on. Backup: $BK/config.yaml"

if [ -n "${STEP_TEST:-}" ]; then echo "(test run: beets' own read-back skipped)"; echo "Undo: sudo bash $BEETS/scripts/rollback-engcfg1.sh"; exit 0; fi
CHECK=$(docker exec "$DOC" sh -c 'cd /config/beets/scripts && /venv/bin/python atlas_beets.py check' 2>/dev/null | tail -1)
if echo "$CHECK" | python3 -c 'import json, sys; p = json.load(sys.stdin)["plugins"]; sys.exit(0 if "engtitles" in p["loaded"] and not p["missing"] else 1)' 2>/dev/null; then
  echo "Read back: beets in Doctor loads engtitles, and every other configured plugin still loads."
else
  cat "$BK/config.yaml" > "$BEETS/config.yaml" && mv "$BK" "$BK.failed-$(date +%Y%m%d-%H%M%S)"
  rm -f "$BEETS/scripts/rollback-engcfg1.sh"
  echo "FAILED: beets in Doctor didn't load engtitles (or another plugin stopped loading). Put the old config back."
  echo "$CHECK" | python3 -c 'import json, sys; print("  plugins:", json.load(sys.stdin).get("plugins"))' 2>/dev/null
  exit 1
fi
if docker ps --format '{{.Names}}' | grep -qx "$BF"; then
  docker exec "$BF" sh -c '/venv/bin/beet version 2>/dev/null' | grep -q 'engtitles' \
    && echo "Read back: the beet command in beets-flask's container loads it too (beets-flask's own pages after its next restart)." \
    || echo "Note: the beet command in beets-flask's container didn't list engtitles. Imports through Atlas's Inbox use Doctor, so they're unaffected."
fi
echo "Done: engcfg1. Undo: sudo bash $BEETS/scripts/rollback-engcfg1.sh"

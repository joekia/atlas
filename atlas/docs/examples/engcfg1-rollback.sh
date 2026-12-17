#!/bin/bash
# Undo engcfg1: take "- engtitles" out of beets' plugins list again. Only that line goes, so anything else changed in
# config.yaml since stays. English names already written stay in the files, and Atlas's Rename sheet can still
# change them (it loads the plugin file itself).
# Run with sudo.
set -u
BEETS=${STEP_BEETS:-/mnt/Main/apps/beets/config/beets}
DOC=ix-navidrome-doctor-1
BK="$BEETS/backups/engcfg1"
TMP=$(mktemp -d)
stop() { rm -rf "$TMP"; echo "STOP: $1"; echo "Nothing was changed."; exit 1; }

[ "$(id -u)" = 0 ] || stop "Run this with sudo."
[ -f "$BK/config.yaml" ] || stop "There's no engcfg1 backup at $BK, so engcfg1 isn't installed."
docker ps --format '{{.Names}}' | grep -qx "$DOC" || stop "Doctor ($DOC) isn't running (its Python checks the edit)."
EDIT='import re, sys, yaml
src = sys.stdin.read()
old = yaml.safe_load(src) or {}
plugins = old.get("plugins")
if not isinstance(plugins, list) or plugins.count("engtitles") != 1:
    sys.exit("engtitles is not in the plugins list once; look first")
lines = src.splitlines(True)
hits = [n for n, l in enumerate(lines) if re.match(r"^\s*-\s+engtitles\s*(#.*)?$", l)]
if len(hits) != 1:
    sys.exit("expected one \"- engtitles\" line, found %d" % len(hits))
del lines[hits[0]]
out = "".join(lines)
want = dict(old)
want["plugins"] = [p for p in plugins if p != "engtitles"]
if yaml.safe_load(out) != want:
    sys.exit("the edited config did not read back as expected")
sys.stdout.write(out)'
docker exec -i "$DOC" /venv/bin/python -c "$EDIT" < "$BEETS/config.yaml" > "$TMP/config.yaml" 2> "$TMP/err" \
  || stop "Couldn't undo it: $(tail -1 "$TMP/err")"
[ -s "$TMP/config.yaml" ] || stop "The edited config came out empty."
[ "$(diff "$BEETS/config.yaml" "$TMP/config.yaml" | grep -c '^[<>]')" = 1 ] || stop "Expected exactly one line to go."
cp -a "$BEETS/config.yaml" "$TMP/before.yaml"
cat "$TMP/config.yaml" > "$BEETS/config.yaml" || { cat "$TMP/before.yaml" > "$BEETS/config.yaml"; stop "Couldn't write beets' config (put back)."; }
cmp -s "$TMP/config.yaml" "$BEETS/config.yaml" || { cat "$TMP/before.yaml" > "$BEETS/config.yaml"; stop "beets' config didn't read back as written (put back)."; }
mv "$BK" "$BK.undone-$(date +%Y%m%d-%H%M%S)"
rm -rf "$TMP"
echo "beets' config: engtitles is off again. (The config from before engcfg1 is kept in $BK.undone-*.)"
[ -n "${STEP_TEST:-}" ] && exit 0
docker exec "$DOC" sh -c 'cd /config/beets/scripts && /venv/bin/python atlas_beets.py check' 2>/dev/null | tail -1 \
  | python3 -c 'import json, sys; p = json.load(sys.stdin)["plugins"]; print("Read back: beets loads", ", ".join(p["loaded"]) + ("; missing: " + ", ".join(p["missing"]) if p["missing"] else ""))' 2>/dev/null \
  || echo "Couldn't read back what beets loads; check Doctor's page."
echo "Undone: engcfg1."

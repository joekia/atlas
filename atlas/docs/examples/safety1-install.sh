#!/bin/bash
# Keep beets-flask as a quiet backup, and start daily snapshots of the library and beets' data.
# - beets' import setting: copy -> move, so an import takes the files out of Review instead of leaving a copy there
#   (the Inbox already moves; this is for beets-flask and the beet command).
# - beets-flask: the Review folder stops looking up every new download on its own (autotag "off"); the Drop folder
#   (/music/inbox) previews instead of importing on its own (autotag "preview"), so nothing reaches the library
#   unreviewed. beets-flask stays installed and one tap away.
# - Daily snapshots at midnight, kept 14 days, of the library and of the dataset holding beets' config and library.db
#   (skipped for any dataset a snapshot task already covers).
# Run with sudo. Nothing changes unless every check passes.
set -u
BEETS=${STEP_BEETS:-/mnt/Main/apps/beets/config/beets}
BFCFG=${STEP_BF_CFG:-$(dirname "$BEETS")/beets-flask/config.yaml}
LIBDS=${STEP_ZDS:-Main/media/Music/library}
CFGDS=${STEP_CFG_DS:-$(df --output=source "$BEETS" 2>/dev/null | tail -1)}
DOC=ix-navidrome-doctor-1
BF=ix-navidrome-beets-1
BK="$BEETS/backups/safety1"
TMP=$(mktemp -d)
stop() { rm -rf "$TMP"; echo "STOP: $1"; echo "Nothing was changed."; exit 1; }

[ "$(id -u)" = 0 ] || stop "Run this with sudo."
[ -e "$BK" ] && { rm -rf "$TMP"; echo "Already installed (backup is at $BK). Undo: sudo bash $BEETS/scripts/rollback-safety1.sh"; exit 0; }
[ -f "$BEETS/config.yaml" ] || stop "Can't find beets' config at $BEETS/config.yaml."
[ -f "$BFCFG" ] || stop "Can't find beets-flask's config at $BFCFG."
docker ps --format '{{.Names}}' | grep -qx "$DOC" || stop "Doctor ($DOC) isn't running (its Python checks the edits)."
docker ps --format '{{.Names}}' | grep -qx "$BF" || stop "beets-flask ($BF) isn't running."
command -v midclt >/dev/null || stop "midclt isn't here, so I can't add the snapshot tasks."
zfs list -H -o name "$LIBDS" >/dev/null 2>&1 || stop "Can't find the ZFS dataset $LIBDS."
case "$CFGDS" in */*) zfs list -H -o name "$CFGDS" >/dev/null 2>&1 || CFGDS="" ;; *) CFGDS="" ;; esac

IMPORT='import re, sys, yaml
src = open(sys.argv[1], encoding="utf-8").read()
old = yaml.safe_load(src) or {}
imp = old.get("import") or {}
if imp.get("copy") is not True or imp.get("move") not in (False, None):
    sys.exit("beets is not set to copy on import (copy=%r, move=%r)" % (imp.get("copy"), imp.get("move")))
lines = src.splitlines(True)
i = next((n for n, l in enumerate(lines) if l.startswith("import:")), None)
if i is None:
    sys.exit("no import block")
done = set()
for n in range(i + 1, len(lines)):
    l = lines[n]
    if l.strip() and not l[0].isspace():
        break
    m = re.match(r"^(\s+)(copy|move):\s*\S+\s*$", l)
    if m:
        lines[n] = "%s%s: %s\n" % (m.group(1), m.group(2), "false" if m.group(2) == "copy" else "true")
        done.add(m.group(2))
if "copy" not in done:
    sys.exit("no copy line in the import block")
if "move" not in done:
    ind = re.match(r"^(\s+)", lines[i + 1]).group(1) if i + 1 < len(lines) and lines[i + 1][:1].isspace() else "  "
    lines.insert(i + 1, ind + "move: true\n")
out = "".join(lines)
new = yaml.safe_load(out)
want = dict(old); want["import"] = dict(imp, copy=False, move=True)
if new != want:
    sys.exit("the edited config did not read back as expected")
sys.stdout.write(out)'
BFEDIT='import re, sys, yaml
src = open(sys.argv[1], encoding="utf-8").read()
old = yaml.safe_load(src) or {}
f = (((old.get("gui") or {}).get("inbox") or {}).get("folders") or {})
if "Review" not in f or "Drop" not in f:
    sys.exit("beets-flask has no Review and Drop folders (it has: %s)" % ", ".join(f) or "none")
lines = src.splitlines(True)
ind = lambda l: len(l) - len(l.lstrip(" "))
fi = next((n for n, l in enumerate(lines) if l.strip() == "folders:"), None)
if fi is None:
    sys.exit("no folders line")
def set_auto(name, value):
    start = None
    for n in range(fi + 1, len(lines)):
        l = lines[n]
        if l.strip() and ind(l) <= ind(lines[fi]):
            break
        if re.match(r"^\s*%s:\s*$" % re.escape(name), l):
            start = n
            break
    if start is None:
        sys.exit("can'"'"'t find the %s folder" % name)
    for n in range(start + 1, len(lines)):
        l = lines[n]
        if l.strip() and ind(l) <= ind(lines[start]):
            break
        m = re.match(r"^(\s*)autotag:", l)
        if m:
            lines[n] = "%sautotag: \"%s\"\n" % (m.group(1), value)
            return
    lines.insert(start + 1, " " * (ind(lines[start]) + 2) + "autotag: \"%s\"\n" % value)
set_auto("Review", "off")
set_auto("Drop", "preview")
out = "".join(lines)
new = yaml.safe_load(out)
want = yaml.safe_load(src)
want["gui"]["inbox"]["folders"]["Review"]["autotag"] = "off"
want["gui"]["inbox"]["folders"]["Drop"]["autotag"] = "preview"
if new != want:
    sys.exit("the edited beets-flask config did not read back as expected")
print("was: Review %s, Drop %s" % (f["Review"].get("autotag"), f["Drop"].get("autotag")), file=sys.stderr)
sys.stdout.write(out)'
docker exec "$DOC" /venv/bin/python -c "$IMPORT" /config/beets/config.yaml > "$TMP/config.yaml" 2> "$TMP/e1" || stop "Couldn't change beets' import setting: $(tail -1 "$TMP/e1")"
docker exec -i "$DOC" /venv/bin/python -c "$BFEDIT" /dev/stdin < "$BFCFG" > "$TMP/bf.yaml" 2> "$TMP/e2" || stop "Couldn't change beets-flask's config: $(tail -1 "$TMP/e2")"
WAS=$(tail -1 "$TMP/e2")

TASKS='import json, sys
want = sys.argv[1:]
tasks = json.load(sys.stdin)
for ds in want:
    cover = next((t for t in tasks if t.get("enabled", True) and (t["dataset"] == ds or (t.get("recursive") and ds.startswith(t["dataset"] + "/")))), None)
    print(ds, "covered" if cover else "new")'
midclt call pool.snapshottask.query > "$TMP/tasks.json" 2>/dev/null || stop "midclt couldn't list the snapshot tasks."
docker exec -i "$DOC" /venv/bin/python -c "$TASKS" "$LIBDS" ${CFGDS:+"$CFGDS"} < "$TMP/tasks.json" > "$TMP/plan.txt" || stop "Couldn't read the snapshot tasks."

mkdir -p "$BK" && cp -a "$BEETS/config.yaml" "$BK/config.yaml" && cp -a "$BFCFG" "$BK/beets-flask-config.yaml" || { rm -rf "$BK"; stop "Couldn't back up the two configs."; }
cp "$TMP/config.yaml" "$BEETS/config.yaml" && cp "$TMP/bf.yaml" "$BFCFG" || { cp "$BK/config.yaml" "$BEETS/config.yaml"; cp "$BK/beets-flask-config.yaml" "$BFCFG"; rm -rf "$BK"; stop "Couldn't write the configs (put back)."; }
echo "beets imports now move files (was: copy)."
echo "beets-flask: Review folder off, Drop folder preview ($WAS)."
cp "$(cd "$(dirname "$0")" && pwd)/rollback.sh" "$BEETS/scripts/rollback-safety1.sh" && chmod 755 "$BEETS/scripts/rollback-safety1.sh"
docker restart "$BF" >/dev/null && echo "Restarted beets-flask so it reads its config."

while read -r ds state; do
  if [ "$state" = covered ]; then echo "Snapshots: $ds already has a snapshot task, left as it is."; continue; fi
  BODY="{\"dataset\": \"$ds\", \"recursive\": false, \"lifetime_value\": 14, \"lifetime_unit\": \"DAY\", \"naming_schema\": \"auto-%Y-%m-%d_%H-%M\", \"schedule\": {\"minute\": \"0\", \"hour\": \"0\", \"dom\": \"*\", \"month\": \"*\", \"dow\": \"*\"}, \"enabled\": true}"
  if R=$(midclt call pool.snapshottask.create "$BODY" 2>&1); then
    ID=$(printf '%s' "$R" | docker exec -i "$DOC" /venv/bin/python -c 'import json,sys; print(json.load(sys.stdin)["id"])' 2>/dev/null)
    [ -n "$ID" ] && echo "$ID $ds" >> "$BK/tasks.txt"
    echo "Snapshots: $ds every day at midnight, kept 14 days (task ${ID:-?})."
  else
    echo "Snapshots: couldn't add a task for $ds ($R). Add it in TrueNAS: Data Protection, Periodic Snapshot Tasks."
  fi
done < "$TMP/plan.txt"
[ -n "$CFGDS" ] || echo "Snapshots: couldn't tell which dataset holds $BEETS, so no task for beets' data."
rm -rf "$TMP"
echo "Done. Undo: sudo bash $BEETS/scripts/rollback-safety1.sh"

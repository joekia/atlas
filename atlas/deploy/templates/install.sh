#!/bin/bash
# Generic installer made by deploy/make_release.py. Run on the NAS with sudo from the extracted folder.
# Stops with nothing changed unless every file it replaces is exactly the version the release was built on,
# the package matches its checksums, the containers are running and their Python can read the new code.
# Backs up to backups/<release>, installs, restarts what changed, then waits for Atlas and Doctor to answer.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
NAME="$(cat "$HERE/RELEASE")"
BEETS=${STEP_BEETS:-/mnt/Main/apps/beets/config/beets}
CBEETS=${STEP_CBEETS:-/config/beets}
PY3=${STEP_PY3:-python3}
TRIES=${STEP_HEALTH_TRIES:-60}
BK="$BEETS/backups/$NAME"
STAGE="$BEETS/scripts/.stage-$NAME"
MAN="$HERE/manifest.tsv"
stop() { rm -rf "$STAGE"; echo "STOP: $1"; echo "Nothing was changed."; exit 1; }
hf() { "$PY3" "$HERE/nashash.py" file "$1"; }
ht() { "$PY3" "$HERE/nashash.py" tree "$1"; }
now_of() { if [ "$1" = app ]; then ht "$BEETS/$2"; else hf "$BEETS/$2"; fi; }

[ "$(id -u)" = 0 ] || [ -n "${STEP_ALLOW_NONROOT:-}" ] || stop "Run this with sudo."
command -v "$PY3" >/dev/null 2>&1 || stop "python3 isn't available on the NAS."
if [ -e "$BK" ]; then echo "$NAME is already installed (backup at $BK)."; echo "To undo it: sudo bash $BEETS/scripts/rollback-$NAME.sh"; exit 0; fi
"$PY3" "$HERE/nashash.py" check "$HERE/SHA256SUMS" "$HERE" >/dev/null || stop "The package files don't match their checksums. Download it again."
[ -d "$BEETS/scripts" ] || stop "Can't find $BEETS/scripts."
RUNNING="$(docker ps --format '{{.Names}}' 2>/dev/null)"
echo "Release $NAME changes: $(cut -f2 "$MAN" | tr '\n' ' ')"

CONTAINERS=""
while IFS="$(printf '\t')" read -r kind dest before after cname py <&3; do
  [ -n "$kind" ] || continue
  case "$kind" in file|app) ;; *) stop "The manifest has a line I don't understand ($kind).";; esac
  now="$(now_of "$kind" "$dest")"
  [ "$now" = "$before" ] || stop "$dest on the NAS isn't the version this release was built on (expected ${before:0:12}, found ${now:0:12}). Run the fingerprint check and give the output to Claude."
  printf '%s\n' "$RUNNING" | grep -qx "$cname" || stop "$cname isn't running."
  case " $CONTAINERS " in *" $cname "*) ;; *) CONTAINERS="$CONTAINERS $cname";; esac
done 3< "$MAN"

rm -rf "$STAGE"; mkdir -p "$STAGE" || stop "Couldn't make a staging folder in $BEETS/scripts."
PARSE='import ast, sys
for f in sys.argv[1:]:
    ast.parse(open(f, encoding="utf-8").read(), f)'
while IFS="$(printf '\t')" read -r kind dest before after cname py <&3; do
  [ "$kind" = file ] || continue
  mkdir -p "$STAGE/$(dirname "$dest")" && cp "$HERE/files/$dest" "$STAGE/$dest" || stop "Couldn't stage $dest."
  chmod -R a+rX "$STAGE"
  case "$dest" in *.py) ;; *) continue;; esac      # a data file is no Python
  docker exec "$cname" "$py" -c "$PARSE" "$CBEETS/scripts/.stage-$NAME/$dest" </dev/null || stop "The Python in $cname couldn't read the new $dest."
done 3< "$MAN"
rm -rf "$STAGE"

mkdir -p "$BK/files" && cp "$MAN" "$HERE/RELEASE" "$HERE/nashash.py" "$HERE/HEALTH" "$BK/" || { rm -rf "$BK"; stop "Couldn't make the backup at $BK."; }
while IFS="$(printf '\t')" read -r kind dest before after cname py <&3; do
  [ "$before" = none ] && continue
  mkdir -p "$BK/files/$(dirname "$dest")" && cp -a "$BEETS/$dest" "$BK/files/$dest" || { rm -rf "$BK"; stop "Couldn't back up $dest."; }
  if [ "$kind" = app ]; then got="$(ht "$BK/files/$dest")"; else got="$(hf "$BK/files/$dest")"; fi
  [ "$got" = "$before" ] || { rm -rf "$BK"; stop "The backup of $dest doesn't match the original."; }
done 3< "$MAN"

restore() {
  while IFS="$(printf '\t')" read -r kind dest before after cname py <&3; do
    if [ "$kind" = app ]; then
      rm -rf "$BEETS/$dest.new"
      if [ "$before" != none ]; then rm -rf "$BEETS/$dest"; cp -a "$BK/files/$dest" "$BEETS/$dest"; else rm -rf "$BEETS/$dest"; fi
    elif [ "$before" = none ]; then rm -f "$BEETS/$dest"
    else cp "$BK/files/$dest" "$BEETS/$dest"; fi
  done 3< "$MAN"
  rm -rf "$BK"
}
fail() { restore; echo "STOP: $1"; echo "Put everything back; nothing changed."; exit 1; }

while IFS="$(printf '\t')" read -r kind dest before after cname py <&3; do
  if [ "$kind" = app ]; then
    rm -rf "$BEETS/$dest.new" && cp -r "$HERE/files/$dest" "$BEETS/$dest.new" || fail "Couldn't copy the new $dest."
    [ "$before" != none ] && chown -R --reference="$BEETS/$dest" "$BEETS/$dest.new" 2>/dev/null
    chmod -R a+rX "$BEETS/$dest.new"
    rm -rf "$BEETS/$dest" && mv "$BEETS/$dest.new" "$BEETS/$dest" || fail "Couldn't swap in the new $dest."
  else
    mkdir -p "$BEETS/$(dirname "$dest")" && cp "$HERE/files/$dest" "$BEETS/$dest" || fail "Couldn't write $dest."
    if [ "$before" = none ]; then chown --reference="$BEETS/$(dirname "$dest")" "$BEETS/$dest" 2>/dev/null; chmod 644 "$BEETS/$dest"; fi
  fi
  [ "$(now_of "$kind" "$dest")" = "$after" ] || fail "$dest didn't come out as built."
done 3< "$MAN"

cp "$HERE/rollback.sh" "$BEETS/scripts/rollback-$NAME.sh" && chmod 755 "$BEETS/scripts/rollback-$NAME.sh" || fail "Couldn't save the rollback script."
if [ -f "$HERE/repo.bundle" ] && mkdir -p "$BEETS/repo-backups" && cp "$HERE/repo.bundle" "$BEETS/repo-backups/$NAME.bundle"; then
  ls -1t "$BEETS/repo-backups/"*.bundle 2>/dev/null | tail -n +11 | while read -r old; do rm -f "$old"; done
  echo "Saved a copy of the code repo: $BEETS/repo-backups/$NAME.bundle"
fi

docker restart $CONTAINERS >/dev/null || echo "Note: docker restart reported a problem for:$CONTAINERS"
echo "Installed $NAME and restarted:$CONTAINERS. Waiting for Atlas and Doctor to answer..."
CHECK='import json, sys, time, urllib.request as u
o = u.build_opener(u.ProxyHandler({}))
tries = int(sys.argv[1]); want_app = sys.argv[2]; pairs = [a.split("=", 1) for a in sys.argv[3:]]
got = {}
deadline = time.time() + 240
for i in range(tries):
    if time.time() > deadline:
        break
    for label, url in pairs:
        if label in got:
            continue
        try:
            got[label] = json.load(o.open(url, timeout=20)).get("version")
        except Exception:
            pass
    if len(got) == len(pairs):
        break
    time.sleep(3)
for label, url in pairs:
    print(label + ":", got.get(label) or "no answer yet")
if want_app != "-":
    base = dict(pairs).get("Atlas", "").rsplit("/api/", 1)[0]
    try:
        html = o.open(base + "/", timeout=20).read().decode()
        print("Atlas app:", want_app if ("?v=" + want_app) in html else "not the new files (still cached?)")
    except Exception:
        print("Atlas app: no answer yet")'
ARGS=""; VIA=""; VIAPY=""
while IFS="$(printf '\t')" read -r k v1 v2 <&3; do
  case "$k" in via) VIA="$v1";; via_python) VIAPY="$v1";; url) ARGS="$ARGS $v1=$v2";; esac
done 3< "$HERE/HEALTH"
if [ -n "$VIA" ] && printf '%s\n' "$RUNNING" | grep -qx "$VIA"; then
  docker exec "$VIA" "$VIAPY" -c "$CHECK" "$TRIES" "$(cat "$HERE/APPVER")" $ARGS </dev/null 2>&1 | tail -6
else
  echo "Couldn't check the versions ($VIA isn't running)."
fi
echo "Done: $NAME. Backup: $BK"
echo "If something looks wrong, undo it with: sudo bash $BEETS/scripts/rollback-$NAME.sh"

#!/bin/bash
# Give Atlas its own API key for slskd (Joey, Dec 14: "Can I put slskd into ATLAS?", then "1." for a Soulseek page
# built in Atlas). Atlas's server uses it for the Soulseek page: downloads, search, status. The browser never sees it.
# - Makes a new random key and writes it twice: into Atlas's folder (atlas/slskd.json, readable by Atlas only) and into
#   /mnt/Main/apps/slskd/data/slskd.yml as web.authentication.api_keys.atlas, role readwrite, usable only from inside
#   the NAS's Docker networks (cidr 172.16.0.0/12). slskd reads slskd.yml again by itself; nothing restarts.
# - The key goes inside the block deepcrate's install added (its web: section), between its own marker lines, just
#   before "# <<< deepcrate". deepcrate's rollback takes that whole block out, so it would take Atlas's key with it
#   and leave slskd.yml valid; Atlas's page then says slskd refused its key.
# - Nothing here prints a key. The backup stays beside slskd.yml in slskd's own folder (slskd.yml.before-slskdkey1).
# - Reads back: slskd's log says it took the change, and Atlas's container reaches slskd with the new key. If either
#   fails, the old slskd.yml goes back and the key file goes. Rollback: scripts/rollback-slskdkey1.sh in the beets folder.
# Run with sudo. Nothing changes unless every check passes.
set -u
DATA=${STEP_DATA:-/mnt/Main/apps/slskd/data}
BEETS=${STEP_BEETS:-/mnt/Main/apps/beets/config/beets}
C=${STEP_CONTAINER:-ix-slskd-slskd-1}
AC=${STEP_ATLAS:-ix-navidrome-atlas-1}
WAS=${STEP_WAS:-42be3f5b25364a5d1ef11d209d983456a1bd1dfaab48664b0dcc8e0aa178a38a}
OWNER=${STEP_OWNER:-568:568}
YML="$DATA/slskd.yml"
OLD="$DATA/slskd.yml.before-slskdkey1"
NEW="$DATA/slskd.yml.slskdkey1"
KEYF="$BEETS/atlas/slskd.json"
UNDO="$BEETS/scripts/rollback-slskdkey1.sh"
END='# <<< deepcrate'
HERE=$(cd "$(dirname "$0")" && pwd)
stop() { echo "STOP: $1"; echo "Nothing was changed."; exit 1; }
sha() { sha256sum "$1" 2>/dev/null | cut -c1-64; }
# Inside Atlas's container: read atlas/slskd.json and ask slskd who it is with that key. Prints "ok <slskd version>",
# "http <code>" or "error <kind>", never the key. Atlas's server finds slskd the same way (slskd_url in atlas.py).
PROBE='
import json, socket, struct, urllib.request, urllib.error
try:
    c = json.load(open("/config/beets/atlas/slskd.json"))
except Exception as e:
    print("error key-file", type(e).__name__); raise SystemExit
url = c.get("url")
if not url:
    for l in open("/proc/net/route").read().splitlines()[1:]:
        f = l.split()
        if f[1] == "00000000":
            url = "http://%s:5030" % socket.inet_ntoa(struct.pack("<L", int(f[2], 16)))
op = urllib.request.build_opener(urllib.request.ProxyHandler({}))
try:
    r = op.open(urllib.request.Request(str(url).rstrip("/") + "/api/v0/application", headers={"X-API-Key": c["key"], "User-Agent": "Atlas"}), timeout=10)
    print("ok", (json.loads(r.read()).get("version") or {}).get("current", "?"))
except urllib.error.HTTPError as e:
    print("http", e.code)
except Exception as e:
    print("error", type(e).__name__)
'

[ "$(id -u)" = 0 ] || [ -n "${STEP_TEST:-}" ] || stop "Run this with sudo."
[ -e "$OLD" ] && { echo "Already installed (backup is at $OLD). Undo: sudo bash $UNDO"; exit 0; }
[ -s "$HERE/rollback.sh" ] || stop "rollback.sh is missing from the package."
[ -d "$BEETS/scripts" ] && [ -d "$BEETS/atlas" ] || stop "Can't find $BEETS/scripts and $BEETS/atlas."
[ -f "$YML" ] || stop "Can't find $YML."
[ "$(sha "$YML")" = "$WAS" ] || stop "$YML isn't the version this was made for (it has been changed). Look at it first."
[ -e "$KEYF" ] && stop "$KEYF is already there."
[ "$(grep -c -x '    api_keys:' "$YML")" = 1 ] || stop "$YML doesn't have exactly one api_keys: section where expected."
[ "$(grep -c -x "$END" "$YML")" = 1 ] || stop "$YML doesn't have deepcrate's end marker exactly once."
grep -q -E '^ +atlas:' "$YML" && stop "$YML already has an atlas key."
[ "$(grep -B1 -x "$END" "$YML" | head -1 | grep -c -E '^        [a-z_]+: ')" = 1 ] || stop "The line before deepcrate's end marker isn't part of its key (8 spaces in)."
docker ps --format '{{.Names}}' | grep -qx "$C" || stop "slskd's container ($C) isn't running, so it couldn't check the new key."
docker ps --format '{{.Names}}' | grep -qx "$AC" || stop "Atlas's container ($AC) isn't running, so it couldn't check the new key."
SAID=$(docker exec "$AC" python -I -c 'import socket, struct, urllib.request
gw = [socket.inet_ntoa(struct.pack("<L", int(l.split()[2], 16))) for l in open("/proc/net/route").read().splitlines()[1:] if l.split()[1] == "00000000"]
op = urllib.request.build_opener(urllib.request.ProxyHandler({}))
try:
    print(op.open("'"${STEP_URL:-}"'" or "http://%s:5030" % gw[0], timeout=10).status)
except Exception as e:
    print(type(e).__name__)' 2>&1 | tail -1)
[ "$SAID" = 200 ] || stop "Atlas's container can't reach slskd's web port ($SAID)."
echo "Checks passed: slskd.yml is the version this was made for, and Atlas's container reaches slskd."

KEY=$(head -c 32 /dev/urandom | od -An -tx1 | tr -d ' \n')
[ "${#KEY}" = 64 ] || stop "Couldn't make a key."
cp -a "$YML" "$OLD" && [ "$(sha "$OLD")" = "$WAS" ] || { rm -f "$OLD"; stop "Couldn't make the backup at $OLD."; }
KEY="$KEY" awk -v end="$END" '
  $0 == end { print "      # >>> atlas (slskdkey1: Atlas'"'"'s key for its Soulseek page; rollback-slskdkey1.sh in the beets scripts folder takes it out)"
              print "      atlas:"; print "        key: " ENVIRON["KEY"]; print "        role: readwrite"; print "        cidr: 172.16.0.0/12"
              print "      # <<< atlas" }
  { print }' "$OLD" > "$NEW" && chown --reference="$OLD" "$NEW" && chmod --reference="$OLD" "$NEW" \
  && [ "$(grep -c -x '      atlas:' "$NEW")" = 1 ] && [ "$(($(wc -l < "$NEW") - $(wc -l < "$OLD")))" = 6 ] \
  || { rm -f "$OLD" "$NEW"; stop "Couldn't prepare the new slskd.yml."; }
# No "url": Atlas finds slskd on the NAS through its own network's gateway, port 5030 (STEP_URL is for the tests).
( umask 077; printf '{"key": "%s", %s"note": "Atlas'"'"'s key for slskd (slskdkey1). slskd.yml has it as web.authentication.api_keys.atlas."}\n' \
    "$KEY" "${STEP_URL:+\"url\": \"$STEP_URL\", }" > "$KEYF" ) \
  && chown "$OWNER" "$KEYF" || { rm -f "$OLD" "$NEW" "$KEYF"; stop "Couldn't write $KEYF."; }
cp "$HERE/rollback.sh" "$UNDO" && chmod 755 "$UNDO" || { rm -f "$OLD" "$NEW" "$KEYF" "$UNDO"; stop "Couldn't save the rollback script."; }
back() { cat "$OLD" > "$YML"; rm -f "$KEYF" "$NEW" "$UNDO"; mv "$OLD" "$OLD.failed-$(date +%Y%m%d-%H%M%S)"; }
SINCE=$(date -u +%Y-%m-%dT%H:%M:%SZ)
# cat into the file, not a copy over it: the file keeps its owner and permissions.
cat "$NEW" > "$YML" && cmp -s "$NEW" "$YML" || { cat "$OLD" > "$YML"; rm -f "$OLD" "$NEW" "$KEYF" "$UNDO"; stop "Couldn't write $YML (old file put back)."; }
echo "Installed: Atlas's key in $YML (web.authentication.api_keys.atlas) and in $KEYF. Backup: $OLD"

SAID=""
for i in $(seq 1 30); do
  sleep 1
  SAID=$(docker logs --since "$SINCE" "$C" 2>&1 | grep -o -E 'Options updated successfully|Options \(re\)configuration rejected' | head -1)
  [ -n "$SAID" ] && break
done
if [ "$SAID" != "Options updated successfully" ]; then
  back
  echo "FAILED: slskd didn't take the new key (${SAID:-it said nothing}), so the old slskd.yml is back and the key file is gone."
  echo "  slskd's log since the change:"; docker logs --since "$SINCE" "$C" 2>&1 | grep -E 'Options|Invalid|Key|Authentication' | head -8 | sed 's/^/    /'
  exit 1
fi
echo "Read back: slskd took the change (its log: \"Options updated successfully\")."
GOT=""
for i in $(seq 1 10); do
  GOT=$(docker exec "$AC" python -I -c "$PROBE" 2>&1 | tail -1)
  case "$GOT" in ok*) break ;; esac
  sleep 1
done
case "$GOT" in
  ok*) echo "Read back: Atlas's container reaches slskd with the new key (slskd ${GOT#ok })." ;;
  *) back; echo "FAILED: Atlas's container couldn't use the new key ($GOT), so the old slskd.yml is back and the key file is gone."; exit 1 ;;
esac
echo "Done: slskdkey1. Undo: sudo bash $UNDO"

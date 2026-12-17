#!/bin/bash
# Atlas 0.6.7 server + app 0.6.9, Library Doctor 2.9 (Inbox 2.8.2):
# - Atlas and Doctor can put a contact email in their User-Agent, as MusicBrainz asks (scripts/set-contact.sh).
# - The Inbox's "plugins didn't load" note always shows the current answer (it could show one from an old lookup).
# Usage: sudo bash install.sh [you@example.com]   (the email is optional; set it later with set-contact.sh)
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
BEETS=${STEP_BEETS:-/mnt/Main/apps/beets/config/beets}
ATLURL=${STEP_ATLAS_URL:-http://127.0.0.1:8030}
DOCURL=${STEP_DOCTOR_URL:-http://127.0.0.1:8020/doctor}
ATL=ix-navidrome-atlas-1
DOC=ix-navidrome-doctor-1
BK="$BEETS/backups/contact1"
STAGE="$BEETS/scripts/.contact1"
EMAIL="${1:-}"
stop() { rm -rf "$STAGE"; echo "STOP: $1"; echo "Nothing was changed."; exit 1; }
short() { sha256sum "$1" 2>/dev/null | cut -c1-12; }

[ "$(id -u)" = 0 ] || stop "Run this with sudo."
[ -e "$BK" ] && { echo "Already installed (backup is at $BK). Set the email: sudo bash $BEETS/scripts/set-contact.sh you@example.com"; exit 0; }
if [ -n "$EMAIL" ]; then printf '%s' "$EMAIL" | grep -Eq '^[^@[:space:]()<>]{1,64}@[^@[:space:]()<>]{1,190}\.[A-Za-z]{2,}$' || stop "'$EMAIL' doesn't look like an email address."; fi
(cd "$HERE/files" && sha256sum -c --quiet ../SHA256SUMS) || stop "The package files don't match their checksums. Download it again."
[ "$(short "$BEETS/scripts/atlas.py")" = 621eeff7fe8b ] || stop "atlas.py isn't Atlas 0.6.6 (from atlas068)."
[ "$(short "$BEETS/scripts/library_doctor.py")" = c19f1d0d2cc4 ] || stop "library_doctor.py isn't Doctor 2.8."
[ "$(short "$BEETS/scripts/doctor_inbox.py")" = da2e09b6cd60 ] || stop "doctor_inbox.py isn't Inbox 2.8.1 (from lyrics1)."
[ -f "$BEETS/atlas/app6/index.html" ] || stop "Can't find the Atlas app at $BEETS/atlas/app6."
docker ps --format '{{.Names}}' | grep -qx "$ATL" || stop "Atlas ($ATL) isn't running."
docker ps --format '{{.Names}}' | grep -qx "$DOC" || stop "Doctor ($DOC) isn't running."

rm -rf "$STAGE"; mkdir -p "$STAGE" && cp "$HERE/files/scripts/"*.py "$STAGE/" && chmod 755 "$STAGE" && chmod 644 "$STAGE/"*.py || stop "Couldn't stage the new files."
PARSE='import ast,sys
for f in sys.argv[1:]:
    ast.parse(open(f, encoding="utf-8").read(), f)'
docker exec "$DOC" /venv/bin/python -c "$PARSE" /config/beets/scripts/.contact1/library_doctor.py /config/beets/scripts/.contact1/doctor_inbox.py || stop "Doctor's Python couldn't read the new Doctor files."
docker exec "$ATL" python -c "$PARSE" /config/beets/scripts/.contact1/atlas.py || stop "Atlas's Python couldn't read the new atlas.py."
rm -rf "$STAGE"

mkdir -p "$BK/scripts" && cp -a "$BEETS/scripts/atlas.py" "$BEETS/scripts/library_doctor.py" "$BEETS/scripts/doctor_inbox.py" "$BK/scripts/" && cp -a "$BEETS/atlas/app6" "$BK/app6" || { rm -rf "$BK"; stop "Couldn't make the backup."; }
restore() { cp "$BK/scripts/"*.py "$BEETS/scripts/"; rm -rf "$BEETS/atlas/app6" "$BEETS/atlas/app6.new"; cp -a "$BK/app6" "$BEETS/atlas/app6"; rm -rf "$BK"; }
for f in atlas.py library_doctor.py doctor_inbox.py; do
  cp "$HERE/files/scripts/$f" "$BEETS/scripts/$f" || { restore; echo "STOP: couldn't write $f. Put everything back; nothing changed."; exit 1; }
done
rm -rf "$BEETS/atlas/app6.new" && cp -r "$HERE/files/atlas/app6" "$BEETS/atlas/app6.new" || { restore; echo "STOP: couldn't copy the new app. Put everything back; nothing changed."; exit 1; }
chown -R --reference="$BEETS/atlas/app6" "$BEETS/atlas/app6.new" 2>/dev/null
chmod -R a+rX "$BEETS/atlas/app6.new"
rm -rf "$BEETS/atlas/app6" && mv "$BEETS/atlas/app6.new" "$BEETS/atlas/app6" || { restore; echo "STOP: couldn't swap in the new app. Put everything back; nothing changed."; exit 1; }
cp "$HERE/rollback.sh" "$BEETS/scripts/rollback-contact1.sh" && cp "$HERE/set-contact.sh" "$BEETS/scripts/set-contact.sh" && chmod 755 "$BEETS/scripts/rollback-contact1.sh" "$BEETS/scripts/set-contact.sh"
if [ -n "$EMAIL" ]; then bash "$BEETS/scripts/set-contact.sh" "$EMAIL" | head -2; fi

docker restart "$DOC" "$ATL" >/dev/null
echo "Restarted Doctor and Atlas. Waiting for both to answer..."
CHECK='import json,sys,time,urllib.request as u
o=u.build_opener(u.ProxyHandler({}))
doc,atl=sys.argv[1],sys.argv[2]
get=lambda url: json.load(o.open(url, timeout=30))
s=v=None
for i in range(60):
    try: s=s or get(doc+"/api/state")
    except Exception: pass
    try: v=v or get(atl+"/api/status")
    except Exception: pass
    if s and v: break
    time.sleep(3)
print("Doctor:", s["version"] if s else "no answer yet")
print("Atlas version:", v["version"] if v else "no answer yet")
try:
    h=o.open(atl+"/",timeout=20).read().decode(); print("New Atlas app:", "0.6.9" if "real.js?v=0.6.9" in h else "not the 0.6.9 files")
except Exception as e: print("New Atlas app: no answer yet")
p=None
for i in range(40):
    try: p=get(doc+"/api/inbox").get("plugins")
    except Exception: p=None
    if p: break
    time.sleep(3)
if p: print("Plugins Doctor cannot load:", ", ".join(p.get("missing") or []) or "none")'
docker exec "$DOC" /venv/bin/python -c "$CHECK" "$DOCURL" "$ATLURL" 2>&1 | tail -5
docker logs --tail 30 "$ATL" 2>&1 | grep -o "User-Agent .*" | tail -1
echo "Installed. Backup: $BK"
[ -n "$EMAIL" ] || echo "Add the email when you have it: sudo bash $BEETS/scripts/set-contact.sh you@example.com"

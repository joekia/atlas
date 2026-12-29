#!/bin/bash
# Packs ATLAS and ATLAS Canary, both built from one commit, for the NAS to sign and publish (tools/publish.py there). It publishes nothing.
#   swift/pack-update.sh COMMIT ATLAS.app "ATLAS Canary.app" FOLDER
# FOLDER/COMMIT then has ATLAS.zip, "ATLAS Canary.zip" and build.json with their sums. build.json comes last: a folder without it is
# not whole. The commit has to be on the NAS too, or nobody there could tell what this is.
set -euo pipefail
stop() { echo "pack-update: $*" >&2; exit 1; }
[ $# = 4 ] || stop "say the commit, ATLAS, Canary and the folder"
COMMIT="$1" INTO="$4/$1"
[ "${#COMMIT}" = 40 ] || stop "say the commit in full"
says() { plutil -extract "$2" raw -o - "$1/Contents/Info.plist" 2>/dev/null || true; }
looked() {   # an app, and the identifier it has to have
  codesign --verify --deep --strict "$1" 2>/dev/null || stop "$1 is not whole"
  local signed; signed="$(codesign -dv "$1" 2>&1)"
  [[ "$signed" =~ TeamIdentifier=[A-Z0-9]{10}($|[[:space:]]) ]] || stop "$1 is not signed with the certificate of this Mac. The app in use would not take it"
  [ "$(says "$1" CFBundleIdentifier)" = "$2" ] || stop "$1 is not $2"
  [ "$(says "$1" ATLASCommit)" = "$COMMIT" ] && [ "$(cat "$1/Contents/Resources/commit.txt")" = "$COMMIT" ] || stop "$1 is not from ${COMMIT:0:7}"
}
looked "$2" local.atlas.swift
looked "$3" local.atlas.swift.canary
[ -d "$4" ] || stop "there is no folder $4"
[ ! -e "$INTO/build.json" ] || { echo "pack-update: ${COMMIT:0:7} is there already"; exit 0; }
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
one() {   # an app, and the name it has when it is unpacked
  mkdir "$WORK/$3"
  ditto "$1" "$WORK/$3/$2.app"   # ATLAS is kept under another ending until it goes out
  ditto -c -k --norsrc --noextattr --noacl --keepParent "$WORK/$3/$2.app" "$WORK/$2.zip"
  [ "$(stat -f %z "$WORK/$2.zip")" -lt 100000000 ] || stop "$2.zip is over 100 MB, which GitHub does not take"
}
one "$2" ATLAS release & A=$!
one "$3" "ATLAS Canary" canary & B=$!
wait $A || exit 1
wait $B || exit 1
says_file() { printf '{"name": "%s.zip", "sha256": "%s", "size": %s}' "$1" "$(shasum -a 256 "$WORK/$1.zip" | cut -d' ' -f1)" "$(stat -f %z "$WORK/$1.zip")"; }
printf '{"commit": "%s", "atlas": %s, "canary": %s}\n' "$COMMIT" "$(says_file ATLAS)" "$(says_file "ATLAS Canary")" >"$WORK/build.json"
mkdir -p "$INTO"
cp "$WORK/ATLAS.zip" "$WORK/ATLAS Canary.zip" "$INTO/"
# What arrived, not what was sent.
for name in ATLAS "ATLAS Canary"; do cmp -s "$WORK/$name.zip" "$INTO/$name.zip" || stop "$name.zip did not arrive whole. Run this again"; done
cp "$WORK/build.json" "$INTO/build.json.part" && mv "$INTO/build.json.part" "$INTO/build.json"
echo "pack-update: ${COMMIT:0:7} is at $INTO"

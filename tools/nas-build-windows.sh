#!/usr/bin/env bash
# Builds ATLAS for Windows on the NAS, finished and packed. The twin of tools/package-mac.sh.
#   tools/nas-build-windows.sh <file.zip>
#   tools/nas-build-windows.sh <folder>/ATLAS.exe    not packed: for the folder Joey's PC takes it from (docs/WINDOWS.md)
#
# In the zip is one file, ATLAS.exe. It needs nothing beside it, and nothing on the PC that Windows 11 does not have. On its
# last line this says the name of the Rust side it was built from, which it has built in (tools/native-id.py).
#
# It is made with MinGW, the free compiler, because Microsoft's runs on Windows only (Joey, Dec 26, 2026: "Yes, on the NAS").
# If it runs badly on a real PC, tools/package-windows.ps1 makes the same app there, with Microsoft's.
#
# It is built from the commit this folder is at, and says no when a file it is built from was changed since. Then it is looked
# through, and started once in Wine, by itself in an empty folder.
set -euo pipefail
HERE="$(cd "$(dirname "$0")/.." && pwd)"
say() { echo "nas-build-windows: $*" >&2; }
stop() { say "$*"; exit 1; }
ZIP="${1:-}"
[ -n "$ZIP" ] || stop "name the file to pack it into"
NATIVE="$(python3 "$HERE/tools/native-id.py" HEAD)"
[ "$NATIVE" = "$(python3 "$HERE/tools/native-id.py")" ] && git -c safe.directory="$HERE" -C "$HERE" diff --quiet HEAD -- app engine tools/mingw ||
  stop "something it is built from is not committed yet"
VERSION="$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))["version"])' "$HERE/app/tauri.conf.json")"
. "$HERE/tools/mingw/mingw.sh"
say "building version $VERSION, Rust side $NATIVE"
with_mingw "$BUILD_APP --release" -e ATLAS_NATIVE="$NATIVE"
PROGRAM="$CACHE/target-try/$TARGET/release/atlas-desktop.exe"

WORK="$(mktemp -d "$HOME/.cache/atlas-windows.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT
cp "$PROGRAM" "$WORK/ATLAS.exe"
python3 "$HERE/tools/mingw/look.py" "$WORK/ATLAS.exe" "$NATIVE" "$VERSION"
wine_is_ready
wine alone.sh --network none -v "$WORK":/new
mkdir -p "$(dirname "$ZIP")"
if [ "$(basename "$ZIP")" = ATLAS.exe ]; then
  # Whole or not at all: somebody may be copying it.
  cp "$WORK/ATLAS.exe" "$ZIP.part"
  mv "$ZIP.part" "$ZIP"
  say "put at $ZIP"
  echo "$NATIVE"
  exit 0
fi
python3 - "$WORK/ATLAS.exe" "$ZIP" <<'PY'
import sys, zipfile
with zipfile.ZipFile(sys.argv[2], "w", zipfile.ZIP_DEFLATED, compresslevel=9) as pack:
    pack.write(sys.argv[1], "ATLAS.exe")
PY
say "packed: $ZIP ($(du -h --apparent-size "$ZIP" | cut -f1))"
echo "$NATIVE"

#!/bin/bash
# Builds ATLAS for the iPhone and iPad, unsigned, and packs it for the Mac's ATLAS to bring to them (put.sh signs it then).
#   ATLAS_COMMIT=... swift/phone/pack.sh OUT.zip      run build-engine.sh --ios first
set -euo pipefail
OUT="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
cd "$(dirname "$0")/.."
[ -e build ] || { mkdir -p build.noindex; ln -s build.noindex build; }
xcodebuild -quiet -project ATLAS.xcodeproj -scheme ATLAS -configuration Release -destination "generic/platform=iOS" \
  -derivedDataPath build/xcode-device CODE_SIGNING_ALLOWED=NO build
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
APP="$WORK/ATLAS.app"
ditto build/xcode-device/Build/Products/Release-iphoneos/ATLAS.app "$APP"
rm -rf "$APP/_CodeSignature" "$APP/embedded.mobileprovision"
if [ -n "${ATLAS_COMMIT:-}" ]; then
  echo "$ATLAS_COMMIT" >"$APP/commit.txt"
  plutil -replace ATLASCommit -string "$ATLAS_COMMIT" "$APP/Info.plist"
  if WHEN="$(git show -s --format=%ct "$ATLAS_COMMIT" 2>/dev/null)"; then plutil -replace ATLASWritten -string "$WHEN" "$APP/Info.plist"; fi
fi
rm -f "$OUT"
ditto -c -k --norsrc --noextattr --noacl --keepParent "$APP" "$OUT"
./forget-builds.sh
echo "pack-phone: $OUT"

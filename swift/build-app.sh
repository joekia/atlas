#!/bin/bash
# Builds ATLAS.app for this Mac, ready to open. Run build-engine.sh first, once after each pull.
#   swift/build-app.sh            the app: swift/build/ATLAS.app
#   swift/build-app.sh --canary   the same as ATLAS Canary, with a name, an icon and folders of its own: swift/build/ATLAS Canary.app
#   swift/build-app.sh --trial    the same with a trial mode, for tests and measuring: swift/build/trial/ATLAS.app
# ATLAS_COMMIT is written into it when it is given. ATLAS_PHONE is a zip from phone/pack.sh: the app then brings it to the iPhone and iPad. It is signed with the Apple certificate that Xcode made on this Mac, if there
# is one: then the Mac takes the next build for the same app and does not ask about the keychain again. Without one it does.
set -euo pipefail
cd "$(dirname "$0")"
OUT=build WORK=build/xcode NAME=ATLAS MORE=()
case "${1:-}" in
  "") ;;
  --canary) NAME="ATLAS Canary" MORE=("ATLAS_NAME=ATLAS Canary" ATLAS_ID=local.atlas.swift.canary ATLAS_ICON=CanaryIcon) ;;
  --trial) OUT=build/trial WORK=build/xcode-trial MORE=(SWIFT_ACTIVE_COMPILATION_CONDITIONS=ATLAS_TRIAL PRODUCT_BUNDLE_IDENTIFIER=local.atlas.swift.trial) ;;
  *) echo "build-app: say nothing, --canary or --trial" >&2; exit 1 ;;
esac
[ -e build ] || { mkdir -p build.noindex; ln -s build.noindex build; }
mkdir -p "$OUT"
xcodebuild -quiet -project ATLAS.xcodeproj -scheme ATLAS -configuration Release -destination 'platform=macOS,arch=arm64' \
  -derivedDataPath "$WORK" ARCHS=arm64 ONLY_ACTIVE_ARCH=YES ${MORE[@]+"${MORE[@]}"} build
APP="$OUT/$NAME.app"
rm -rf "$APP"
mv "$WORK/Build/Products/Release/$NAME.app" "$OUT/"   # not copied: the Mac would go on listing the second one
if [ "$OUT" = build ]; then
  if [ -n "${ATLAS_COMMIT:-}" ]; then
    echo "$ATLAS_COMMIT" > "$APP/Contents/Resources/commit.txt"
    plutil -replace ATLASCommit -string "$ATLAS_COMMIT" "$APP/Contents/Info.plist"
    if WHEN="$(git show -s --format=%ct "$ATLAS_COMMIT" 2>/dev/null)"; then plutil -replace ATLASWritten -string "$WHEN" "$APP/Contents/Info.plist"; fi
  fi
  if [ -n "${ATLAS_PHONE:-}" ]; then
    cp "$ATLAS_PHONE" "$APP/Contents/Resources/phone.zip"
    cp phone/put.sh "$APP/Contents/Resources/put.sh"
  fi
  WHO="$(security find-identity -v -p codesigning | awk '/Apple Development/ { print $2; exit }')"
  codesign --force --timestamp=none --sign "${WHO:--}" "$APP" 2>/dev/null
  codesign --verify --deep --strict "$APP"
fi
./forget-builds.sh
echo "build-app: $PWD/$APP"

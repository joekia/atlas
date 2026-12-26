#!/bin/bash
# Builds "ATLAS Swift.app" for this Mac, ready to open. Run build-engine.sh first, once after each pull.
#   swift/build-app.sh            the app: swift/build/ATLAS Swift.app
#   swift/build-app.sh --trial    the same with a trial mode, for tests and measuring: swift/build/trial/ATLAS Swift.app
set -euo pipefail
cd "$(dirname "$0")"
OUT=build WORK=build/xcode MORE=()
if [ "${1:-}" = --trial ]; then
  OUT=build/trial WORK=build/xcode-trial MORE=(SWIFT_ACTIVE_COMPILATION_CONDITIONS=ATLAS_TRIAL PRODUCT_BUNDLE_IDENTIFIER=local.atlas.swift.trial)
fi
mkdir -p "$OUT"
xcodebuild -quiet -project ATLAS.xcodeproj -scheme ATLAS -configuration Release -destination 'platform=macOS,arch=arm64' \
  -derivedDataPath "$WORK" ARCHS=arm64 ONLY_ACTIVE_ARCH=YES ${MORE[@]+"${MORE[@]}"} build
rm -rf "$OUT/ATLAS Swift.app"
cp -R "$WORK/Build/Products/Release/ATLAS Swift.app" "$OUT/"
echo "build-app: $PWD/$OUT/ATLAS Swift.app"

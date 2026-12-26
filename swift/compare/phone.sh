#!/bin/bash
# Pictures of the iPhone or iPad app in Apple's simulator, with the pretend server's songs. It makes no sound and is closed again.
#   compare/phone.sh <simulator's id> [--build] <screen>...
# A screen is a name as in Start.walk: library, "album al-1", "now queue", settings. The simulator has to be running
# (xcrun simctl list devices booted). The pictures: build/pictures/phone-1.png and on, and all side by side in phone.png.
set -euo pipefail
cd "$(dirname "$0")/.."
DEVICE="$1" ID=local.atlas.swift.trial; shift
APP="build/xcode-phone/Build/Products/Debug-iphonesimulator/ATLAS Swift.app"
if [ "${1:-}" = --build ]; then
  shift
  xcodebuild -quiet -project ATLAS.xcodeproj -scheme ATLAS -configuration Debug -destination "platform=iOS Simulator,id=$DEVICE" -derivedDataPath build/xcode-phone \
    ARCHS=arm64 ONLY_ACTIVE_ARCH=YES 'SWIFT_ACTIVE_COMPILATION_CONDITIONS=DEBUG ATLAS_TRIAL' PRODUCT_BUNDLE_IDENTIFIER=$ID build
fi
WORK="$(mktemp -d)"
mkfifo "$WORK/in"
../shared/target/release/examples/pretend build/songs < "$WORK/in" > "$WORK/address" 2>/dev/null &
SERVER=$!
exec 9> "$WORK/in"
trap 'xcrun simctl terminate "$DEVICE" $ID >/dev/null 2>&1 || true; exec 9>&-; wait $SERVER 2>/dev/null || true; rm -rf "$WORK"' EXIT
until [ -s "$WORK/address" ]; do sleep 0.05; done
xcrun simctl install "$DEVICE" "$APP"
SIMCTL_CHILD_ATLAS_TRY="$(cat "$WORK/address")" SIMCTL_CHILD_ATLAS_TRY_SHOWS=bar SIMCTL_CHILD_ATLAS_TRY_SCREEN="$WORK/screen" xcrun simctl launch "$DEVICE" $ID >/dev/null
sleep 6
mkdir -p build/pictures
N=0 ALL=()
for one in "$@"; do
  echo "$one" > "$WORK/screen"
  sleep 2.5
  N=$((N + 1))
  xcrun simctl io "$DEVICE" screenshot "build/pictures/phone-$N.png" >/dev/null 2>&1
  ALL+=(-i "build/pictures/phone-$N.png")
done
xcrun simctl spawn "$DEVICE" launchctl list > "$WORK/runs"
grep -q $ID "$WORK/runs" || { echo "phone.sh: the app closed by itself" >&2; exit 1; }
[ $N -lt 2 ] || ffmpeg -loglevel error -y "${ALL[@]}" -filter_complex "hstack=inputs=$N,scale=$((N * 480)):-1" build/pictures/phone.png
echo "phone.sh: $N pictures in $PWD/build/pictures"

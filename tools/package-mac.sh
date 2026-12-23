#!/bin/bash
# Builds ATLAS.app for Macs with an Apple chip, on a Mac:
#   tools/package-mac.sh --install      and puts it in Applications, and opens it
#   tools/package-mac.sh --zip <file>   and packs it, for an update (GitHub's Mac does this, which may be an Intel one)
#
# The app gets the name of its Rust side built in (tools/native-id.py), so it can tell which updates fit it.
# It is signed with no name ("ad hoc"), which is all a Mac asks of an app that was not downloaded in a browser.
# The sign-in, the queue, the downloads and the settings are kept outside the app, so a new one finds them.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
say() { echo "package-mac: $*"; }
stop() { say "$*" >&2; exit 1; }

WHAT="${1:-}"
ZIP="${2:-}"
case "$WHAT" in
  --install) ;;
  --zip) [ -n "$ZIP" ] || stop "name the file to pack it into" ;;
  *) stop "say --install, or --zip and a file" ;;
esac
[ "$(uname -s)" = Darwin ] || stop "this needs a Mac"
FOR="" OUT=release
if [ "$(uname -m)" != arm64 ]; then
  [ "$WHAT" = --zip ] || stop "ATLAS runs on a Mac with an Apple chip, and this one has none"
  FOR=aarch64-apple-darwin OUT=aarch64-apple-darwin/release
fi
for tool in cargo python3 sips iconutil codesign ditto plutil; do
  command -v "$tool" >/dev/null || stop "$tool is not on this Mac"
done
if [ "$WHAT" = --install ] && { pgrep -x ATLAS >/dev/null || pgrep -x atlas-desktop >/dev/null; }; then
  stop "ATLAS is open. Close it, then run this again"
fi

NATIVE="$(python3 "$ROOT/tools/native-id.py")"
VERSION="$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))["version"])' "$ROOT/app/tauri.conf.json")"
say "building version $VERSION, Rust side $NATIVE. The first time takes some minutes."
export ATLAS_NATIVE="$NATIVE" MACOSX_DEPLOYMENT_TARGET=14.2
(cd "$ROOT/app" && cargo build --release --locked --features tauri/custom-protocol ${FOR:+--target "$FOR"})
PROGRAM="${CARGO_TARGET_DIR:-$ROOT/app/target}/$OUT/atlas-desktop"
[ -f "$PROGRAM" ] || stop "the built program is not at $PROGRAM"

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
APP="$WORK/ATLAS.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" "$WORK/ATLAS.iconset"
cp "$PROGRAM" "$APP/Contents/MacOS/ATLAS"
chmod 755 "$APP/Contents/MacOS/ATLAS"
sed "s/VERSION/$VERSION/" "$ROOT/app/mac/Info.plist" > "$APP/Contents/Info.plist"
plutil -lint -s "$APP/Contents/Info.plist"
for size in 16 32 128 256 512; do
  sips -z $size $size "$ROOT/app/icons/icon.png" --out "$WORK/ATLAS.iconset/icon_${size}x${size}.png" >/dev/null
  [ $size = 512 ] || sips -z $((size * 2)) $((size * 2)) "$ROOT/app/icons/icon.png" --out "$WORK/ATLAS.iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$WORK/ATLAS.iconset" -o "$APP/Contents/Resources/ATLAS.icns"
codesign --force --sign - --identifier local.atlas.desktop "$APP"
codesign --verify --deep --strict "$APP"

if [ "$WHAT" = --zip ]; then
  mkdir -p "$(dirname "$ZIP")"
  # Without the notes macOS hangs on files: in a pack they turn into files of their own.
  ditto -c -k --norsrc --noextattr --noacl --keepParent "$APP" "$ZIP"
  say "packed: $ZIP"
  exit 0
fi

PLACE=/Applications/ATLAS.app
if [ -e "$PLACE" ]; then
  mv "$PLACE" "$WORK/before.app" || stop "the ATLAS.app in Applications could not be replaced"
fi
if ! ditto "$APP" "$PLACE"; then
  rm -rf "$PLACE"
  [ -e "$WORK/before.app" ] && mv "$WORK/before.app" "$PLACE"
  stop "ATLAS.app could not be put in Applications. What was there is back"
fi
say "ATLAS $VERSION is in Applications."
open "$PLACE"

#!/bin/bash
# Builds the engine for the Swift app: the Rust side as a library, and the Swift functions that call it.
#   swift/build-engine.sh          for this Mac
#   swift/build-engine.sh --ios    and for the iPhone, the iPad and their simulator
#
# What comes out is not kept in git. Run it after a pull, and after a change to engine/, shared/ or swift/bridge/.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
KIT="$HERE/AtlasKit"
OUT="$HERE/bridge/target"
say() { echo "build-engine: $*"; }

export MACOSX_DEPLOYMENT_TARGET=15.0 IPHONEOS_DEPLOYMENT_TARGET=18.0
TARGETS=(aarch64-apple-darwin)
[ "${1:-}" = --ios ] && TARGETS+=(aarch64-apple-ios aarch64-apple-ios-sim)

cd "$HERE/bridge"
# The Swift functions are read out of the built library itself.
cargo build --release --lib --target aarch64-apple-darwin
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
cargo run --release --quiet --features bindgen --bin bindgen -- generate --language swift --no-format \
  --out-dir "$WORK/swift" "$OUT/aarch64-apple-darwin/release/libatlas_bridge.a"

mkdir -p "$WORK/headers/atlas_bridgeFFI"
cp "$WORK/swift/atlas_bridgeFFI.h" "$WORK/headers/atlas_bridgeFFI/"
cp "$WORK/swift/atlas_bridgeFFI.modulemap" "$WORK/headers/atlas_bridgeFFI/module.modulemap"
PARTS=()
for target in "${TARGETS[@]}"; do
  [ "$target" = aarch64-apple-darwin ] || cargo build --release --lib --target "$target"
  PARTS+=(-library "$OUT/$target/release/libatlas_bridge.a" -headers "$WORK/headers")
done
rm -rf "$WORK/AtlasEngine.xcframework"
xcodebuild -create-xcframework "${PARTS[@]}" -output "$WORK/AtlasEngine.xcframework" >/dev/null

mkdir -p "$KIT/Engine" "$KIT/Sources/AtlasBridge"
rm -rf "$KIT/Engine/AtlasEngine.xcframework"
mv "$WORK/AtlasEngine.xcframework" "$KIT/Engine/"
cmp -s "$WORK/swift/atlas_bridge.swift" "$KIT/Sources/AtlasBridge/atlas_bridge.swift" || cp "$WORK/swift/atlas_bridge.swift" "$KIT/Sources/AtlasBridge/"
say "done: ${TARGETS[*]}"

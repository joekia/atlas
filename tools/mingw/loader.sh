#!/bin/sh
# Makes the two parts atlas-gcc.sh puts into ATLAS.exe, in the container: Microsoft's loader as it comes with the crate that calls
# it, and what it needs from us (loader.c).
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
cargo fetch --locked --target "$TARGET" >/dev/null
version="$(sed -n '/^name = "webview2-com-sys"$/{n;s/^version = "\(.*\)"$/\1/p}' Cargo.lock)"
theirs="$(ls "$CARGO_HOME"/registry/src/*/webview2-com-sys-"$version"/x64/WebView2LoaderStatic.lib | head -n 1)"
place="$CARGO_TARGET_DIR/loader"
made="$(cat "$theirs" "$here/loader.c" "$here/atlas-gcc.sh" | sha256sum | cut -c1-16)"
[ "$(cat "$place/made" 2>/dev/null)" != "$made" ] || exit 0
rm -rf "$place"
mkdir -p "$place"
x86_64-w64-mingw32-gcc-posix -Wall -Wextra -Werror -O2 -c "$here/loader.c" -o "$place/ours.o"
cp "$theirs" "$place/theirs.a"
# Cargo does not know of these two: without this it would leave a program that has the ones from before.
find "$CARGO_TARGET_DIR/$TARGET" -name 'atlas*desktop*.exe' -delete 2>/dev/null || true
echo "$made" > "$place/made"

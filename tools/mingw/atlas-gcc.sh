#!/bin/sh
# Links ATLAS.exe with Microsoft's loader for the web view in it (loader.c). It goes first: what is found there is not looked
# for in WebView2Loader.dll any more. Rust goes by the end of this file's name to know what to say to it.
exec x86_64-w64-mingw32-gcc-posix "$CARGO_TARGET_DIR/loader/ours.o" -Wl,--whole-archive "$CARGO_TARGET_DIR/loader/theirs.a" -Wl,--no-whole-archive "$@" -lole32 -ladvapi32

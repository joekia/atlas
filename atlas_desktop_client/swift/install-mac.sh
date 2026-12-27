#!/bin/bash
# Puts the ATLAS that build-app.sh built into Applications, as the one that is used.
#   swift/install-mac.sh          today's ATLAS (local.atlas.desktop), if it stands there, is moved aside and kept whole:
#                                 "/Applications/ATLAS (before Swift).app". An earlier one of this version is
#                                 replaced, and kept for swift/release.sh --back.
#   swift/install-mac.sh --back   today's ATLAS is ATLAS again, and this one is put back into swift/build
# Neither may be open. Both keep their own sign-in, settings and downloads: nothing of today's is changed. What was set there and
# never here is copied over the first time: autoplay, mixing, the sound's way out, the daily mix, pins, and what was picked for artists.
set -euo pipefail
cd "$(dirname "$0")"
# For trying it on copies.
APPS="${ATLAS_APPS:-/Applications}" SUPPORT="${ATLAS_SUPPORT:-$HOME/Library/Application Support}" BUILT="${ATLAS_BUILT:-$PWD/build/ATLAS.app}"
PLACE="$APPS/ATLAS.app" ASIDE="$APPS/ATLAS (before Swift).app" NEXT="$APPS/.ATLAS-next.app" WAS="$APPS/.ATLAS-was.app"
KEEP="${ATLAS_KEEP:-$PWD/canary.noindex}"
OLD=local.atlas.desktop NEW=local.atlas.swift
say() { echo "install-mac: $*"; }
stop() { say "$*" >&2; exit 1; }
who() { plutil -extract CFBundleIdentifier raw "$1/Contents/Info.plist" 2>/dev/null || true; }
closed() { [ "$APPS" = /Applications ] || return 0; if pgrep -fl "/ATLAS[^/]*\.app/Contents/MacOS/ATLAS( Swift)?$" >/dev/null; then stop "ATLAS is open. Quit it, then run this again. Nothing was changed"; fi; }

for left in "$NEXT" "$WAS"; do [ ! -e "$left" ] || stop "\"$left\" is left from a time before. Look at it first. Nothing was changed"; done

if [ "${1:-}" = --back ]; then
  closed
  [ "$(who "$ASIDE")" = "$OLD" ] || stop "there is no ATLAS from before in $APPS. Nothing was changed"
  [ "$(who "$PLACE")" = "$NEW" ] || stop "what stands at $PLACE is not the Swift version. Nothing was changed"
  mv "$PLACE" "$WAS"
  mv "$ASIDE" "$PLACE" || { mv "$WAS" "$PLACE"; stop "it could not be moved. All is as it was"; }
  mkdir -p "$(dirname "$BUILT")"
  rm -rf "$BUILT"
  mv "$WAS" "$BUILT"
  say "today's ATLAS is in $APPS again. The Swift version is at $BUILT"
  exit 0
fi
[ -z "${1:-}" ] || stop "say nothing, or --back"

[ "$(who "$BUILT")" = "$NEW" ] && codesign --verify --deep --strict "$BUILT" || stop "there is no whole ATLAS at $BUILT. Run build-app.sh first"
closed
there="$(who "$PLACE")"
if [ -e "$PLACE" ]; then
  case "$there" in
    "$OLD") [ ! -e "$ASIDE" ] || stop "\"$ASIDE\" is there already. Nothing was changed" ;;
    "$NEW") ;;
    *) stop "what stands at $PLACE is neither ATLAS. Nothing was changed" ;;
  esac
fi

# All of it is in Applications before anything there moves. The rest is names.
ditto "$BUILT" "$NEXT" && codesign --verify --deep --strict "$NEXT" || { rm -rf "$NEXT"; stop "it could not be copied to $APPS. Nothing was changed"; }
if [ -e "$PLACE" ]; then mv "$PLACE" "$WAS" || { rm -rf "$NEXT"; stop "the ATLAS there could not be moved. Nothing was changed"; }; fi
mv "$NEXT" "$PLACE" || { [ ! -e "$WAS" ] || mv "$WAS" "$PLACE"; rm -rf "$NEXT"; stop "it could not be put in place. All is as it was"; }
if [ "$there" = "$OLD" ]; then
  mv "$WAS" "$ASIDE"
  mkdir -p "$SUPPORT/$NEW"
  for one in autoplay.json mix.json sound-out.json daily-mix.json pins.json picks; do
    if [ -e "$SUPPORT/$OLD/$one" ] && [ ! -e "$SUPPORT/$NEW/$one" ]; then ditto "$SUPPORT/$OLD/$one" "$SUPPORT/$NEW/$one" && say "taken over: $one"; fi
  done
  say "today's ATLAS is kept as \"$ASIDE\""
elif [ -e "$WAS" ]; then
  mkdir -p "$KEEP/before"
  rm -rf "$KEEP/before/ATLAS.kept"
  mv "$WAS" "$KEEP/before/ATLAS.kept"
fi
if [ "$APPS" = /Applications ]; then
  # What was built and is lying around goes by the same name. In a folder that ends like this the Mac's search does not look. The
  # one that was used from there until now is taken away: the Dock would go on opening it.
  if [ -d build ] && [ ! -L build ] && [ ! -e build.noindex ]; then mv build build.noindex && ln -s build.noindex build; fi
  rm -rf "build/ATLAS Swift.app"
fi
[ ! -x forget-builds.sh ] || ./forget-builds.sh
say "ATLAS is in $APPS"

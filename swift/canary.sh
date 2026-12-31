#!/bin/bash
# Brings ATLAS Canary up to date and opens it. It stands beside ATLAS, in Applications, and has a sign-in, settings and downloads of
# its own. The library is the real one: what is changed there is changed.
#   swift/canary.sh            the newest that is in main on the NAS
#   swift/canary.sh COMMIT     another commit or branch
#   swift/canary.sh --quiet [COMMIT]   the same, for a session that works by itself: it opens nothing, and leaves a Canary that is open alone
# It is built from a folder of its own (canary.noindex/source), so nothing half done gets in. ATLAS is built from the same commit at
# the same time and kept ready: swift/release.sh puts that one into Applications once Canary was found good. Both are packed for the
# NAS as well (pack-update.sh), which signs and publishes them for the apps that update themselves: that waits for a GO.
set -euo pipefail
cd "$(dirname "$0")"
APPS="${ATLAS_APPS:-/Applications}" KEEP="${ATLAS_KEEP:-$PWD/canary.noindex}"
SOURCE="$PWD/canary.noindex/source" PLACE="$APPS/ATLAS Canary.app" NEXT="$APPS/.ATLAS-Canary-next.app" WAS="$APPS/.ATLAS-Canary-was.app"
NAS="${ATLAS_FOR_MAC:-/Volumes/documents/code/atlas_app/atlas-for-mac}"
QUIET=
if [ "${1:-}" = --quiet ]; then QUIET=1; shift; fi
say() { echo "canary: $*"; }
stop() { say "$*" >&2; exit 1; }
isOpen() { [ "$APPS" = /Applications ] && pgrep -f "^/Applications/ATLAS Canary\.app/Contents/MacOS/" >/dev/null; }
from() { cat "$1/Contents/Resources/commit.txt" 2>/dev/null || true; }

# A commit that is on this Mac already needs no NAS.
git fetch -q origin 2>/dev/null || { [ -n "${1:-}" ] && git cat-file -e "$1^{commit}" 2>/dev/null; } || stop "the NAS could not be reached. Connect its documents folder in Finder, then run this again"
COMMIT="$(git rev-parse -q --verify "${1:-origin/main}^{commit}")" || stop "there is no \"$1\""
SHORT="${COMMIT:0:7}"
if [ "$(from "$PLACE")" = "$COMMIT" ] && [ "$(from "$KEEP/ready/ATLAS.kept")" = "$COMMIT" ]; then
  say "it is up to date ($SHORT)"
else
  git cat-file -e "$COMMIT:swift/App/Assets.xcassets/CanaryIcon.appiconset/Contents.json" 2>/dev/null || stop "$SHORT is from before there was a Canary. Nothing was changed"
  if [ -e "$SOURCE/.git" ]; then git -C "$SOURCE" checkout -q --detach --force "$COMMIT"
  else mkdir -p "$(dirname "$SOURCE")" && git worktree prune && git worktree add -q --detach "$SOURCE" "$COMMIT"; fi
  say "building $SHORT. The first time takes some minutes, after that it is quicker"
  LOG="$PWD/canary.noindex/log.txt"
  # Canary brings the iPhone and iPad theirs (phone/). ATLAS does not yet: that waits for a GO.
  PHONE="" IOS=""
  if [ -x "$SOURCE/swift/phone/pack.sh" ]; then PHONE="$SOURCE/swift/build/phone.zip" IOS=--ios; fi
  { "$SOURCE/swift/build-engine.sh" $IOS && { [ -z "$PHONE" ] || ATLAS_COMMIT="$COMMIT" "$SOURCE/swift/phone/pack.sh" "$PHONE"; } && ATLAS_PHONE="$PHONE" ATLAS_COMMIT="$COMMIT" "$SOURCE/swift/build-app.sh" --canary && ATLAS_COMMIT="$COMMIT" "$SOURCE/swift/build-app.sh"; } >"$LOG" 2>&1 \
    || { tail -5 "$LOG" >&2; stop "it could not be built. All is as it was. What went wrong is in $LOG"; }
  NEW="$SOURCE/swift/build/ATLAS Canary.app"
  [ "$(plutil -extract CFBundleIdentifier raw "$NEW/Contents/Info.plist")" = local.atlas.swift.canary ] || stop "what was built is not Canary. Nothing was changed"
  if [ -e "$PLACE" ] && [ "$(plutil -extract CFBundleIdentifier raw "$PLACE/Contents/Info.plist")" != local.atlas.swift.canary ]; then stop "what stands at $PLACE is not Canary. Nothing was changed"; fi
  if isOpen; then
    [ -z "$QUIET" ] || stop "it is built, but Canary is open. Nothing was changed. Run it again once it is closed"
    say "it is built. Quit ATLAS Canary now, and this goes on by itself"
    for _ in $(seq 600); do isOpen || break; sleep 1; done
    isOpen && stop "Canary is still open. Quit it and run this again. Nothing was changed"
  fi
  rm -rf "$NEXT" "$WAS"
  ditto "$NEW" "$NEXT" || { rm -rf "$NEXT"; stop "it could not be copied to $APPS. Nothing was changed"; }
  if [ -e "$PLACE" ]; then mv "$PLACE" "$WAS"; fi
  mv "$NEXT" "$PLACE" || { [ ! -e "$WAS" ] || mv "$WAS" "$PLACE"; stop "it could not be put in place. All is as it was"; }
  rm -rf "$WAS"
  mkdir -p "$KEEP/ready"
  # The folder is the app session's, on the NAS. Without it nothing is packed, and Canary is as good.
  if [ -d "$NAS" ]; then
    ./pack-update.sh "$COMMIT" "$SOURCE/swift/build/ATLAS.app" "$NEW" "$NAS" || say "it could not be packed for the NAS. Canary itself is fine"
  fi
  rm -rf "$KEEP/ready"/ATLAS.* "$NEW"
  mv "$SOURCE/swift/build/ATLAS.app" "$KEEP/ready/ATLAS.kept"   # by another ending, or the search shows ATLAS twice
  ./forget-builds.sh
  say "ATLAS Canary is at $SHORT now: $(git log -1 --format=%s "$COMMIT")"
fi
[ "$APPS" != /Applications ] || [ -n "$QUIET" ] || open "$PLACE"

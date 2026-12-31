#!/bin/sh
# Draws the app's pages on the NAS, in WebKit, with a pretend Rust side (tools/pages/), checks what they do
# and leaves pictures of them in ~/.cache/atlas-desktop-client/pages. It shows slips a reading does not. How
# the app looks and works on the Mac is still seen on the Mac only.
#
#     tools/nas-show-pages.sh              every check, in parts that run side by side
#     tools/nas-show-pages.sh --patient    a part that fails has one more go, by itself (for tools/release.py)
#     tools/nas-show-pages.sh --chromium   the same in Chromium, which Windows' web view is made of. It comes first when
#                                          there is more. Its pictures go to ~/.cache/atlas-desktop-client/pages-chromium
#     tools/nas-show-pages.sh --chromium --new-look   with "The new look" switched on. It comes second then
#     tools/nas-show-pages.sh room side    only these parts (their names are in tools/pages/steps.js and news-steps.js)
#
# A throwaway container from Microsoft's Playwright image, run as you, not root, and with no network. The one
# package it needs is fetched once, into the cache folder.
set -eu
VERSION=1.65.2
IMAGE="mcr.microsoft.com/playwright:v$VERSION-noble"
HERE="$(cd "$(dirname "$0")/.." && pwd)"
CACHE="${ATLAS_CARGO_CACHE:-$HOME/.cache/atlas-desktop-client}"
BROWSER=webkit PICTURES="$CACHE/pages"
if [ "${1:-}" = --chromium ]; then
  BROWSER=chromium PICTURES="$CACHE/pages-chromium"
  shift
fi
NEW_LOOK=
if [ "${1:-}" = --new-look ]; then
  NEW_LOOK=yes PICTURES="$PICTURES-new-look"
  shift
fi
mkdir -p "$CACHE/npm" "$PICTURES"
. "$HERE/tools/nas-gently.sh"
run() { gently --label "atlas=$HERE" -u "$(id -u):$(id -g)" -e HOME=/tmp "$@"; }
[ -d "$CACHE/npm/node_modules/playwright-core" ] || run -v "$CACHE/npm":/npm -w /npm "$IMAGE" npm install --silent --no-audit --no-fund "playwright-core@$VERSION"
# One part or two, and not the map's: a small check.
case "$#:$*" in 0:* | *map* | *--patient*) ;; 1:* | 2:*) SMALL=yes ;; esac
run --network none -e NODE_PATH=/npm/node_modules -e ATLAS_BROWSER="$BROWSER" -e ATLAS_NEW_LOOK="$NEW_LOOK" -v "$CACHE/npm":/npm:ro -v "$PICTURES":/out -v "$HERE":/work:ro "$IMAGE" node /work/tools/pages/show.js "$@"
echo "pictures: $PICTURES"

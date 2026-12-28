#!/bin/bash
# Takes what was built under this folder out of the Mac's list of apps. Xcode puts every build on it, and then the search shows
# ATLAS many times. No file is touched, and what is in Applications stays on the list. build-app.sh and install-phone.sh call it.
set -uo pipefail
cd "$(dirname "$0")"
LIST=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
"$LIST" -dump | sed -nE 's/^path: +(.*\/ATLAS[^/]*\.app) \(0x[0-9a-f]+\)$/\1/p' | sort -u | while IFS= read -r app; do
  case "$app" in "$PWD"/build/* | "$PWD"/build.noindex/* | "$PWD"/canary.noindex/*) "$LIST" -u "$app" >/dev/null 2>&1 || true ;; esac
done
exit 0

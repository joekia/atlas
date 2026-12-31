#!/bin/bash
# install-phone.sh   builds ATLAS, signs it with the Personal Team that Xcode is signed in to, and puts it on every iPhone and
# iPad that is connected. With a free Apple account that lasts seven days; run it again after that. What is in the app stays.
set -euo pipefail
cd "$(dirname "$0")"
TEAM=$(defaults read com.apple.dt.Xcode IDEProvisioningTeamByIdentifier | sed -n 's/.*teamID = "*\([A-Z0-9]*\)"*;.*/\1/p' | sort -u)
[ -n "$TEAM" ] && [ "$(wc -l <<< "$TEAM")" -eq 1 ] || { echo "install-phone: Xcode has no Apple account, or more than one team"; exit 1; }
# One that nothing has talked to yet is "available (paired)", and answers all the same. "unavailable" is not here.
IDS=$(xcrun devicectl list devices 2>/dev/null | grep physical | grep -wE 'connected|available' | grep -oE '[0-9A-F]{8}-[0-9A-F]{16}' || true)
[ -n "$IDS" ] || { echo "install-phone: no iPhone or iPad is connected. Unlock it, and press Trust if it asks"; exit 1; }
TO=(); for ID in $IDS; do TO+=(-destination "id=$ID"); done
# What it was built from: the Mac's ATLAS knows by it whether the phone has the newest (phone/put.sh). Work that is in no commit counts as the last one.
COMMIT="$(git rev-parse HEAD)" WRITTEN="$(git show -s --format=%ct HEAD)"
xcodebuild -quiet -project ATLAS.xcodeproj -scheme ATLAS -configuration Release "${TO[@]}" -derivedDataPath build/xcode-device \
  ATLAS_COMMIT="$COMMIT" ATLAS_WRITTEN="$WRITTEN" DEVELOPMENT_TEAM="$TEAM" -allowProvisioningUpdates -allowProvisioningDeviceRegistration build
./forget-builds.sh
for ID in $IDS; do
  xcrun devicectl device install app --device "$ID" "build/xcode-device/Build/Products/Release-iphoneos/ATLAS.app" >/dev/null
  echo "install-phone: installed on $ID"
done

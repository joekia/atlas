#!/bin/bash
# Puts ATLAS on an iPhone or iPad of the person who uses this Mac, over the network or a cable. ATLAS on the Mac runs it, out of
# its own Resources, where phone.zip lies beside it (pack.sh). It needs Xcode, signed in to an Apple account, and a phone that this
# Mac knows.
#   put.sh can                 whether this Mac can do it at all. Quick, and asks no phone
#   put.sh find MODEL          the phones of this model (iPhone19,2) that answer: one id on each line
#   put.sh put MODEL [NUMBER]  signs it, installs it on them, and opens nothing. NUMBER is the update it came with. Says when
#                              the signature ends
#   put.sh open MODEL          opens ATLAS there. On a locked phone that does not work, and is no error
#   put.sh sign ID OUT.app     only signs it, for this phone
# What goes wrong is one plain sentence on the error output. What is in the app on the phone stays.
set -uo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ID_OF_APP="${ATLAS_PHONE_ID:-local.atlas.swift}"
PROFILES="${ATLAS_PROFILES:-$HOME/Library/Developer/Xcode/UserData/Provisioning Profiles}"
XCRUN="${ATLAS_XCRUN:-/usr/bin/xcrun}"
XCODEBUILD="${ATLAS_XCODEBUILD:-/usr/bin/xcodebuild}"
# A free account signs for seven days. With less than this left a new signature is asked for first.
FRESH=$((3 * 86400))
stop() { echo "$*" >&2; exit 1; }
WORK=""
trap '[ -z "$WORK" ] || rm -rf "$WORK"' EXIT

can() {
  # Not by asking xcrun: without Xcode that opens a window which offers to install it.
  local at; at="$(/usr/bin/xcode-select -p 2>/dev/null)" && [[ "$at" == *.app/* ]] && [ -d "$at" ] || stop "Xcode is not on this Mac."
  [ -f "$HERE/phone.zip" ] || stop "This ATLAS has none for a phone in it."
  [ -n "$(who)" ] || stop "Xcode has no Apple account that can sign."
}
who() { /usr/bin/security find-identity -v -p codesigning | awk '/Apple Development/ { print $2; exit }'; }

find_them() {
  local list; list="$(mktemp)"
  "$XCRUN" devicectl list devices --timeout 20 --json-output "$list" >/dev/null 2>&1
  /usr/bin/plutil -convert xml1 "$list" 2>/dev/null || true
  local at=0 model
  while model="$(/usr/bin/plutil -extract "result.devices.$at.hardwareProperties.productType" raw -o - "$list" 2>/dev/null)"; do
    local real paired udid
    real="$(/usr/bin/plutil -extract "result.devices.$at.hardwareProperties.reality" raw -o - "$list" 2>/dev/null)"
    paired="$(/usr/bin/plutil -extract "result.devices.$at.connectionProperties.pairingState" raw -o - "$list" 2>/dev/null)"
    udid="$(/usr/bin/plutil -extract "result.devices.$at.hardwareProperties.udid" raw -o - "$list" 2>/dev/null)"
    if [ "$model" = "$1" ] && [ "$real" = physical ] && [ "$paired" = paired ] && [ -n "$udid" ]; then
      # On the list is not in reach: it has to answer.
      if "$XCRUN" devicectl device info lockState --device "$udid" --timeout 20 >/dev/null 2>&1; then echo "$udid"; fi
    fi
    at=$((at + 1))
  done
  rm -f "$list"
}

# The profile that signs for this phone the longest: "seconds path".
profile() {
  local file best=0 found="" says
  for file in "$PROFILES"/*.mobileprovision; do
    [ -f "$file" ] || continue
    says="$WORK/profile.plist"
    /usr/bin/security cms -D -i "$file" >"$says" 2>/dev/null || continue
    local app; app="$(/usr/bin/plutil -extract Entitlements.application-identifier raw -o - "$says" 2>/dev/null)"
    [ "${app#*.}" = "$ID_OF_APP" ] || continue
    /usr/bin/plutil -extract ProvisionedDevices xml1 -o - "$says" 2>/dev/null | grep -qF "<string>$1</string>" || continue
    local until; until="$(/bin/date -j -u -f %Y-%m-%dT%H:%M:%SZ "$(/usr/bin/plutil -extract ExpirationDate raw -o - "$says")" +%s 2>/dev/null)" || continue
    if [ "$until" -gt "$best" ]; then best="$until" found="$file"; fi
  done
  [ -n "$found" ] && echo "$best $found"
}

# Has Xcode ask Apple for a new one, by building an app with nothing in it. It asks only when it has none, so the old ones step
# aside meanwhile, and come back when no new one came.
renew() {
  local stub="$WORK/stub" aside="$WORK/aside" team file app
  mkdir -p "$stub/One.xcodeproj" "$aside"
  team="$(/usr/bin/defaults read com.apple.dt.Xcode IDEProvisioningTeamByIdentifier 2>/dev/null | sed -n 's/.*teamID = "*\([A-Z0-9]*\)"*;.*/\1/p' | sort -u)"
  [ -n "$team" ] && [ "$(wc -l <<<"$team")" -eq 1 ] || stop "Xcode has no Apple account, or more than one team."
  echo 'import SwiftUI
@main struct One: App { var body: some Scene { WindowGroup { Text("") } } }' >"$stub/One.swift"
  cat >"$stub/One.xcodeproj/project.pbxproj" <<'P'
// !$*UTF8*$!
{ archiveVersion = 1; classes = {}; objectVersion = 56; objects = {
A1 = { isa = PBXProject; buildConfigurationList = C1; compatibilityVersion = "Xcode 14.0"; mainGroup = G1; productRefGroup = G2; targets = (T1); };
G1 = { isa = PBXGroup; children = (F1, G2); sourceTree = "<group>"; };
G2 = { isa = PBXGroup; children = (F2); name = Products; sourceTree = "<group>"; };
F1 = { isa = PBXFileReference; lastKnownFileType = sourcecode.swift; path = One.swift; sourceTree = "<group>"; };
F2 = { isa = PBXFileReference; explicitFileType = wrapper.application; includeInIndex = 0; path = One.app; sourceTree = BUILT_PRODUCTS_DIR; };
B1 = { isa = PBXBuildFile; fileRef = F1; };
S1 = { isa = PBXSourcesBuildPhase; buildActionMask = 2147483647; files = (B1); runOnlyForDeploymentPostprocessing = 0; };
T1 = { isa = PBXNativeTarget; buildConfigurationList = C2; buildPhases = (S1); buildRules = (); dependencies = (); name = One; productName = One; productReference = F2; productType = "com.apple.product-type.application"; };
C1 = { isa = XCConfigurationList; buildConfigurations = (R1); defaultConfigurationIsVisible = 0; defaultConfigurationName = Release; };
C2 = { isa = XCConfigurationList; buildConfigurations = (R2); defaultConfigurationIsVisible = 0; defaultConfigurationName = Release; };
R1 = { isa = XCBuildConfiguration; name = Release; buildSettings = { SDKROOT = iphoneos; IPHONEOS_DEPLOYMENT_TARGET = 18.0; }; };
R2 = { isa = XCBuildConfiguration; name = Release; buildSettings = { CODE_SIGN_STYLE = Automatic; GENERATE_INFOPLIST_FILE = YES; PRODUCT_NAME = One; SWIFT_VERSION = 5.0; TARGETED_DEVICE_FAMILY = "1,2"; }; };
}; rootObject = A1; }
P
  for file in "$PROFILES"/*.mobileprovision; do
    [ -f "$file" ] || continue
    app="$(/usr/bin/security cms -D -i "$file" 2>/dev/null | /usr/bin/plutil -extract Entitlements.application-identifier raw -o - - 2>/dev/null)"
    if [ "${app#*.}" = "$ID_OF_APP" ]; then mv "$file" "$aside/"; fi
  done
  "$XCODEBUILD" -quiet -project "$stub/One.xcodeproj" -target One -configuration Release -sdk iphoneos SYMROOT="$stub/out" OBJROOT="$stub/work" \
    PRODUCT_BUNDLE_IDENTIFIER="$ID_OF_APP" DEVELOPMENT_TEAM="$team" -allowProvisioningUpdates build >"$WORK/renew.txt" 2>&1
  local came=1
  [ -n "$(profile "$1")" ] || came=0
  for file in "$aside"/*.mobileprovision; do
    [ -f "$file" ] || continue
    if [ "$came" = 0 ]; then mv "$file" "$PROFILES/"; fi
  done
}

# Unpacks it and signs it for this phone into $2.
sign() {
  local one best until file id
  id="$(who)"
  [ -n "$id" ] || stop "Xcode has no Apple account that can sign."
  one="$(profile "$1")"
  if [ -z "$one" ] || [ $((${one%% *} - $(date +%s))) -lt "$FRESH" ]; then
    renew "$1"
    best="$(profile "$1")"
    one="${best:-$one}"
  fi
  [ -n "$one" ] && [ "${one%% *}" -gt "$(date +%s)" ] || stop "Apple gave no signature for this phone. Open Xcode once, look under Settings, Accounts, and try again."
  file="${one#* }"
  /usr/bin/ditto -x -k "$HERE/phone.zip" "$WORK/out" && [ -d "$WORK/out/ATLAS.app" ] || stop "The ATLAS for the phone could not be unpacked."
  [ "$(/usr/bin/plutil -extract CFBundleIdentifier raw -o - "$WORK/out/ATLAS.app/Info.plist")" = "$ID_OF_APP" ] || stop "What this ATLAS has for the phone is another app."
  if [[ "${3:-}" =~ ^[0-9]+$ ]]; then /usr/bin/plutil -replace ATLASNumber -string "$3" "$WORK/out/ATLAS.app/Info.plist"; fi
  cp "$file" "$WORK/out/ATLAS.app/embedded.mobileprovision"
  /usr/bin/security cms -D -i "$file" 2>/dev/null | /usr/bin/plutil -extract Entitlements xml1 -o "$WORK/rights.plist" - || stop "The signature of Xcode could not be read."
  # What the profile allows for all apps of the team is asked for this one.
  local team; team="$(/usr/bin/plutil -extract application-identifier raw -o - "$WORK/rights.plist")"
  /usr/bin/plutil -replace keychain-access-groups -json "[\"$team\"]" "$WORK/rights.plist"
  /usr/bin/codesign --force --timestamp=none --sign "$id" --entitlements "$WORK/rights.plist" --generate-entitlement-der "$WORK/out/ATLAS.app" 2>"$WORK/sign.txt" \
    && /usr/bin/codesign --verify --deep --strict "$WORK/out/ATLAS.app" 2>>"$WORK/sign.txt" || stop "ATLAS for the phone could not be signed."
  rm -rf "$2" && mv "$WORK/out/ATLAS.app" "$2"
}

case "${1:-}" in
  can) can ;;
  find) find_them "$2" ;;
  sign) WORK="$(mktemp -d)"; can; sign "$2" "$3" "${4:-}" ;;
  put)
    WORK="$(mktemp -d)"
    can
    IDS="$(find_them "$2")"
    [ -n "$IDS" ] || stop "The phone is not on this network."
    for ID in $IDS; do
      sign "$ID" "$WORK/ATLAS.app" "${3:-}"
      "$XCRUN" devicectl device install app --device "$ID" --timeout 300 "$WORK/ATLAS.app" >"$WORK/put.txt" 2>&1 || {
        if grep -qi 'lock' "$WORK/put.txt"; then stop "The phone is locked. Unlock it, and it goes on."; fi
        stop "The phone did not take it. It is tried again later."
      }
      one="$(profile "$ID")"
      rm -rf "$WORK/ATLAS.app" "$WORK/out"
    done
    # When the signature ends, in seconds since 1970.
    echo "${one%% *}" ;;
  open) for ID in $(find_them "$2"); do "$XCRUN" devicectl device process launch --device "$ID" --timeout 20 "$ID_OF_APP" >/dev/null 2>&1; done; true ;;
  *) stop "put.sh: say can, find, put, open or sign" ;;
esac

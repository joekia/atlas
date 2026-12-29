#!/bin/bash
# Tests put.sh on this Mac without a phone, and without asking Apple: xcrun and xcodebuild are pretend ones here.
#   swift/phone/test.sh PHONE.zip      from pack.sh. The signing itself is real, with the profile Xcode has for ATLAS
set -uo pipefail
ZIP="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
cd "$(dirname "$0")"
WORK="$(mktemp -d)"; trap 'rm -rf "$WORK"' EXIT
REAL="$HOME/Library/Developer/Xcode/UserData/Provisioning Profiles"
failed=0
is() { if [ "$2" = "$3" ]; then echo "ok    $1"; else echo "WRONG $1: \"$2\", and not \"$3\""; failed=1; fi; }
mkdir "$WORK/app" "$WORK/profiles" "$WORK/none"
cp put.sh "$WORK/app/"; cp "$ZIP" "$WORK/app/phone.zip"
ONE=""; for file in "$REAL"/*.mobileprovision; do
  security cms -D -i "$file" 2>/dev/null >"$WORK/p.plist" || continue
  case "$(plutil -extract Entitlements.application-identifier raw -o - "$WORK/p.plist")" in *.local.atlas.swift) cp "$file" "$WORK/profiles/one.mobileprovision"; ONE="$(plutil -extract ProvisionedDevices.0 raw -o - "$WORK/p.plist")" ;; esac
done
[ -n "$ONE" ] || { echo "test: Xcode has no profile for ATLAS here"; exit 1; }
cat >"$WORK/xcrun" <<X
#!/bin/bash
echo "\$*" >>"$WORK/calls"
case "\$*" in
  *"list devices"*) while [ "\$1" != --json-output ]; do shift; done; cat >"\$2" <<J
{"result":{"devices":[
 {"identifier":"A","hardwareProperties":{"productType":"iPhone19,2","reality":"physical","udid":"$ONE"},"connectionProperties":{"pairingState":"paired"}},
 {"identifier":"B","hardwareProperties":{"productType":"iPhone19,2","reality":"simulated","udid":"SIM"},"connectionProperties":{"pairingState":"paired"}},
 {"identifier":"C","hardwareProperties":{"productType":"iPad19,2","reality":"physical","udid":"GONE"},"connectionProperties":{"pairingState":"paired"}}]}}
J
  ;;
  *lockState*GONE*) exit 1 ;;
  *"install app"*) for last; do :; done; codesign --verify --deep --strict "\$last" || exit 9; plutil -extract ATLASNumber raw -o - "\$last/Info.plist" >"$WORK/number"
    if [ -f "$WORK/locked" ]; then echo "ERROR: The device is locked."; exit 1; fi ;;
esac
X
printf '#!/bin/bash\necho renewed >>"%s/renewed"\n' "$WORK" >"$WORK/xcodebuild"
chmod +x "$WORK/xcrun" "$WORK/xcodebuild"
export ATLAS_XCRUN="$WORK/xcrun" ATLAS_XCODEBUILD="$WORK/xcodebuild" ATLAS_PROFILES="$WORK/profiles"
PUT="$WORK/app/put.sh"
"$PUT" can; is "this Mac can" $? 0
is "the phone that answers, and no simulator" "$("$PUT" find iPhone19,2)" "$ONE"
is "one that does not answer is not there" "$("$PUT" find iPad19,2)" ""
is "and is said so" "$("$PUT" put iPad19,2 2>&1)" "The phone is not on this network."
UNTIL="$("$PUT" put iPhone19,2 9)"; is "it is put on" $? 0
is "it says when the signature ends" "$([ "${UNTIL:-0}" -gt "$(date +%s)" ] && echo later)" later
is "with the number of its update" "$(cat "$WORK/number")" 9
is "Apple was not asked" "$([ -e "$WORK/renewed" ] && echo asked)" ""
touch "$WORK/locked"; is "a locked phone" "$("$PUT" put iPhone19,2 2>&1)" "The phone is locked. Unlock it, and it goes on."
"$PUT" sign "$ONE" "$WORK/signed.app"; is "it is signed" $? 0
codesign -d --entitlements - --xml "$WORK/signed.app" 2>/dev/null | plutil -extract application-identifier raw -o - - | grep -q '\.local\.atlas\.swift$'; is "as ATLAS" $? 0
is "for one app only" "$(codesign -d --entitlements - --xml "$WORK/signed.app" 2>/dev/null | plutil -extract keychain-access-groups.0 raw -o - - | sed 's/^[A-Z0-9]*\.//')" local.atlas.swift
# With no profile Xcode is asked for one. The pretend one brings none.
ATLAS_PROFILES="$WORK/none" "$PUT" sign "$ONE" "$WORK/x.app" 2>"$WORK/why"; is "without a signature nothing is done" "$?" 1
is "Xcode was asked" "$(cat "$WORK/renewed" 2>/dev/null)" renewed
is "and it says what to do" "$(grep -c 'Open Xcode once' "$WORK/why")" 1
rm "$WORK/app/phone.zip"; is "an ATLAS with none in it" "$("$PUT" can 2>&1)" "This ATLAS has none for a phone in it."
exit $failed

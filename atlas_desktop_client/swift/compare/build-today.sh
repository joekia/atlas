#!/bin/bash
# Builds today's app from this checkout under another name, only to be measured beside the Swift app. It has its own
# identifier, so its folders, its web data and its keychain entry are not those of the installed ATLAS.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
OUT="$ROOT/swift/build/today" NAME=local.atlas.compare TITLE="ATLAS Compare"
mkdir -p "$OUT"
rsync -a --delete "$ROOT/app/ui/" "$OUT/ui/"
cp "$ROOT/swift/compare/trial.js" "$ROOT/swift/compare/map-moves.js" "$OUT/ui/"
python3 - "$ROOT" "$OUT" "$NAME" > "$OUT/config.json" <<'PY'
import json, sys
root, out, name = sys.argv[1:]
page = open(f"{out}/ui/index.html").read()
# The notes on an update are not a part of what is measured.
open(f"{out}/ui/seen.js", "w").write('localStorage.setItem("news-seen", "99999");\n')
page = page.replace("<head>", '<head>\n  <script src="seen.js"></script>', 1).replace("</body>", '<script src="map-moves.js"></script><script src="trial.js"></script>\n</body>', 1)
open(f"{out}/ui/index.html", "w").write(page)
# The copy counts how many pictures of the flowing colours it draws, so that both apps can be seen to do the same work.
dressed, draws = open(f"{out}/ui/dressed.js").read(), "chip.drawArrays(chip.TRIANGLES, 0, 3);"
assert dressed.count(draws) == 1
open(f"{out}/ui/dressed.js", "w").write(dressed.replace(draws, draws + " flow.drawn = (flow.drawn || 0) + 1;"))
config = json.load(open(f"{root}/app/tauri.conf.json"))
config["app"]["windows"][0]["focus"] = False
print(json.dumps({"productName": "Atlas Compare", "identifier": name, "build": {"frontendDist": f"{out}/ui"}, "app": {"windows": config["app"]["windows"]}}))
PY
export TAURI_CONFIG="$(cat "$OUT/config.json")" CARGO_TARGET_DIR="$OUT/target" MACOSX_DEPLOYMENT_TARGET=14.2
(cd "$ROOT/app" && cargo build --release --locked --features tauri/custom-protocol)
APP="$OUT/$TITLE.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS"
cp "$OUT/target/release/atlas-desktop" "$APP/Contents/MacOS/$TITLE"
sed -e "s/local.atlas.desktop/$NAME/" -e "s/>ATLAS</>$TITLE</" -e 's/VERSION/0.4.0/' -e '/AtlasTakesKeys/d' -e '/CFBundleIconFile/d' "$ROOT/app/mac/Info.plist" > "$APP/Contents/Info.plist"
plutil -lint -s "$APP/Contents/Info.plist"
codesign --force --sign - "$APP" 2>/dev/null
echo "build-today: $APP"

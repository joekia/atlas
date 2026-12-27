# Starts ATLAS in Wine, as on a PC where it was never opened, and walks through it (walk.py).
. /tools/wine/in-wine.sh
rm -rf "$WINEPREFIX"/drive_c/users/*/AppData/{Local,Roaming}/local.atlas.{desktop,canary} /wine/out/walk-*.png
python3 /tools/wine/walk.py
code=$?
[ "$code" = 0 ] || { echo "--- the end of what ATLAS wrote"; cut -c1-300 /wine/out/walk.log | tail -n 25; }
exit "$code"

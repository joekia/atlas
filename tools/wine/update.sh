# ATLAS takes a new version of itself, in Wine (update.py), as it will on the PC.
. /tools/wine/in-wine.sh
cd /wine/updates
x86_64-w64-mingw32-gcc-posix -O2 -o "$WINEPREFIX/drive_c/windows/system32/tar.exe" /tools/wine/tar.c
# A new version that does not start: it asks for a library that is nowhere, as one that was linked wrongly would.
echo 'EXPORTS nothing' > gone.def
x86_64-w64-mingw32-dlltool -D gone.dll -d gone.def -l libgone.a
echo 'int nothing(void); int main(void) { return nothing(); }' | x86_64-w64-mingw32-gcc-posix -x c - -x none libgone.a -o broken.exe
rm -rf "$WINEPREFIX"/drive_c/users/*/AppData/{Local,Roaming}/local.atlas.{desktop,canary} "$WINEPREFIX"/drive_c/users/*/AppData/Local/Programs/ATLAS* /wine/out/update-*.png
python3 /tools/wine/update.py
code=$?
[ "$code" = 0 ] || { echo "--- the end of what ATLAS wrote"; cut -c1-300 /wine/out/update.log | tail -n 25; }
exit "$code"

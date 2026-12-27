# Starts the finished ATLAS.exe in Wine from a folder that has nothing else, as the app itself does before it takes a new one
# (`starts` in app/src/update.rs): it is handed no keys, and ends at once. Called by nas-build-windows.sh.
. /tools/wine/in-wine.sh
cd /new
echo '{}' | timeout 60 wine "$PROGRAM_NAME" --take-keys
code=$?
[ "$code" = 0 ] || echo "$PROGRAM_NAME does not start by itself in an empty folder: it ended with $code"
exit "$code"

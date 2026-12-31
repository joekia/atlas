# Starts ATLAS in Wine, as on a PC where it was never opened, and walks through it (walk.py).
. /tools/wine/in-wine.sh
rm -rf "$WINEPREFIX"/drive_c/users/*/AppData/{Local,Roaming}/local.atlas.{desktop,canary} /wine/out/walk-*.png
# A sound card that takes the music in its own time (card.py). `ready.sh` puts the one that writes it down back before the next run.
echo 'pcm.!default { type file slave.pcm "null" file "| exec python3 /tools/wine/card.py %r %f" format "raw" }
ctl.!default { type hw card 0 }' > "$HOME/.asoundrc"
x86_64-w64-mingw32-gcc-posix -O1 -o /tmp/taskbar.exe /tools/wine/taskbar.c
python3 /tools/wine/walk.py
code=$?
[ "$code" = 0 ] || { echo "--- the end of what ATLAS wrote"; cut -c1-300 /wine/out/walk.log | tail -n 25; }
exit "$code"

# Read by the scripts that run something in Wine: where its Windows is, a pretend screen, and the web view.
export WINEPREFIX=/wine/prefix WINEDEBUG=-all HOME=/wine/home XDG_RUNTIME_DIR=/tmp/run DISPLAY=:9 WEBVIEW2_BROWSER_EXECUTABLE_FOLDER='Z:\wine\webview2'
mkdir -p "$XDG_RUNTIME_DIR" /wine/out
chmod 700 "$XDG_RUNTIME_DIR"
Xvfb "$DISPLAY" -screen 0 1600x1000x24 >/dev/null 2>&1 &
sleep 1

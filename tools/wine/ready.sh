# Makes the folder /wine ready, in the image of tools/wine/Dockerfile, with the network there. Called by nas-try-windows.sh.
#   /wine/webview2  Windows' web view. Joey's PC has it already; here it is unpacked from Microsoft's own installer.
#   /wine/prefix    a Windows for Wine
#   /wine/home      where the pretend sound device is set: it writes down what it is handed
set -eu
cd /wine
if [ ! -f webview2/msedgewebview2.exe ]; then
  echo "The web view, from Microsoft"
  rm -rf unpacked && mkdir unpacked && cd unpacked
  curl -fsSL -o installer.exe 'https://go.microsoft.com/fwlink/?linkid=2124701'
  # The installer itself is a 32-bit program, which this Wine does not run. In it is a filtered archive, in that one the
  # browser's installer, and in that the browser. 7z ends with an error over what stands behind the program's end.
  7z x -y -oouter installer.exe >/dev/null || true
  gcc -O2 -o unfilter /tools/wine/unfilter.c
  ./unfilter "$(find outer -type f -size +100M | head -n 1)" payload
  7z x -y -oinner payload >/dev/null
  7z x -y -oedge "$(find inner -type f -iname 'MicrosoftEdge_X64*' | head -n 1)" >/dev/null
  if [ -f edge/MSEDGE.7z ]; then 7z x -y -oedge edge/MSEDGE.7z >/dev/null; fi
  cd /wine
  rm -rf webview2
  mv "$(dirname "$(find unpacked/edge -iname msedgewebview2.exe | head -n 1)")" webview2
  rm -rf unpacked
fi
mkdir -p home
echo 'pcm.!default { type file slave.pcm "null" file "/wine/out/heard-%r-%f.raw" format "raw" }
ctl.!default { type hw card 0 }' > home/.asoundrc
if [ ! -f prefix/system.reg ]; then
  echo "A Windows for Wine"
  . /tools/wine/in-wine.sh
  WINEDLLOVERRIDES='mscoree,mshtml=' timeout 300 wineboot -i
  # The browser calls for things that Wine does not have when it is told that this is Windows 10.
  wine reg add 'HKCU\Software\Wine\AppDefaults\msedgewebview2.exe' /v Version /d win7 /f
  wine reg add 'HKCU\Software\Wine\Drivers' /v Audio /d alsa /f
  wine reg add 'HKCU\Software\Wine\WineDbg' /v ShowCrashDialog /t REG_DWORD /d 0 /f
  wineserver -w
fi

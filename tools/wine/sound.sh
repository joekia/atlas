# Plays four songs of noise through exclusive mode in Wine, and holds what came out at the other end against them, bit by bit.
set -eu
. /tools/wine/in-wine.sh
rm -rf /wine/songs /wine/out/heard-*
mkdir -p /wine/songs
python3 /tools/wine/songs.py /wine/songs
cd /wine/songs
timeout 120 wine /wine/app/audio-probe.exe play ./*.wav 2>&1 | grep -v XDG_RUNTIME_DIR
python3 /tools/wine/compare.py /wine/songs /wine/out

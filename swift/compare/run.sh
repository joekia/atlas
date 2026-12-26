#!/bin/bash
# Measures one app on one screen, with the pretend server's songs. Its window opens behind the others and is closed again.
#   compare/run.sh swift|today|none  bar|now|alone  [seconds]  [--frames|--behind]
# With --behind the window stays under all others the whole time. "none" measures the same with no app, to know what the Mac spends anyway. Songs are almost silent (-60 dB), and go to the
# Mac's own output in both, because that is a part of what an app costs.
set -euo pipefail
cd "$(dirname "$0")/.."
WHICH="$1" SHOWS="$2" SECONDS_LONG="${3:-20}" FRAMES="" BEHIND=""
case "${4:-}" in --frames) FRAMES=yes ;; --behind) BEHIND=" Behind" ;; esac
build/tools/quiet || { echo "$WHICH $SHOWS: something plays sound now, so nothing was started" >&2; exit 3; }
case "$WHICH $SHOWS" in "swift "*|"today "*|"none "*) ;; *) echo "run.sh: swift, today or none, not '$WHICH'" >&2; exit 2 ;; esac
case "$SHOWS" in bar|now|alone) ;; *) echo "run.sh: bar, now or alone, not '$SHOWS'" >&2; exit 2 ;; esac
WORK="$(mktemp -d)" ; mkfifo "$WORK/in"
../shared/target/release/examples/pretend build/songs < "$WORK/in" > "$WORK/address" 2>/dev/null &
SERVER=$! ; exec 9> "$WORK/in"
PID=""
finish() {
  [ -n "$PID" ] && kill "$PID" 2>/dev/null || true
  exec 9>&- ; wait "$SERVER" 2>/dev/null || true
  rm -rf "$WORK"
}
trap finish EXIT
until [ -s "$WORK/address" ]; do sleep 0.05; done
ADDRESS="$(cat "$WORK/address")"
case "$WHICH" in
  swift) open -g -n "build/trial/ATLAS Swift.app" --env ATLAS_TRY="$ADDRESS" --env ATLAS_TRY_SOUND=1 --env ATLAS_TRY_STATE="$WORK/state" --env ATLAS_TRY_SHOWS="$SHOWS" ${BEHIND:+--env ATLAS_TRY_BEHIND=1} ${FRAMES:+--env ATLAS_TRY_FRAMES="$PWD/build/frames-swift-$SHOWS.json"}
    PROGRAM="$PWD/build/trial/ATLAS Swift.app/Contents/MacOS/ATLAS Swift" ;;
  today) open -g -n "build/today/ATLAS Compare$BEHIND.app" --env ND_URL="$ADDRESS" --env ND_USER="trial-$SHOWS${FRAMES:+-frames}" --env ND_PASS=trial
    PROGRAM="$PWD/build/today/ATLAS Compare$BEHIND.app/Contents/MacOS/ATLAS Compare$BEHIND" ;;
  none) sleep 30 & PID=$! ;;
esac
if [ "$WHICH" != none ]; then
  for _ in $(seq 100); do PID="$(pgrep -f "^$PROGRAM" | head -1 || true)"; [ -n "$PID" ] && break; sleep 0.1; done
  [ -n "$PID" ] || { echo "run.sh: $PROGRAM did not start" >&2; exit 1; }
  # Until the song, its cover, the waveform and the words are there.
  sleep 8
fi
printf '%s %s ' "$WHICH" "$SHOWS"
if [ -n "$FRAMES" ]; then
  sleep 33
  [ "$WHICH" = today ] && python3 compare/kept.py local.atlas.compare frames > "build/frames-today-$SHOWS.json"
  python3 compare/frames.py "frames=build/frames-$WHICH-$SHOWS.json"
else build/tools/measure "$PID" "$SECONDS_LONG"; fi
# What the app itself says: is its window on show, and does it play?
case "$WHICH" in
  swift) echo "  it says: $(cat "$WORK/state" 2>/dev/null)" ;;
  today) sleep 1; NAME=local.atlas.compare; [ -n "$BEHIND" ] && NAME=local.atlas.compare.behind
    echo "  it says: $(python3 compare/kept.py $NAME trial-state)" ;;
esac

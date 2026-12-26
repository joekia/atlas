#!/bin/bash
# Measures one app on one screen, with the pretend server's songs. Its window opens behind the others and is closed again.
# It is never brought forward: when "on_show" is false it was covered, drew nothing, and its numbers do not count.
#   compare/run.sh swift|today|none  bar|now|alone|map  [seconds]  [--frames]
#   SONGS=6,7,8 compare/run.sh ...    other songs than the usual ones
# "none" measures the same with no app, to know what the Mac spends anyway. The songs are all but silent (about -73 dB on
# average, -56 dB at most) and go to the Mac's own output in both, because that is a part of what an app costs.
set -euo pipefail
cd "$(dirname "$0")/.."
WHICH="$1" SHOWS="$2" LONG="${3:-20}" FRAMES="${4:-}" SONGS="${SONGS:-1,2,5,3}"
stop() { echo "run.sh: $*" >&2; exit 2; }
case "$WHICH" in
  swift) APP="build/trial/ATLAS Swift.app" PROGRAM="$PWD/build/trial/ATLAS Swift.app/Contents/MacOS/ATLAS Swift" ;;
  today) APP="build/today/ATLAS Compare.app" PROGRAM="$PWD/build/today/ATLAS Compare.app/Contents/MacOS/ATLAS Compare" ;;
  none) APP="" PROGRAM="" ;;
  *) stop "swift, today or none, not '$WHICH'" ;;
esac
case "$SHOWS" in bar|now|alone|map) ;; *) stop "bar, now, alone or map, not '$SHOWS'" ;; esac
mine() { pgrep -f "^$PROGRAM( |\$)" || true; }
# Without the Mac's question whether to open the windows of last time again, which it asks after a crash.
PLAIN=(--args -ApplePersistenceIgnoreState YES)
[ -z "$APP" ] || [ -z "$(mine)" ] || stop "$APP is open already. Close it first"
build/tools/quiet || { echo "$WHICH $SHOWS: something plays sound now, so nothing was started" >&2; exit 3; }
WORK="$(mktemp -d)" RUN="$RANDOM$RANDOM" SERVER="" OPENED=""
finish() {
  if [ -n "$OPENED" ]; then
    # It may only just be coming up. Whatever goes by this program's name now was opened here.
    for _ in $(seq 30); do [ -n "$(mine)" ] && break; sleep 0.1; done
    for one in $(mine); do kill "$one" 2>/dev/null || true; done
    for _ in $(seq 50); do [ -z "$(mine)" ] && break; sleep 0.1; done
    [ -z "$(mine)" ] || echo "run.sh: $APP does not close" >&2
  fi
  exec 9>&- || true
  [ -z "$SERVER" ] || wait "$SERVER" 2>/dev/null || true
  rm -rf "$WORK"
}
trap finish EXIT
trap 'exit 130' INT TERM
PID=$$
if [ -n "$APP" ]; then
  mkfifo "$WORK/in"
  # The map is measured with as many songs as a real library has: about 5,000.
  [ "$SHOWS" != map ] || export PRETEND_ALBUMS=640
  ../shared/target/release/examples/pretend build/songs < "$WORK/in" > "$WORK/address" 2>/dev/null &
  SERVER=$!
  exec 9> "$WORK/in"
  until [ -s "$WORK/address" ]; do sleep 0.05; done
  ADDRESS="$(cat "$WORK/address")" KEPT="build/frames-$WHICH-$SHOWS.json"
  [ -z "$FRAMES" ] || rm -f "$KEPT" "$KEPT.held.txt"
  OPENED=yes
  if [ "$WHICH" = swift ]; then
    open -g -n "$APP" --env ATLAS_TRY_MOVES="$PWD/compare/map-moves.js" --env ATLAS_TRY="$ADDRESS" --env ATLAS_TRY_SOUND=1 --env ATLAS_TRY_FOLDER="$WORK/app" --env ATLAS_TRY_STATE="$WORK/state" \
      --env ATLAS_TRY_SHOWS="$SHOWS" --env ATLAS_TRY_SONGS="s-${SONGS//,/,s-}" ${FRAMES:+--env ATLAS_TRY_FRAMES="$PWD/$KEPT"} "${PLAIN[@]}"
  else
    open -g -n "$APP" --env ND_URL="$ADDRESS" --env ND_USER="trial-$SHOWS-$RUN-${SONGS//,/.}${FRAMES:+-frames}" --env ND_PASS=trial "${PLAIN[@]}"
  fi
  for _ in $(seq 100); do PID="$(mine | head -1)"; [ -n "$PID" ] && break; sleep 0.1; done
  [ -n "$PID" ] || stop "$APP did not start"
  # Until the song, its cover, the waveform and the words are there.
  sleep 8
fi
FROM="$(date +%s)"
if [ -n "$FRAMES" ]; then sleep 36; else SAID="$(build/tools/measure "$PID" "$LONG")"; fi
TO="$(date +%s)"
[ -z "$APP" ] || [ "$(mine | head -1)" = "$PID" ] || stop "$APP closed by itself"
if [ "$WHICH" = today ]; then
  sleep 1
  python3 compare/kept.py local.atlas.compare trial-state > "$WORK/said"
  [ "$(head -1 "$WORK/said")" = "$RUN" ] || stop "the state that was kept is not from this run"
  tail -n +2 "$WORK/said" > "$WORK/state"
  [ -z "$FRAMES" ] || python3 compare/kept.py local.atlas.compare frames > "$KEPT"
fi
# On show and playing all the time? A window that is not on show draws nothing, and its numbers say nothing.
STATE="{}"
[ -z "$APP" ] || STATE="$(python3 - "$WORK/state" "$FROM" "$TO" <<'PY'
import json, sys
path, begins, ends = sys.argv[1], float(sys.argv[2]), float(sys.argv[3])
rows = [[float(part) for part in line.split()] for line in open(path) if len(line.split()) == 4]
rows = [row for row in rows if begins <= row[0] <= ends]
print(json.dumps({"looks": len(rows), "on_show": bool(rows) and all(row[1] for row in rows), "playing": bool(rows) and all(row[2] for row in rows),
  "drawn_a_second": round((rows[-1][3] - rows[0][3]) / (rows[-1][0] - rows[0][0]), 1) if len(rows) > 1 else 0}))
PY
)"
if [ -n "$FRAMES" ]; then python3 compare/frames.py "$WHICH=$KEPT"; echo "  state $STATE"
else echo "$WHICH $SHOWS {\"state\": $STATE, ${SAID#\{}"; fi

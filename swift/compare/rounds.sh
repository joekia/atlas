#!/bin/bash
# Rounds of run.sh, one app at a time: at once they would spoil each other's numbers. The order turns round each time.
# Every line is kept as it comes, in build/<name>.txt; compare/table.py reads it.
#   compare/rounds.sh screens [rounds]    Now playing and the words alone, 20 s each: about 2.5 minutes a round
#   compare/rounds.sh battery [rounds]    the words alone for 100 s, for the whole Mac's own meter, which looks seldom:
#                                         about 6 minutes a round. On battery, and with nobody at the Mac
cd "$(dirname "$0")/.."
WHAT="$1" ROUNDS="${2:-4}" OUT="build/$1.txt"
: > "$OUT"
{ date; pmset -g batt | head -1; pmset -g | grep -E "lowpowermode"; } | sed 's/^/# /' >> "$OUT"
for round in $(seq "$ROUNDS"); do
  APPS="swift today" ; [ $((round % 2)) = 0 ] && APPS="today swift"
  if [ "$WHAT" = battery ]; then
    compare/run.sh none alone 100 >> "$OUT" 2>&1
    for app in $APPS; do compare/run.sh $app alone 100 >> "$OUT" 2>&1; done
  else
    compare/run.sh none alone 10 >> "$OUT" 2>&1
    for screen in now alone; do for app in $APPS; do compare/run.sh $app $screen 20 >> "$OUT" 2>&1; done; done
  fi
done

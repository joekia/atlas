#!/bin/bash
# Three rounds of run.sh over every screen, one app at a time: at once they would spoil each other's numbers. The order turns
# round each time. About two minutes a round. Every line is kept as it comes, in build/numbers.txt.
cd "$(dirname "$0")/.."
OUT=build/numbers.txt ; : > "$OUT"
for round in 1 2 3; do
  APPS="swift today" ; [ $((round % 2)) = 0 ] && APPS="today swift"
  compare/run.sh none bar 6 >> "$OUT" 2>&1
  for screen in bar now alone; do for app in $APPS; do compare/run.sh $app $screen 8 >> "$OUT" 2>&1; done; done
  echo "round $round done"
done

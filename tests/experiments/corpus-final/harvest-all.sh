#!/bin/sh
# Harvests the final batch: the drawn week first, then the next weeks of the draw, in order, until two
# hundred papers are accepted. The order is the last line of draw.out.
cd "$(dirname "$0")"
for W in $(sed -n 's/^order //p' draw.out); do
  n=0; [ -f manifest.csv ] && n=$(($(wc -l < manifest.csv) - 1))
  [ "$n" -ge 200 ] && break
  echo "$(date -u +%Y-%m-%dT%H:%M:%SZ) week $W starts with $n papers accepted" >> harvest-weeks.log
  WINDOW_MMDD=$W python3 harvest.py >> harvest.out 2>&1
  echo "$(date -u +%Y-%m-%dT%H:%M:%SZ) week $W ends with $(($(wc -l < manifest.csv) - 1)) papers accepted (exit $?)" >> harvest-weeks.log
done
echo "$(date -u +%Y-%m-%dT%H:%M:%SZ) HARVEST DONE with $(($(wc -l < manifest.csv) - 1)) papers" >> harvest-weeks.log

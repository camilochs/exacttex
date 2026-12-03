#!/bin/sh
# Harvests the confirmation batch: the weeks of the public draw that follow the one the final batch
# used (the second onwards of ../corpus-final/draw.out), in order, until two hundred papers are accepted.
cd "$(dirname "$0")"
for W in $(sed -n 's/^order //p' ../corpus-final/draw.out | cut -d' ' -f2-); do
  n=0; [ -f manifest.csv ] && n=$(($(wc -l < manifest.csv) - 1))
  [ "$n" -ge 200 ] && break
  echo "$(date -u +%Y-%m-%dT%H:%M:%SZ) week $W starts with $n papers accepted" >> harvest-weeks.log
  WINDOW_MMDD=$W python3 harvest.py >> harvest.out 2>&1
  echo "$(date -u +%Y-%m-%dT%H:%M:%SZ) week $W ends with $(($(wc -l < manifest.csv) - 1)) papers accepted (exit $?)" >> harvest-weeks.log
done
echo "$(date -u +%Y-%m-%dT%H:%M:%SZ) HARVEST DONE with $(($(wc -l < manifest.csv) - 1)) papers" >> harvest-weeks.log

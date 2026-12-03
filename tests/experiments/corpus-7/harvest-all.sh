#!/bin/sh
# Harvests the seventh batch: the weeks of the public draw (../corpus-final/draw.out) after the last
# one the sixth batch opened, in order, until two hundred papers are accepted. It refuses to start
# before the sixth batch's harvest is done.
cd "$(dirname "$0")"
grep -q "HARVEST DONE with 200 papers" ../corpus-6/harvest-weeks.log || { echo "the sixth batch is not harvested" >&2; exit 1; }
LAST=$(sed -n 's/.* week \([0-9-]*\) starts .*/\1/p' ../corpus-6/harvest-weeks.log | tail -1)
ORDER=$(sed -n 's/^order //p' ../corpus-final/draw.out)
REST=${ORDER#*"$LAST" }
for W in $REST; do
  n=0; [ -f manifest.csv ] && n=$(($(wc -l < manifest.csv) - 1))
  [ "$n" -ge 200 ] && break
  echo "$(date -u +%Y-%m-%dT%H:%M:%SZ) week $W starts with $n papers accepted" >> harvest-weeks.log
  WINDOW_MMDD=$W python3 harvest.py >> harvest.out 2>&1
  echo "$(date -u +%Y-%m-%dT%H:%M:%SZ) week $W ends with $(($(wc -l < manifest.csv) - 1)) papers accepted (exit $?)" >> harvest-weeks.log
done
echo "$(date -u +%Y-%m-%dT%H:%M:%SZ) HARVEST DONE with $(($(wc -l < manifest.csv) - 1)) papers" >> harvest-weeks.log

#!/bin/sh
# Harvests batch six, then batch seven (PREREG-6-7.md). Started once, outside the session, with nohup.
# Each harvester resumes from its own manifest if this is started again. Writes HARVEST-BOTH.done at the end.
A="$(cd "$(dirname "$0")" && pwd)"; H="$(cd "$A/.." && pwd)"
echo $$ > "$A/harvest-both.pid"
sh "$H/corpus-6/harvest-all.sh" && sh "$H/corpus-7/harvest-all.sh"
echo "$(date -u +%Y-%m-%dT%H:%M:%SZ) exit $?" > "$A/HARVEST-BOTH.done"

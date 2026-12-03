#!/bin/sh
# The one run of a batch registered in PREREG-6-7.md. Usage: run-batch.sh <corpus-6|corpus-7>
# It checks that what runs is what was registered, runs transport and the adoption protocol once each,
# and builds the readers' packet. Working copies are removed when each runner ends; the results are in
# <corpus>/E1-specificity/out, <corpus>/A1-adopt/out and <corpus>/classification.
set -u
A="$(cd "$(dirname "$0")" && pwd)"; H="$(cd "$A/.." && pwd)"; B="$1"; C="$H/$B"; R="$A/PREREG-6-7.md"
X="$H/corpus-200/bin/xtex-f34d31d"; L="$C/run-batch.log"
say() { echo "$(date -u +%Y-%m-%dT%H:%M:%SZ) $*" >> "$L"; }
sha() { shasum -a 256 "$1" | cut -d' ' -f1; }
case "$B" in corpus-6|corpus-7) ;; *) echo "usage: run-batch.sh corpus-6|corpus-7" >&2; exit 1;; esac
[ -e "$C/E1-specificity/out" ] || [ -e "$C/A1-adopt/out" ] && { say "REFUSED: an output folder already exists; the run is made once"; exit 1; }
say "pre-flight"
grep -q "$(sha "$X")" "$R" || { say "REFUSED: the binary is not the one of the registration"; exit 1; }
for f in "$C/harvest.py" "$C/E1-specificity/run.py" "$C/classification/READER-BRIEF.md" "$A/run.py" "$A/packet.py" "$A/score_batch.py"; do
  grep -q "$(sha "$f")" "$R" || { say "REFUSED: $f is not the file of the registration"; exit 1; }
done
python3 - "$H" "$B" >> "$L" 2>&1 <<'PY' || { echo "REFUSED: the batch is not as registered" >> "$L"; exit 1; }
import csv, sys
H, B = sys.argv[1:3]; ids = [r["id"] for r in csv.DictReader(open(f"{H}/{B}/manifest.csv"))]
seen = set()
for earlier in ["corpus-200", "corpus-heldout", "corpus-round3", "corpus-final", "corpus-confirm"] + (["corpus-6"] if B == "corpus-7" else []):
    for f in ("manifest.csv", "rejections.csv"):
        seen |= {r["id"] for r in csv.DictReader(open(f"{H}/{earlier}/{f}"))}
print(f"batch: {len(ids)} papers, {len(set(ids))} distinct, {len(set(ids) & seen)} met in an earlier batch")
sys.exit(0 if len(ids) == 200 and len(set(ids)) == 200 and not set(ids) & seen else 1)
PY
say "binary $(sha "$X")"
say "transport starts"
(cd "$C/E1-specificity" && XTEX="$X" OUT_DIR=out WORK_DIR=work python3 run.py > run.log 2>&1); say "transport ends (exit $?): $(grep -c ' check ' "$C/E1-specificity/run.log") files, $(grep -c 'identical True' "$C/E1-specificity/run.log") identical, $(grep -c 'err 0 adv 0' "$C/E1-specificity/run.log") with no diagnostic"
python3 -c "import shutil, sys; shutil.rmtree(sys.argv[1], ignore_errors=True)" "$C/E1-specificity/work"
say "adoption starts"
(cd "$A" && python3 run.py "$C" "$X" out > "$C/adopt.log" 2>&1); say "adoption ends (exit $?): $(tail -1 "$C/adopt.log")"
python3 -c "import shutil, sys; shutil.rmtree(sys.argv[1], ignore_errors=True)" "$C/A1-adopt/work-out"
(cd "$A" && python3 packet.py "$C" out "$C/classification") >> "$L" 2>&1
say "packet built: $(wc -l < "$C/classification/items.jsonl") items"
say "free disk: $(df -h "$C" | tail -1 | awk '{print $4}')"
say "RUN DONE"

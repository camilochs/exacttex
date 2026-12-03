#!/bin/sh
# The one run of the final exam (PREREG.md, AMENDMENT-1.md). It checks that what runs is what was
# registered, runs transport and the ramp once each, and builds the readers' packet. Each runner's
# working copy is removed when its run ends; the results are in E1-specificity/out and E2-annotation-cost/out.
set -u
cd "$(dirname "$0")"; H="$(cd .. && pwd)"; X="$H/corpus-200/bin/xtex-e1a71cf"; L="$PWD/run-final.log"
say() { echo "$(date -u +%Y-%m-%dT%H:%M:%SZ) $*" >> "$L"; }
sha() { shasum -a 256 "$1" | cut -d' ' -f1; }
[ -e E1-specificity/out ] || [ -e E2-annotation-cost/out ] && { say "REFUSED: an output folder already exists; the run is made once"; exit 1; }
say "pre-flight"
grep -q "$(sha "$X")" AMENDMENT-1.md || { say "REFUSED: the binary is not the one of AMENDMENT-1.md"; exit 1; }
for f in harvest.py draw.py E1-specificity/run.py E2-annotation-cost/run.py; do grep -q "$(sha $f)" PREREG.md || { say "REFUSED: $f is not the file of PREREG.md"; exit 1; }; done
grep -q "$(sha "$H/corpus-200/X7-same-sites/READER-BRIEF.md")" PREREG.md || { say "REFUSED: the readers' brief changed"; exit 1; }
python3 - "$H" >> "$L" 2>&1 <<'PY' || { echo "REFUSED: the batch is not as registered" >> "$L"; exit 1; }
import csv, sys
H = sys.argv[1]; ids = [r["id"] for r in csv.DictReader(open(H + "/corpus-final/manifest.csv"))]
seen = set()
for earlier in ("corpus-200", "corpus-heldout", "corpus-round3"):
    for f in ("manifest.csv", "rejections.csv"):
        seen |= {r["id"] for r in csv.DictReader(open(f"{H}/{earlier}/{f}"))}
print(f"batch: {len(ids)} papers, {len(set(ids))} distinct, {len(set(ids) & seen)} met in an earlier round")
sys.exit(0 if len(ids) == 200 and len(set(ids)) == 200 and not set(ids) & seen else 1)
PY
say "binary $(sha "$X")"
say "E1 starts"
(cd E1-specificity && XTEX="$X" OUT_DIR=out WORK_DIR=work python3 run.py > run.log 2>&1); say "E1 ends (exit $?): $(grep -c ' check ' E1-specificity/run.log) files, $(grep -c 'identical True' E1-specificity/run.log) identical, $(grep -c 'err 0 adv 0' E1-specificity/run.log) with no diagnostic"
python3 -c "import shutil; shutil.rmtree('E1-specificity/work', ignore_errors=True)"
say "E2 starts"
(cd E2-annotation-cost && XTEX="$X" OUT_DIR=out WORK_DIR=work python3 run.py > run.log 2>&1); say "E2 ends (exit $?): $(grep -c 'files=' E2-annotation-cost/run.log) papers, $(grep -c FAILED E2-annotation-cost/run.log) failed"
python3 -c "import shutil; shutil.rmtree('E2-annotation-cost/work', ignore_errors=True)"
python3 classification/packet.py "$PWD" out "$PWD/classification" >> "$L" 2>&1
say "packet built: $(wc -l < classification/items.jsonl) items"
say "free disk: $(df -h "$PWD" | tail -1 | awk '{print $4}')"
say "RUN DONE"

#!/usr/bin/env python3
"""X7: the naive checker's errors on the 200 papers, kept only where ExactTeX had the same name under
contract on the first pass (build c69bd22).

Under contract on the first pass = a construct the compiler read: every @id, @ref and @cite key in
the repaired twin (E2 work-<build>), plus the names of the records the ramp reverted for a hard error
(E2 out-<build> "defects"). A construct the ramp wrote where none is read (a leak) was never under
contract and is not counted.

Kept, per check: declared twice if the name has an @id; declared nowhere, prefix against class and
prose word against class if the name has an @ref; key in no bibliography if the key is in an @cite.
Writes out/same-sites.csv."""
import csv, json, os, re, collections
from pathlib import Path
H = Path(__file__).resolve().parent; C = H.parent
BUILD = os.environ.get("BUILD", "c69bd22")
NEED = {"declared twice": "id", "declared nowhere": "ref", "prefix against class": "ref", "prose word against class": "ref", "key in no bibliography": "cite"}
CODE = {"XT1001": "id", "XT1003": "ref", "XT1004": "ref", "XT1020": "ref", "XT1005": "cite"}
RX = {"id": re.compile(r"@id\(([^)\n]*)\)"), "ref": re.compile(r"@(?:ref|cref|Cref|autoref|pageref)\(([^)\n]*)\)"),
      "cite": re.compile(r"@(?:cite|citep|citet|textcite|parencite)\(([^)\n]*)\)")}
contract = collections.defaultdict(lambda: collections.defaultdict(set)); sites = collections.Counter()
for p in sorted((C / f"E2-annotation-cost/out-{BUILD}").glob("*.json")):
    if p.name.endswith(".check.json"): continue
    pid = p.name[:-5]
    for f in (C / f"E2-annotation-cost/work-{BUILD}" / pid).rglob("*.xtex"):
        if "build" in f.parts: continue
        t = f.read_text(encoding="utf-8", errors="replace")
        for kind, rx in RX.items():
            for m in rx.finditer(t):
                names = [k.strip() for k in m.group(1).split(",")] if kind == "cite" else [m.group(1).strip()]
                contract[pid][kind].update(names); sites[kind] += len(names)
    for r in json.load(open(p)).get("defects", []):
        contract[pid][CODE[r["code"]]].add(r["name"])
N = list(csv.DictReader(open(C / "X4-naive-baseline/out/naive-errors.csv")))
kept = [r for r in N if r["name"] in contract[r["paper"]][NEED[r["kind"]]]]
(H / "out").mkdir(exist_ok=True)
with open(H / "out/same-sites.csv", "w", newline="") as f:
    w = csv.DictWriter(f, fieldnames=["paper", "kind", "name"]); w.writeheader(); w.writerows(kept)
print("constructs under contract in the repaired twins:", dict(sites))
print(f"naive errors: {len(N)}; on the same sites: {len(kept)} in {len({r['paper'] for r in kept})} papers")
a = collections.Counter(r["kind"] for r in N); b = collections.Counter(r["kind"] for r in kept)
for k in sorted(a): print(f"  {k:26s} {a[k]:4d} -> {b[k]:4d}")

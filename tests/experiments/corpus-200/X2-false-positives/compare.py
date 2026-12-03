#!/usr/bin/env python3
"""X2: first-pass hard errors on the 200 unplanted papers after the mechanical ramp, per build, split into
defects of the document and records that are not (the ramp's own classification, checked by X3).
Reads E2-annotation-cost/out (build 9731d47) and out-7ed9eb1 (main on 2026-12-02)."""
import json, collections
from pathlib import Path
E2 = Path(__file__).resolve().parents[1] / "E2-annotation-cost"
CRIT = {"XT1004": "prefix", "XT1020": "prose word"}
def tally(out):
    diags = collections.Counter(); recs = collections.Counter(); papers = collections.defaultdict(set)
    for p in sorted((E2 / out).glob("*.json")):
        if p.name.endswith(".check.json"): continue
        pid = p.name[:-5]
        first = [d for d in json.load(open(E2 / out / f"{pid}.unrepaired.check.json")).get("diagnostics", []) if d.get("severity") == "error"]
        diags["errors"] += len(first)
        for r in json.load(open(p)).get("defects", []):
            c = r["classification"]
            real = c.startswith("real") or (r["code"] in CRIT and "\\verb" not in c and "classed as equation" not in c)
            key = (r["code"], "defect" if real else "not a defect")
            recs[key] += 1; papers[key].add(pid)
    return diags, recs, papers
for out in ("out", "out-7ed9eb1"):
    d, r, p = tally(out)
    tot = sum(r.values()); bad = sum(n for (c, k), n in r.items() if k == "not a defect")
    print(f"== {out}: first-pass error diagnostics {d['errors']}; records {tot}; not a defect {bad} ({100*bad/tot:.0f}%)")
    for (c, k), n in sorted(r.items()): print(f"   {c} {CRIT.get(c,''):10s} {k:13s} {n:4d} records in {len(p[(c,k)])} papers")

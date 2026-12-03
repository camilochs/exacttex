#!/usr/bin/env python3
"""Counts of an agent_edits.py run. Usage: python3 agent_edits_summary.py <output name> > agent_edits_<name>.out"""
import collections, json, sys
from pathlib import Path
R = [json.load(open(f)) for f in sorted((Path(__file__).resolve().parents[1] / "agent-edits" / sys.argv[1]).glob("*.json"))]
c = collections.Counter(); kinds = collections.Counter()
for r in R:
    c["papers"] += 1
    if r.get("skipped"): c["skipped: " + r["skipped"]] += 1; continue
    c["edited"] += 1; kinds[r["request_kind"]] += 1
    intro = sum(len(v) for v in r["introduced"].values()); cau = sum(len(v) for v in r["caught"].values())
    c["edits returned"] += r["edits"]; c["proposals placed"] += r["proposals"]; c["edits refused"] += r["refused"]
    c["defects introduced"] += intro; c["papers with a defect introduced"] += intro > 0; c["defects caught while pending"] += cau
    c["false alarms"] += len(r["false_alarms"]); c["other errors"] += len(r["other_errors"])
    c["rejecting every proposal restores the paper"] += bool(r.get("reject_all_restores"))
    c["latexmk -Werror signals the edit"] += bool(r["werror_signals"]) and intro > 0
    for k, v in r["introduced"].items(): c[f"introduced {k}"] += len(v)
print(f"model: {R[0]['model'] if R else ''}")
for k, v in c.items(): print(f"{k}: {v}")
for k, v in kinds.items(): print(f"request {k}: {v}")

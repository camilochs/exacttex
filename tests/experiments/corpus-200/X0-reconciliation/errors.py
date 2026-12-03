#!/usr/bin/env python3
"""X0b: first-pass errors (E2 out/<id>.unrepaired.check.json) against the records the ramp classified
(E2 out/<id>.json "defects", gathered over every revert round). Prints both by code and the difference."""
import json, glob, collections
from pathlib import Path
E2 = Path(__file__).resolve().parents[1] / "E2-annotation-cost/out"
first = collections.Counter(); recs = collections.Counter(); only_later = collections.Counter(); first_unmatched = []
for p in sorted(E2.glob("*.unrepaired.check.json")):
    pid = p.name.split(".unrepaired")[0]
    d0 = [d for d in json.load(open(p)).get("diagnostics", []) if d.get("severity") == "error"]
    r = json.load(open(E2 / f"{pid}.json"))
    defs = r.get("defects", [])
    for d in d0: first[d["code"]] += 1
    for d in defs: recs[d["code"]] += 1
    k0 = collections.Counter((d["code"], d.get("name") or d.get("message")) for d in d0)
    kd = collections.Counter((d["code"], d.get("name")) for d in defs)
    for k, n in (k0 - kd).items(): first_unmatched.append((pid, k, n))
    for k, n in (kd - k0).items(): only_later[k[0]] += n
print("first-pass errors by code:", dict(first), "sum", sum(first.values()))
print("classified records by code:", dict(recs), "sum", sum(recs.values()))
print("records raised only in a later round, by code:", dict(only_later))
print("first-pass errors with no classified record:", len(first_unmatched))
for x in first_unmatched[:20]: print("  ", x)

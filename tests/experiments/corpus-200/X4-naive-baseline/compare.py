#!/usr/bin/env python3
"""X4: naive errors (out/naive-errors.csv) against the 62 defects verified on build 7ed9eb1 (X2), and
against ExactTeX's first-pass records on the same build. Writes out/naive-unmatched.csv for reading."""
import csv, json, random, collections
from pathlib import Path
C = Path(__file__).resolve().parents[1]
KIND = {"XT1001": "declared twice", "XT1003": "declared nowhere", "XT1005": "key in no bibliography", "XT1004": "prefix against class", "XT1020": "prose word against class"}
NOT = {("2212.14882", "app:tab:questionnaire_answers")}            # X2: a naming convention, not a defect
real, xt_not = set(), set()
for p in (C / "E2-annotation-cost/out-7ed9eb1").glob("*.json"):
    if p.name.endswith(".check.json"): continue
    pid = p.name[:-5]
    for r in json.load(open(p)).get("defects", []):
        k = (pid, KIND[r["code"]], r["name"])
        ok = (pid, r["name"]) not in NOT if r["code"] in ("XT1004", "XT1020") else r["classification"].startswith("real")
        (real if ok else xt_not).add(k)
N = [(r["paper"], r["kind"], r["name"]) for r in csv.DictReader(open(Path(__file__).parent / "out/naive-errors.csv"))]
hit = [n for n in N if n in real]; miss = real - set(N); un = [n for n in N if n not in real]
print(f"verified defects: {len(real)}; naive finds {len(hit)}, misses {len(miss)}")
print("  missed:", sorted(miss))
print(f"naive errors not among the verified defects: {len(un)} of {len(N)}", dict(collections.Counter(k for _, k, _ in un)))
print(f"  of which ExactTeX also raised and X2 read as not a defect: {sum(n in xt_not for n in un)}")
with open(Path(__file__).parent / "out/naive-unmatched.csv", "w", newline="") as f:
    w = csv.writer(f); w.writerow(["paper", "kind", "name"]); w.writerows(un)

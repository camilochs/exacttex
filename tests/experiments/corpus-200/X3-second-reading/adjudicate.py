#!/usr/bin/env python3
"""X3: the first-pass records of a build, relabelled by the two blind readers' consensus. The two items
the readers split on are settled here by reading the source, with the reason stated:
  #80  1505.06236 F1Eval: defect. Line 394 reads "From Fig. \\ref{F1Eval}" and F1Eval labels a table*.
  #129 1908.08190 eq:logi-setup: not a defect. The only \\ref to it is at line 2412, after \\end{document} (line 2325).
Usage: adjudicate.py [out-dir of E2, default out-62689dc]"""
import csv, json, sys, collections
from pathlib import Path
H = Path(__file__).resolve().parent; C = H.parent
OUT = C / "E2-annotation-cost" / (sys.argv[1] if len(sys.argv) > 1 else "out-62689dc")
CHECK = {"XT1001": "declared twice", "XT1003": "declared nowhere", "XT1005": "key in no bibliography", "XT1004": "prefix against class", "XT1020": "prose word against class"}
SETTLED = {80: "defect", 129: "not a defect"}
key = {(r["paper"], r["check"], r["name"]): int(r["item"]) for r in csv.DictReader(open(H / "key.csv")) if r["origin"] == "exacttex"}
rd = [{int(r["item"]): r["verdict"].strip().lower() for r in csv.DictReader(open(H / f"reader-{n}.csv"))} for n in "ab"]
def verdict(i):
    return SETTLED[i] if i in SETTLED else (rd[0][i] if rd[0][i] == rd[1][i] else "split")
rec = collections.Counter(); dist = collections.defaultdict(set); papers = collections.defaultdict(set); unseen = 0
for p in sorted(OUT.glob("*.json")):
    if p.name.endswith(".check.json"): continue
    pid = p.name[:-5]
    for r in json.load(open(p)).get("defects", []):
        i = key.get((pid, CHECK[r["code"]], r["name"]))
        if i is None: unseen += 1; continue
        v = verdict(i); rec[(r["code"], v)] += 1; dist[(r["code"], v)].add((pid, r["name"])); papers[v].add(pid)
print(f"{OUT.name}: records not in the readers' packet: {unseen}")
for k in sorted(rec): print(f"  {k[0]} {CHECK[k[0]]:26s} {k[1]:13s} records {rec[k]:3d}  distinct names {len(dist[k]):3d}")
for v in ("defect", "not a defect", "split"):
    n = sum(c for (code, w), c in rec.items() if w == v)
    if n: print(f"  {v}: {n} records, {sum(len(s) for (code, w), s in dist.items() if w == v)} distinct names, {len(papers[v])} papers")

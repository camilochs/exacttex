#!/usr/bin/env python3
"""Round 2: the two readers' verdicts on every first-pass error record of build 25a047b, and what is
left of the records the readers call "not a defect" on a later build.
Usage: score.py [out-dir of E2 for the later build]"""
import csv, json, sys, glob, collections
from pathlib import Path
H = Path(__file__).resolve().parent; C = H.parent
key = {int(r["item"]): r for r in csv.DictReader(open(H / "key.csv"))}
rd = [{int(r["item"]): r["verdict"].strip().lower() for r in csv.DictReader(open(H / f"reader-{n}.csv"))} for n in "ab"]
both = [(rd[0][i], rd[1][i]) for i in key]; n = len(both)
po = sum(a == b for a, b in both) / n
pa = collections.Counter(a for a, _ in both); pb = collections.Counter(b for _, b in both)
pe = sum(pa[c] * pb[c] for c in set(pa) | set(pb)) / n / n
print(f"items {n}; readers agree on {sum(a == b for a, b in both)}; Cohen's kappa {(po - pe) / (1 - pe):.2f}")
print("split:", [(i, key[i]["paper"], key[i]["check"], key[i]["name"], rd[0][i], rd[1][i]) for i in key if rd[0][i] != rd[1][i]])
V = {(k["paper"], k["code"], k["name"]): (rd[0][i] if rd[0][i] == rd[1][i] else "split") for i, k in key.items()}
def tally(out):
    rec = collections.Counter(); names = collections.defaultdict(set); papers = collections.defaultdict(set)
    for p in sorted(glob.glob(str(C / "E2-annotation-cost" / out / "*.json"))):
        if p.endswith(".check.json"): continue
        pid = Path(p).name[:-5]; d = json.load(open(p)); lk = " ".join(json.dumps(l) for l in d.get("leaks", []))
        for r in d.get("defects", []):
            v = V.get((pid, r["code"], r["name"]), "unread")
            if v == "not a defect" and r["code"] == "XT1003" and f"@id({r['name']})" in lk: v = "ramp"
            rec[v] += 1; names[v].add((pid, r["code"], r["name"])); papers[v].add(pid)
    return rec, names, papers
for out in ["out"] + sys.argv[1:]:
    rec, names, papers = tally(out)
    print(f"== {out}: records {sum(rec.values())}")
    for v in ("defect", "ramp", "not a defect", "split", "unread"):
        if rec[v]: print(f"   {v:13s} records {rec[v]:4d}  names {len(names[v]):4d}  papers {len(papers[v]):3d}")
    if out != "out":
        print("   compiler false positives left:", sorted(names["not a defect"]))

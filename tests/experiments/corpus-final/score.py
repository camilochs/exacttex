#!/usr/bin/env python3
"""The final batch: every error record placed in one class by the rules of AMENDMENT-3.md.

Usage: score.py [E2 out folder, default out]. Reads classification/{key.csv,reader-a.csv,reader-b.csv}
and E2-annotation-cost/<out>/<paper>.json. Prints agreement, the classes with records, identifiers and
papers, the splits and the compiler false positives by paper."""
import csv, json, sys, glob, collections
from pathlib import Path

H = Path(__file__).resolve().parent; OUT = sys.argv[1] if len(sys.argv) > 1 else "out"; C = H / "classification"
key = {int(r["item"]): r for r in csv.DictReader(open(C / "key.csv"))}
rd = [{int(r["item"]): r["verdict"].strip().lower() for r in csv.DictReader(open(C / f"reader-{n}.csv"))} for n in "ab"]
assert all(set(r) == set(key) for r in rd), "a reader's file does not hold every item once"
both = [(rd[0][i], rd[1][i]) for i in key]; n = len(both)
po = sum(a == b for a, b in both) / n
pa = collections.Counter(a for a, _ in both); pb = collections.Counter(b for _, b in both)
pe = sum(pa[c] * pb[c] for c in set(pa) | set(pb)) / n / n
print(f"items {n}; readers agree on {sum(a == b for a, b in both)}; Cohen's kappa {(po - pe) / (1 - pe):.2f}")
print("reader a:", dict(pa), "| reader b:", dict(pb))
label = {(k["paper"], k["code"], k["name"]): (rd[0][i] if rd[0][i] == rd[1][i] else "split") for i, k in key.items()}
print("splits:", [(i, key[i]["paper"], key[i]["code"], key[i]["name"], rd[0][i], rd[1][i]) for i in key if rd[0][i] != rd[1][i]])

def place(pid, code, name, leaks):
    v = label.get((pid, code, name), "unread")
    if v == "defect": return "defect of the published paper"
    if v == "split": return "split"
    if v == "unread": return "unread"
    if code == "XT1009": return "fault of the harness"
    if code == "XT1003" and f"@id({name})" in leaks: return "annotation the ramp wrote where none is read"
    return "false positive of the compiler"

rec = collections.Counter(); ids = collections.defaultdict(set); papers = collections.defaultdict(set); fp = collections.defaultdict(list)
total_papers = 0
for p in sorted(glob.glob(str(H / "E2-annotation-cost" / OUT / "*.json"))):
    if p.endswith(".check.json"): continue
    total_papers += 1
    pid = Path(p).name[:-5]; d = json.load(open(p)); leaks = " ".join(json.dumps(l) for l in d.get("leaks", []))
    loop = [(r["code"], r["name"]) for r in d.get("defects", [])]
    left = [(x["code"], x.get("name") or "") for x in d.get("diagnostics", []) if x.get("severity") == "error" and (x["code"], x.get("name") or "") not in set(loop)]
    for code, name in loop + left:
        c = place(pid, code, name, leaks); rec[c] += 1; ids[c].add((pid, code, name)); papers[c].add(pid)
        if c == "false positive of the compiler": fp[pid].append((code, name))
print(f"== {OUT}: {total_papers} papers, {sum(rec.values())} error records in {len(set().union(*papers.values()))} papers")
for c in ("defect of the published paper", "annotation the ramp wrote where none is read", "fault of the harness", "false positive of the compiler", "split", "unread"):
    if rec[c]: print(f"   {c:46s} records {rec[c]:4d}  identifiers {len(ids[c]):4d}  papers {len(papers[c]):3d}")
print("compiler false positives by paper:", {p: (len(v), sorted({c for c, _ in v})) for p, v in fp.items()})
d = ids["defect of the published paper"]; print("defects by code:", dict(collections.Counter(c for _, c, _ in d)), "| records by code:", {})

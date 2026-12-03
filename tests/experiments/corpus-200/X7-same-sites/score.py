#!/usr/bin/env python3
"""X7: the two readers' verdicts on the naive checker's 322 same-site errors, and the comparison with
ExactTeX's records on those same sites (build c69bd22, labels of X3)."""
import csv, json, collections
from pathlib import Path
H = Path(__file__).resolve().parent; C = H.parent
key = {int(r["item"]): r for r in csv.DictReader(open(H / "key.csv"))}
rd = [{int(r["item"]): r["verdict"].strip().lower() for r in csv.DictReader(open(H / f"reader-{n}.csv"))} for n in "ab"]
both = [(rd[0][i], rd[1][i]) for i in key]
n = len(both); po = sum(a == b for a, b in both) / n
pa = collections.Counter(a for a, _ in both); pb = collections.Counter(b for _, b in both)
pe = sum(pa[c] * pb[c] for c in set(pa) | set(pb)) / n / n
print(f"items {n}; readers agree on {sum(a == b for a, b in both)}; Cohen's kappa {(po - pe) / (1 - pe):.2f}")
by = collections.defaultdict(collections.Counter)
for i, k in key.items():
    v = rd[0][i] if rd[0][i] == rd[1][i] else "split"; by[k["check"]][v] += 1; by["ALL"][v] += 1
for c in sorted(by): print(f"  {c:26s} {dict(by[c])}")
print("split items:", [(i, key[i]["paper"], key[i]["check"], key[i]["name"], rd[0][i], rd[1][i]) for i in key if rd[0][i] != rd[1][i]])
# ExactTeX's real names on these sites (X3 consensus), and which of them the naive checker also raised
x3 = {(r["paper"], r["check"], r["name"]): int(r["item"]) for r in csv.DictReader(open(C / "X3-second-reading/key.csv")) if r["origin"] == "exacttex"}
r3 = [{int(r["item"]): r["verdict"].strip().lower() for r in csv.DictReader(open(C / f"X3-second-reading/reader-{n}.csv"))} for n in "ab"]
SET = {80: "defect", 129: "not a defect"}
xreal = {k for k, i in x3.items() if (SET.get(i) or r3[0][i]) == "defect"}
naive_real = {(k["paper"], k["check"], k["name"]) for i, k in key.items() if rd[0][i] == rd[1][i] == "defect"}
print(f"ExactTeX real names (X3): {len(xreal)}; naive real names on the same sites (both readers): {len(naive_real)}; shared: {len(xreal & naive_real)}")
print("  real for naive only:", sorted(naive_real - xreal))
print("  real for ExactTeX only:", sorted(xreal - naive_real))

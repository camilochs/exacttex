#!/usr/bin/env python3
"""X3: agreement of the two blind readers with the original classification of ExactTeX's records and
with each other (Cohen's kappa on defect vs not, "cannot tell" kept apart), and, for the naive
checker's sampled errors, the share each reader calls a defect. Reads key.csv, reader-a.csv, reader-b.csv."""
import csv, collections
from pathlib import Path
H = Path(__file__).resolve().parent
key = {int(r["item"]): r for r in csv.DictReader(open(H / "key.csv"))}
rd = {n: {int(r["item"]): r for r in csv.DictReader(open(H / f"reader-{n}.csv"))} for n in ("a", "b")}

def kappa(pairs):
    pairs = [(x, y) for x, y in pairs if x in ("defect", "not a defect") and y in ("defect", "not a defect")]
    n = len(pairs)
    if not n: return float("nan"), 0
    po = sum(x == y for x, y in pairs) / n
    px = collections.Counter(x for x, _ in pairs); py = collections.Counter(y for _, y in pairs)
    pe = sum(px[c] * py[c] for c in ("defect", "not a defect")) / n / n
    return ((po - pe) / (1 - pe) if pe < 1 else 1.0), n

for n in ("a", "b"):
    missing = set(key) - set(rd[n])
    print(f"reader {n}: {len(rd[n])} rows, missing {sorted(missing)[:10]}")
ex = [i for i, k in key.items() if k["origin"] == "exacttex"]
nv = [i for i, k in key.items() if k["origin"] == "naive"]
V = lambda n, i: rd[n].get(i, {}).get("verdict", "").strip().lower()
print("\nExactTeX records (", len(ex), ")")
for n in ("a", "b"):
    k, m = kappa([(key[i]["original"], V(n, i)) for i in ex])
    agree = sum(key[i]["original"] == V(n, i) for i in ex)
    print(f"  reader {n} vs original: agrees on {agree}/{len(ex)}; kappa {k:.2f} over {m} decided; cannot tell {sum(V(n, i) == 'cannot tell' for i in ex)}")
k, m = kappa([(V("a", i), V("b", i)) for i in ex]); print(f"  reader a vs b: kappa {k:.2f} over {m}")
print("  disagreements with the original:")
for i in ex:
    if V("a", i) != key[i]["original"] or V("b", i) != key[i]["original"]:
        print(f"    #{i} {key[i]['paper']} {key[i]['check']} {key[i]['name']!r}: original={key[i]['original']} a={V('a', i)} b={V('b', i)}")
print("\nNaive-only errors sampled (", len(nv), ")")
for n in ("a", "b"):
    c = collections.Counter(V(n, i) for i in nv); print(f"  reader {n}: {dict(c)}")
k, m = kappa([(V("a", i), V("b", i)) for i in nv]); print(f"  reader a vs b: kappa {k:.2f} over {m}")
by = collections.defaultdict(collections.Counter)
for i in nv:
    both = V("a", i) if V("a", i) == V("b", i) else "split"
    by[key[i]["check"]][both] += 1
for c, cnt in sorted(by.items()): print(f"  {c:26s} {dict(cnt)}")

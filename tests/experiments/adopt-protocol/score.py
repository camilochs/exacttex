#!/usr/bin/env python3
"""Scores a run of the adoption protocol against the labels the two readers already gave.

Usage: score.py <output name> [--items]      (the name given to run.py, e.g. out-3c0e4ce)

For each of the five batches it reads <corpus>/A1-adopt/<output name>/<paper>.json and gives every
distinct error (paper, code, name) the label two readers gave that same error when they read the batch
under the ramp protocol: "defect" or "not a defect" where both agree, the settled answer where they
split and the split was settled in writing, "unread" where no reader has seen the item. An unread item
is counted in no class: it needs a reading before any number of this run is quoted.

Labels: corpus-200/X3-second-reading (with its adjudicate.py), corpus-heldout/R2-classification,
corpus-round3/R3-classification, corpus-final/classification and classification-supplement,
corpus-confirm/classification and classification-e1a71cf. --items prints every error with its label."""
import csv, glob, json, re, sys, collections
from pathlib import Path

H = Path(__file__).resolve().parent.parent
OUT = sys.argv[1]
CODE = {"declared twice": "XT1001", "declared nowhere": "XT1003", "key in no bibliography": "XT1005",
        "prefix against class": "XT1004", "prose word against class": "XT1020"}
PACKETS = {"corpus-200": ["X3-second-reading"], "corpus-heldout": ["R2-classification"], "corpus-round3": ["R3-classification"],
           "corpus-final": ["classification"], "corpus-confirm": ["classification", "classification-e1a71cf"]}
# Splits settled by reading the source; the reason of each is in the file named beside it.
SETTLED = {
    ("corpus-round3", "1910.00707", "XT1020", "table:3gauss"): "defect",                 # corpus-round3/ROUND3-RESULTS.md
    ("corpus-final", "2501.11760", "XT1020", "fig:CoMem_HumanPancreas"): "defect",       # corpus-final/FINAL-RESULTS.md
    ("corpus-round3", "2006.01958", "XT1001", "epsilondelta"): "not a defect",           # corpus-final/FINAL-RESULTS.md, the supplement
    ("corpus-round3", "2006.01958", "XT1001", "hardness2"): "not a defect",
}

def readers(folder):
    return [{int(r["item"]): r["verdict"].strip().lower() for r in csv.DictReader(open(folder / f"reader-{n}.csv"))} for n in "ab"]

def labels():
    L = {}
    for corpus, packets in PACKETS.items():
        for packet in packets:
            folder = H / corpus / packet; rd = readers(folder); settled = {}
            if (folder / "adjudicate.py").exists():
                m = re.search(r"SETTLED = \{([^}]*)\}", (folder / "adjudicate.py").read_text())
                settled = {int(a): b for a, b in re.findall(r'(\d+): "([a-z ]+)"', m.group(1))}
            for k in csv.DictReader(open(folder / "key.csv")):
                if k.get("origin", "exacttex") != "exacttex": continue
                i = int(k["item"]); a, b = rd[0][i], rd[1][i]; key = (corpus, k["paper"], k.get("code") or CODE[k["check"]], k["name"])
                L[key] = a if a == b else settled.get(i) or SETTLED.get(key, "split")
    sup = H / "corpus-final" / "classification-supplement"; rd = readers(sup)
    for k in csv.DictReader(open(sup / "key.csv")):
        i = int(k["item"]); key = (k["corpus"], k["paper"], k["code"], k["name"])
        if i in rd[0] and i in rd[1]: L[key] = rd[0][i] if rd[0][i] == rd[1][i] else SETTLED.get(key, "split")
    return L

L = labels(); total = collections.Counter(); advisories = collections.Counter(); rows = []
print(f"| Batch | Papers | Refused | Error records | Distinct errors | Defect | Not a defect | Split | Unread |\n|---|---|---|---|---|---|---|---|---|")
for corpus in PACKETS:
    files = sorted(glob.glob(str(H / corpus / "A1-adopt" / OUT / "*.json")))
    c = collections.Counter(papers=len(files)); seen = set()
    for p in files:
        r = json.load(open(p)); c["refused"] += r.get("check_exit") not in (0, None); c["unchecked"] += r.get("check_exit") is None
        for code, n in (r.get("advisories") or {}).items(): advisories[code] += n
        for e in r.get("errors", []):
            c["records"] += 1; key = (corpus, r["paper"], e["code"], e["name"])
            if key in seen: continue
            seen.add(key); label = L.get(key, "unread"); c[label] += 1; rows.append((label, *key, e["file"], e["line"]))
    c["distinct"] = len(seen); total.update(c)
    print(f"| {corpus} | {c['papers']} | {c['refused']} | {c['records']} | {c['distinct']} | {c['defect']} | {c['not a defect']} | {c['split']} | {c['unread']} |")
c = total
print(f"| all | {c['papers']} | {c['refused']} | {c['records']} | {c['distinct']} | {c['defect']} | {c['not a defect']} | {c['split']} | {c['unread']} |")
print("\nAdvisories:", ", ".join(f"{k} {v}" for k, v in sorted(advisories.items())), "| papers not checked:", c["unchecked"])
by = collections.Counter((r[0], r[3]) for r in rows)
print("By code:", ", ".join(f"{code} {label} {n}" for (label, code), n in sorted(by.items(), key=lambda x: (x[0][1], x[0][0]))))
if "--items" in sys.argv:
    for r in sorted(rows): print("  ", *r)
else:
    for r in sorted(rows):
        if r[0] != "defect": print("  ", *r)

#!/usr/bin/env python3
"""Scores one batch read under the adoption protocol (PREREG-6-7.md).

Usage: score_batch.py <corpus folder> [output name, default out]

Reads <corpus>/A1-adopt/<out>/<paper>.json, <corpus>/E1-specificity/<out>/files.csv and
<corpus>/classification/{key.csv,reader-a.csv,reader-b.csv}. Every item of the packet is placed by the
two readers' labels:

  an error both call "defect"            a defect of the published paper
  an error both call "not a defect"      a false positive of the compiler
  an error with a code outside the brief a false positive of the compiler, with no reading
  an advisory both call "defect"         a defect the build is not stopped for
  an advisory both call "not a defect"   an advisory on a document that is right
  the readers disagree                   a split, settled by reading the source and listed with both labels
  either says "cannot tell"              listed, in no class

Prints transport, adoption, the readers' agreement and the classes with records, distinct names and papers."""
import collections, csv, glob, json, math, sys
from pathlib import Path

C = Path(sys.argv[1]).resolve(); OUT = sys.argv[2] if len(sys.argv) > 2 else "out"; K = C / "classification"
key = {int(r["item"]): r for r in csv.DictReader(open(K / "key.csv"))}
rd = [{int(r["item"]): r["verdict"].strip().lower() for r in csv.DictReader(open(K / f"reader-{n}.csv"))} for n in "ab"]
assert all(set(r) == set(key) for r in rd), "a reader's file does not hold every item once"
SETTLED = {}    # item -> label, each with the file and line that settles it, written in the batch's RESULTS file
if (K / "settled.csv").exists(): SETTLED = {int(r["item"]): r["label"].strip().lower() for r in csv.DictReader(open(K / "settled.csv"))}

def wilson(k, n, z=1.96):
    if not n: return (0.0, 1.0)
    p = k / n; d = 1 + z * z / n; c = p + z * z / (2 * n); h = z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n))
    return ((c - h) / d, (c + h) / d)

rows = list(csv.DictReader(open(C / "E1-specificity" / OUT / "files.csv")))
print(f"transport: {sum(r['identical'] == 'True' for r in rows)} of {len(rows)} files byte-identical; "
      f"{sum(int(r['errors'] or 0) == 0 and int(r['advisories'] or 0) == 0 for r in rows)} with no diagnostic")
both = [(rd[0][i], rd[1][i]) for i in key]; n = len(both)
if n:
    po = sum(a == b for a, b in both) / n; pa = collections.Counter(a for a, _ in both); pb = collections.Counter(b for _, b in both)
    pe = sum(pa[c] * pb[c] for c in set(pa) | set(pb)) / n / n
    print(f"readers: {n} items, agree on {sum(a == b for a, b in both)}, Cohen's kappa {(po - pe) / (1 - pe) if pe < 1 else 1.0:.2f}; a {dict(pa)}; b {dict(pb)}")
label = {}
for i, k in key.items():
    a, b = rd[0][i], rd[1][i]
    v = "cannot tell" if "cannot tell" in (a, b) else a if a == b else SETTLED.get(i, "split")
    label[(k["paper"], k["check"], k["name"])] = (v, i, a, b)
CHECK = {"XT1001": "declared twice", "XT1003": "declared nowhere", "XT1005": "key in no bibliography", "XT1020": "prose word against class",
         "XT1009": "imported file not found", "XT2004": "declared nowhere", "XT2006": "declared nowhere", "XT2005": "key in no bibliography",
         "XT2007": "prefix against class"}
NAME = {("error", "defect"): "error: a defect of the published paper", ("error", "not a defect"): "error: a false positive of the compiler",
        ("advisory", "defect"): "advisory: a defect the build is not stopped for", ("advisory", "not a defect"): "advisory: the document is right"}
rec = collections.Counter(); names = collections.defaultdict(set); papers = collections.defaultdict(set); listed = collections.defaultdict(list)
t = collections.Counter()
for p in sorted(glob.glob(str(C / "A1-adopt" / OUT / "*.json"))):
    d = json.load(open(p)); pid = d["paper"]; t["papers"] += 1; t["refused"] += d.get("check_exit") not in (0, None); t["unchecked"] += d.get("check_exit") is None
    for f in d.get("files", []):
        t["files"] += 1; t["converted"] += bool(f.get("converted")); t["ids"] += f["ids"]; t["refs"] += f["refs"]; t["cites"] += f["citations"]; t["imports"] += f["imports"]
    for v in (d.get("identity") or {}).values(): t["emitted: " + v] += 1
    for severity, records in (("error", d.get("errors", [])), ("advisory", d.get("advisory_items", []))):
        for r in records:
            name = r.get("name") or ""
            if r["code"] not in CHECK: v, cls = "not a defect", "error: a false positive of the compiler (a code outside the brief)"; item = None
            else:
                v, item, a, b = label.get((pid, CHECK[r["code"]], name), ("unread", None, "", ""))
                cls = NAME.get((severity, v), f"{severity}: {v}")
            rec[cls] += 1; names[cls].add((pid, r["code"], name)); papers[cls].add(pid)
            if not cls.endswith("a defect of the published paper") and not cls.endswith("the document is right"):
                listed[cls].append((pid, r["code"], name, item))
print(f"adoption: {t['papers']} papers, {t['converted']} of {t['files']} files converted; {t['ids']} identifiers, {t['refs']} references, {t['cites']} citations, {t['imports']} imports written; "
      + "; ".join(f"{k} {v}" for k, v in sorted(t.items()) if k.startswith("emitted")))
print(f"check: {t['refused']} of {t['papers']} papers refused; {t['unchecked']} not checked")
for cls in sorted(rec):
    print(f"   {cls:62s} records {rec[cls]:4d}  distinct {len(names[cls]):4d}  papers {len(papers[cls]):3d}")
good = len(names["error: a defect of the published paper"]); bad = sum(len(v) for k, v in names.items() if k.startswith("error: a false positive"))
if good + bad:
    lo, hi = wilson(good, good + bad)
    print(f"distinct errors that are defects: {good} of {good + bad} ({100 * good / (good + bad):.1f}%, Wilson 95% {100 * lo:.1f} to {100 * hi:.1f})")
for cls, items in sorted(listed.items()):
    print(cls + ":")
    for it in sorted(set(items), key=str): print("   ", *it)

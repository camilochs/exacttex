#!/usr/bin/env python3
"""X8 tables, from out/rows.jsonl, X6's results, the frozen build's E2 output and X3's readers."""
import csv, json, statistics, collections
from pathlib import Path

H = Path(__file__).resolve().parent; C = H.parent
BUILD = "428f482"
rows = [json.loads(l) for l in open(H / "out/rows.jsonl")]
clean = {r["paper"]: r for r in rows if r["cls"] == "clean"}
built = {p: r for p, r in clean.items() if r["pdf"]}
print(f"clean source builds to a PDF: {len(built)} of {len(clean)}")
print(f"  of those, `latexmk -Werror` exits non-zero on the published source: {sum(r['exit'] != 0 for r in built.values())}"
      f" ({sum(bool(r['warnings']) for r in built.values())} with a reference, citation or label warning, {sum(bool(r['errors']) for r in built.values())} with a LaTeX error)")
x6 = {(r["paper"], r["cls"]): r for r in csv.DictReader(open(C / "X6-like-for-like/out/results.csv")) if r["planted"]}
print("\n| Planted defect | Plants | latexmk -Werror | ExactTeX | Naive checker |\n|---|---|---|---|---|")
LABEL = [("A1-broken-ref", "Reference to nothing"), ("A2-missing-cite", "Citation key in no bibliography"), ("A3-duplicate-id", "Identifier declared twice"),
         ("A4-wrong-class", "Name against its object (prefix)"), ("A7-wrong-word", "Name against its object (prose word)"),
         ("A5-missing-figure", "Figure file missing"), ("A6-invalid-unit", "Length with an invalid unit")]
for cls, label in LABEL:
    P = [(r, x6[(r["paper"], cls)]) for r in rows if r["cls"] == cls and r.get("planted")]
    assert all(r["planted"] == x["planted"] for r, x in P), "a plant differs from X6's"
    n = len(P); pc = lambda k: f"{k} ({100 * k / n:.0f}%)"
    naive = "no such check" if cls in ("A5-missing-figure", "A6-invalid-unit") else pc(sum(x["naive"] == "True" for _, x in P))
    print(f"| {label} | {n} | {pc(sum(bool(r['latexmk']) for r, _ in P))} | {pc(sum(x['xtex'] == 'True' for _, x in P))} | {naive} |")
secs = [r["secs"] for r in rows if r.get("pdf") and r.get("secs") is not None]
print(f"\nlatexmk, seconds per build that wrote a PDF: median {statistics.median(secs)}, mean {statistics.mean(secs):.1f}, max {max(secs)}; timeouts {sum(r.get('exit') == 'timeout' for r in rows)}")
miss = [(r["paper"], r["cls"], r["planted"], "refused" if r["refused"] else "exit 0") for r in rows if r.get("planted") and r["cls"] in ("A1-broken-ref", "A2-missing-cite", "A3-duplicate-id") and not r["latexmk"]]
print("plants of the first three classes latexmk is not credited with:", miss)

# LaTeX's own log on the clean papers against ExactTeX's first-pass records and the readers of X3
KIND = {"XT1003": "undefined reference", "XT1001": "duplicate label", "XT1005": "undefined citation"}
CHECK = {"declared twice": "XT1001", "declared nowhere": "XT1003", "key in no bibliography": "XT1005"}
key = list(csv.DictReader(open(C / "X3-second-reading/key.csv")))
rd = [{int(r["item"]): r["verdict"].strip().lower() for r in csv.DictReader(open(C / f"X3-second-reading/reader-{n}.csv"))} for n in "ab"]
SETTLED = {80: "defect", 129: "not a defect"}
V = lambda i: SETTLED.get(i) or (rd[0][i] if rd[0][i] == rd[1][i] else "split")
verdict = {(k["paper"], CHECK[k["check"]], k["name"]): V(int(k["item"])) for k in key if k["origin"] == "exacttex" and k["check"] in CHECK}
tot = collections.Counter(); inlog = collections.Counter(); latex_only = collections.Counter(); bib_state = collections.Counter()
for p, r in built.items():
    latex = {tuple(w.split(": ", 1)) for w in r["warnings"]}
    d = json.load(open(C / f"E2-annotation-cost/out-{BUILD}/{p}.json"))
    un = json.load(open(C / f"E2-annotation-cost/out-{BUILD}/{p}.unrepaired.check.json"))
    recs = {(x["code"], x["name"]) for x in d.get("defects", []) if x["code"] in KIND}
    for code, name in recs:
        v = verdict.get((p, code, name), "no label"); tot[(code, v)] += 1; inlog[(code, v)] += (KIND[code], name) in latex
    for kind, name in latex - {(KIND[c], n) for c, n in recs}:
        if name.startswith("sub@"): latex_only["label made by the subcaption package"] += 1
        elif kind == "undefined citation": latex_only[kind] += 1; bib_state[(un.get("bibliography") or {}).get("state", "?")] += 1
        else: latex_only[kind] += 1
print("\n| ExactTeX record (first pass) | Readers of X3 | Records | In LaTeX's log |\n|---|---|---|---|")
for k in sorted(tot): print(f"| {k[0]} | {k[1]} | {tot[k]} | {inlog[k]} |")
print("\nwarnings of LaTeX's log with no ExactTeX record:", dict(latex_only))
print("  the undefined citations, by what ExactTeX says of the paper's bibliography:", dict(bib_state))

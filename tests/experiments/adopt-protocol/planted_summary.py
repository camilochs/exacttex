#!/usr/bin/env python3
"""The table of a planted-defect run. Usage: planted_summary.py <corpus folder> <output name of planted.py>

Per class: plants made; how many ExactTeX stops and how many it reports at all (an advisory counts as
reported); how many the naive checker finds; and, over the plants in papers LaTeX builds to a PDF, how
many `latexmk -Werror` refuses for the planted name. Reads rows.jsonl."""
import collections, json, sys
from pathlib import Path

rows = [json.loads(l) for l in open(Path(sys.argv[1]).resolve() / "P1-planted" / sys.argv[2] / "rows.jsonl")]
LABEL = {"A1-broken-ref": "Reference to nothing", "A2-missing-cite": "Citation key in no bibliography", "A3-duplicate-id": "Identifier declared twice",
         "A4-wrong-class": "Name against its object (prefix)", "A7-wrong-word": "Name against its object (prose word)",
         "A5-missing-figure": "Figure file missing", "A6-invalid-unit": "Length with an invalid unit"}
papers = {r["paper"] for r in rows}; skipped = collections.Counter(r["skip"] for r in rows if r["cls"] == "*")
clean = [r for r in rows if r["cls"] == "clean"]
print(f"papers {len(papers)}; left out {dict(skipped)}; planted into {len(clean)}; LaTeX builds {sum(bool(r['latexmk_pdf']) for r in clean)} of them to a PDF, "
      f"and `latexmk -Werror` already refuses {sum(bool(r['latexmk_pdf']) and r['latexmk_exit'] != 0 for r in clean)} of those before any plant")
pct = lambda k, n: f"{k} ({round(100 * k / n)}%)" if n else "none"
print("| Planted defect | Plants | ExactTeX stops | ExactTeX reports | Naive checker | Plants where LaTeX builds | latexmk -Werror |\n|---|---|---|---|---|---|---|")
for cls, label in LABEL.items():
    P = [r for r in rows if r["cls"] == cls and r.get("planted")]; B = [r for r in P if "latexmk" in r]
    naive = "no such check" if cls in ("A5-missing-figure", "A6-invalid-unit") else pct(sum(bool(r.get("naive")) for r in P), len(P))
    print(f"| {label} | {len(P)} | {pct(sum(bool(r.get('xtex_stopped')) for r in P), len(P))} | {pct(sum(bool(r.get('xtex_reported')) for r in P), len(P))} | {naive} | {len(B)} | {pct(sum(bool(r.get('latexmk')) for r in B), len(B))} |")
codes = collections.Counter((r["cls"], r.get("xtex_codes", "")) for r in rows if r.get("planted"))
print("codes ExactTeX gives:", {f"{c[:2]} {k or 'nothing'}": v for (c, k), v in sorted(codes.items())})
print("no plant site:", dict(collections.Counter(r["cls"][:2] for r in rows if r["cls"] not in ("*", "clean") and not r.get("planted"))))

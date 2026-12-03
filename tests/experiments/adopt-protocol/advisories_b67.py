#!/usr/bin/env python3
"""The check's advisories on names and keys, judged by LaTeX's log and .aux with the rule of naive_b67.py, on the
papers of batches six and seven that LaTeX builds without error. Additional, not registered (2026-12-03).

texlab_b67.py compares texlab's diagnostics with the check's errors. An advisory never stops the build, but it is
shown to the author, so a fair comparison also counts the check's diagnostics with its advisories. Inputs: the
registered run (A1-adopt/out/<paper>.json, "advisory_items"; build f34d31d) and LaTeX's run (L1-latex-log/out).

Usage: python3 advisories_b67.py > advisories_b67.out
"""
import collections, importlib.util, json
from pathlib import Path

X = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("nb", X / "adopt-protocol" / "naive_b67.py"); nb = importlib.util.module_from_spec(spec); spec.loader.exec_module(nb)
KIND = {"XT2004": "declared nowhere", "XT2006": "declared nowhere", "XT2003": "key in no bibliography", "XT2005": "key in no bibliography"}
J = collections.Counter(); codes = collections.Counter(); papers = 0
for corpus in ("corpus-6", "corpus-7"):
    C = X / corpus
    for run in sorted((C / "A1-adopt" / "out").glob("*.json")):
        d = json.load(open(run)); pid = d["paper"]; lp = C / "L1-latex-log" / "out" / f"{pid}.json"
        if not lp.exists() or not d.get("main"): continue
        log = json.load(open(lp))
        if not log["pdf"] or log["latex_errors"]: continue
        papers += 1; aux = log["aux_labels"]; undefined = set(log["undefined_references"]) - set(aux)
        stale = nb.stale_biblatex_bbl(C / "papers" / pid, log["main"]); seen = set()
        for a in d.get("advisory_items") or []:
            kind = KIND.get(a["code"])
            if not kind or (a["code"], a["name"]) in seen: continue
            seen.add((a["code"], a["name"])); codes[a["code"]] += 1
            J[(kind, nb.judge(kind, a["name"], log, aux, undefined, stale, []))] += 1
print(f"papers compared (LaTeX builds a PDF without errors): {papers}")
print("advisories, distinct per paper: " + ", ".join(f"{c} {n}" for c, n in sorted(codes.items())))
for kind in ("declared nowhere", "key in no bibliography"):
    print(f"advisories, {kind}: " + ", ".join(f"{v} {J[(kind, v)]}" for v in ("defect", "not a defect", "not judged")))

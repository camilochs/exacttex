#!/usr/bin/env python3
"""X0c: the replay funnel of E6 in one place: diagnostics -> XT1018 -> errors -> author errors, and how the
errors meet the 144 author differences and their DOI-reached subset. Reads E6 out/ only."""
import csv, json, glob, collections
from pathlib import Path
E6 = Path(__file__).resolve().parents[1] / "E6-external-verification/out"
diag = collections.Counter(); errs = []
for p in sorted(E6.glob("*/check-verified.json")):
    t = p.read_text().strip().splitlines()
    if not t: continue
    for d in json.loads(t[-1])["diagnostics"]:
        diag[(d["code"], d["severity"])] += 1
        if d["code"] == "XT1018" and d["severity"] == "error": errs.append((p.parent.name, d["name"], d["message"]))
A = list(csv.DictReader(open(E6 / "author-classes.csv")))
by_doi = lambda a: a["source"] != "crossref-query"          # classify-authors.py: only a DOI-reached row can say the paper is wrong
REAL = ("missing-author", "different-work", "name-differs")  # classify-authors.py candidates
err_keys = collections.Counter((p, k) for p, k, _ in errs)
auth = {(a["paper"], a["key"]): a for a in A}
cand = [a for a in A if a["class"] in REAL and by_doi(a)]
auth_err = [k for k in err_keys if k in auth]
print("diagnostics:", sum(diag.values()), dict(diag))
print("XT1018:", diag[("XT1018","error")] + diag[("XT1018","advisory")], "= errors", diag[("XT1018","error")], "+ advisories", diag[("XT1018","advisory")])
print("author differences:", len(A), "| reached through a DOI:", sum(map(by_doi, A)), "| candidates (DOI-reached, substantive):", len(cand), "in", len({a["paper"] for a in cand}), "papers")
print("errors (distinct entries):", len(err_keys), "| that carry an author difference:", len(auth_err),
      "| of those reached through a DOI:", sum(by_doi(auth[k]) for k in auth_err))
print("candidates the replay stops for:", sum((a["paper"], a["key"]) in err_keys for a in cand), "of", len(cand))
print("author errors the rule attributes to the registry:", sum(auth[k]["class"] not in REAL for k in auth_err), collections.Counter(auth[k]["class"] for k in auth_err if auth[k]["class"] not in REAL))
print("errors with no author difference:", len(err_keys) - len(auth_err))
for k in err_keys:
    if k not in auth: print("   other-field error:", k, [m[:90] for p, n, m in errs if (p, n) == k][0])

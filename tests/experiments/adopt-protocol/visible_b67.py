#!/usr/bin/env python3
"""The defects of batches six and seven by what the reader of the paper sees. Additional, not registered (2026-12-03).

Every error judged a defect (classification/key.csv with the verdicts of classification/reader-a.csv and settled.csv,
as score_batch.py reads them) is put in one of three groups by its check:
  on the page       a key in no bibliography (LaTeX prints [?]), a name declared nowhere (LaTeX prints ??), a word
                    that names another kind of object than the number printed after it;
  at risk           a name declared twice that the paper refers to: the reference prints the number of the last
                    declaration, which may or may not be the one meant;
  not on the page   a name declared twice that the paper never refers to.
A paper refers to a name when some command other than \\label carries it in a braced or bracketed argument, whatever
the command (\\ref, \\eqref, a macro of the paper). The name standing in the text as a word is not a reference: a
label called `key` is not referred to by a sentence that says "the key".

Usage: python3 visible_b67.py > visible_b67.out
"""
import collections, csv, os, re
from pathlib import Path

X = Path(__file__).resolve().parents[1]
nocomment = lambda s: re.sub(r"(?<!\\)%.*", "", s)
RX_BRACED = re.compile(r"\\([A-Za-z@]+)\*?(?:\s*\[[^\]]*\])*\s*\{([^{}]*)\}"); RX_BRACKET = re.compile(r"\\([A-Za-z@]+)\*?\s*\[([^\]]*)\]")


def refers(line, name):
    """Whether a command other than \\label carries the name in an argument on this line."""
    s = nocomment(line)
    return any(m.group(1) != "label" and name in [x.strip() for x in m.group(2).split(",")] for rx in (RX_BRACED, RX_BRACKET) for m in rx.finditer(s))


n = collections.Counter(); papers = collections.defaultdict(set); per_paper = collections.defaultdict(set)
for corpus in ("corpus-6", "corpus-7"):
    C = X / corpus / "classification"
    verdict = {r["item"]: r["verdict"] for r in csv.DictReader(open(C / "reader-a.csv"))}
    if (C / "settled.csv").exists():
        for r in csv.DictReader(open(C / "settled.csv")): verdict[r["item"]] = r.get("verdict") or r.get("settled") or verdict[r["item"]]
    for r in csv.DictReader(open(C / "key.csv")):
        if r.get("severity", "error") != "error" or verdict.get(r["item"]) != "defect": continue
        code, name, pid = r["code"], r["name"], r["paper"]
        if code == "XT1001":
            other = 0
            for root, _, files in os.walk(X / corpus / "papers" / pid):
                for f in files:
                    if not f.endswith((".tex", ".sty", ".cls", ".ltx")): continue
                    for line in open(os.path.join(root, f), errors="ignore"):
                        other += refers(line, name)
            group = "at risk" if other else "not on the page"
        else: group = "on the page"
        n[group] += 1; n[(group, code)] += 1; papers[group].add(pid); papers["any"].add(pid); per_paper[pid].add(group)
print(f"defects among the errors: {sum(v for k, v in n.items() if isinstance(k, str))}, in {len(papers['any'])} papers")
for g in ("on the page", "at risk", "not on the page"):
    print(f"{g}: {n[g]} in {len(papers[g])} papers  " + ", ".join(f"{k[1]} {v}" for k, v in sorted(n.items(), key=str) if isinstance(k, tuple) and k[0] == g))
print(f"papers with a defect on the page or at risk: {len(papers['on the page'] | papers['at risk'])}")
print(f"papers whose only defects are duplicates never referred to: {sum(1 for g in per_paper.values() if g == {'not on the page'})}")

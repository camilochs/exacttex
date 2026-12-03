#!/usr/bin/env python3
"""Four counts on batches six and seven that the registered runs did not print. Additional, not registered
(written 2026-12-03, after both batches were read). Every count is read from files already in the folders.

1. Names declared twice (XT1001, classification/key.csv) whose name the sources write nowhere outside a
   \\label: the duplicate cannot change a printed reference.
2. How authors write references: papers that load cleveref, papers that write an entity word (Figure, Table,
   Section, ...) right before \\ref, and papers that use \\cref or \\Cref, over the files ExactTeX converted.
3. Papers whose bibliography the check reports unavailable (advisory XT2001 in A1-adopt/out).
4. The field of the papers the planted-defect run used (P1-planted/out/rows.jsonl) against the whole batch.

Usage: python3 extra_b67.py > extra_b67.out
"""
import csv, json, os, re
from collections import Counter
from pathlib import Path

X = Path(__file__).resolve().parents[1]
WORDS = r"(?:Figures?|Figs?\.|Tables?|Tabs?\.|Sections?|Secs?\.|Equations?|Eqs?\.|Algorithms?|Algs?\.|Appendix|Appendices)"
nocomment = lambda s: re.sub(r"(?<!\\)%.*", "", s)

dup = Counter(); refs = Counter(); bib = Counter()
for corpus in ("corpus-6", "corpus-7"):
    C = X / corpus
    for r in csv.DictReader(open(C / "classification" / "key.csv")):
        if r["code"] != "XT1001": continue
        other = 0
        for root, _, files in os.walk(C / "papers" / r["paper"]):
            for f in files:
                if not f.endswith((".tex", ".sty", ".cls", ".ltx")): continue
                for line in open(os.path.join(root, f), errors="ignore"):
                    s = re.sub(r"\\label\s*(\[[^\]]*\])?\s*\{[^}]*\}", "", nocomment(line))
                    if re.search(r"(?<![\w:.-])" + re.escape(r["name"]) + r"(?![\w:.-])", s): other += 1
        dup["names"] += 1; dup["never referred to"] += other == 0
    for run in sorted((C / "A1-adopt" / "out").glob("*.json")):
        d = json.load(open(run)); src = C / "papers" / d["paper"]
        text = "\n".join(nocomment((src / f["file"]).read_text(encoding="utf-8", errors="replace"))
                         for f in d.get("files") or [] if (src / f["file"]).exists())
        refs["papers"] += 1
        refs["load cleveref"] += bool(re.search(r"\\usepackage(\[[^\]]*\])?\{[^}]*\bcleveref\b", text))
        refs["write a word before \\ref"] += bool(re.search(WORDS + r"(?: |~+)\\ref\{", text))
        refs["use \\cref or \\Cref"] += bool(re.search(r"\\[cC]ref\{", text))
        refs["both"] += bool(re.search(WORDS + r"(?: |~+)\\ref\{", text)) and bool(re.search(r"\\[cC]ref\{", text))
        bib["papers"] += 1; bib["bibliography unavailable (XT2001)"] += "XT2001" in (d.get("advisories") or {})

man = {r["id"]: r["field"] for r in csv.DictReader(open(X / "corpus-6" / "manifest.csv"))}
used = {json.loads(l)["paper"] for l in open(X / "corpus-6" / "P1-planted" / "out" / "rows.jsonl")}
f_used = Counter(man[p] for p in used if p in man); f_all = Counter(man.values())

print(f"names declared twice (XT1001 items, both batches): {dup['names']}")
print(f"  never referred to outside a \\label: {dup['never referred to']}")
print(f"papers (both batches): {refs['papers']}")
for k in ("load cleveref", "write a word before \\ref", "use \\cref or \\Cref", "both"): print(f"  {k}: {refs[k]}")
print(f"  bibliography unavailable (XT2001): {bib['bibliography unavailable (XT2001)']}")
print(f"planted run, batch six: {len(used)} papers; cs {f_used['cs']} ({100 * f_used['cs'] / len(used):.0f}%)")
print(f"batch six: {len(man)} papers; cs {f_all['cs']} ({100 * f_all['cs'] / len(man):.0f}%)")

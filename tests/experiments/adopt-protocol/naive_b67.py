#!/usr/bin/env python3
"""The naive checker of corpus-200/X4-naive-baseline on batches six and seven, judged by LaTeX alone.

An additional analysis, not registered: it was written on 2026-12-03, after both batches had been read.
It answers one question. On the same 400 papers, how often is an error of the naive checker a defect, and
how often is an error of ExactTeX (build f34d31d, A1-adopt/out) a defect, when the only judge is LaTeX's own
log and auxiliary file? No reader labels are used.

Inputs, per paper: the files ExactTeX converted (A1-adopt/out/<paper>.json, "files"), read from the
published sources (papers/<paper>/), and LaTeX's run on the same paper (L1-latex-log/out/<paper>.json).
Only papers LaTeX builds to a PDF without errors are judged, as in arbiter.py. The rule, for one error:

  declared twice x          a defect when LaTeX's log reports x defined twice; not a defect otherwise
  declared nowhere x        a defect when LaTeX leaves x undefined; not a defect when its .aux defines x
  key in no bibliography k  a defect when LaTeX's log reports k undefined; not a defect otherwise;
                            not judged under a biblatex .bbl of another format version (AMENDMENT-2-6-7.md)
  word or prefix against    a defect when the class the word or prefix names differs from the counter
  the class of x            that numbered x in the .aux; not a defect when it is the same;
                            not judged when x has no anchor in the .aux

Usage: python3 naive_b67.py > naive_b67.out
"""
import importlib.util, json, re, sys
from collections import Counter
from pathlib import Path

X = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("naive", X / "corpus-200" / "X4-naive-baseline" / "naive.py")
naive = importlib.util.module_from_spec(spec); spec.loader.exec_module(naive)
# The class of a counter and the stale-.bbl test, as arbiter.py has them (AMENDMENT-2-6-7.md)
FAMILY_OF = {"figure": "figure", "subfigure": "figure", "table": "table", "subtable": "table", "section": "section", "subsection": "section",
             "subsubsection": "section", "paragraph": "section", "chapter": "section", "part": "section", "appendix": "section",
             "equation": "equation", "algorithm": "algorithm", "algocf": "algorithm", "algocfline": "algorithm", "ALC@unique": "algorithm", "ALG@line": "algorithm",
             "lstlisting": "listing", "lstnumber": "listing", "listing": "listing"}
RX_BBL = re.compile(r"biblatex bbl format version ([0-9.]+)")


def stale_biblatex_bbl(paper_dir, main):
    for bbl in (paper_dir / main).parent.glob("*.bbl"):
        m = RX_BBL.search(bbl.read_text(encoding="latin-1", errors="replace")[:400])
        if m and m.group(1) != "3.3": return True
    return False

FAMILY = lambda c: FAMILY_OF.get(c.rstrip("*"), c.rstrip("*"))   # appendix counts as section, as in the arbiter; hyperref's
                                                                 # anchor of an unnumbered heading is section*.N


def words_and_prefixes(text):
    """(name, class demanded) for every \\ref with an entity word before it, and for every prefixed name."""
    out = []
    for m in naive.RX_TOK.finditer(text):
        if m.group(6) is None: continue
        if m.group(4): out.append(("word", m.group(6), naive.WORDS[m.group(4)]))
        x = m.group(6)
        if ":" in x and naive.PREFIX.get(x.split(":")[0]): out.append(("prefix", x, naive.PREFIX[x.split(":")[0]]))
    return out


def judge(kind, name, log, aux, undefined, stale, demands):
    if kind == "declared twice": return "defect" if name in log["labels_defined_twice"] else "not a defect"
    if kind == "declared nowhere": return "defect" if name in undefined else "not a defect" if name in aux else "not judged"
    if kind == "key in no bibliography":
        if stale: return "not judged"
        return "defect" if name in log["undefined_citations"] else "not a defect"
    anchor = aux.get(name, "")
    if not anchor: return "not judged"
    actual = FAMILY(anchor.split(".")[0]); which = "word" if kind == "prose word against class" else "prefix"
    wanted = {FAMILY(c) for w, x, c in demands if w == which and x == name}
    if not wanted: return "not judged"
    return "defect" if any(c != actual for c in wanted) else "not a defect"


def main():
    total = Counter(); by_kind = Counter(); papers = Counter()
    for corpus in ("corpus-6", "corpus-7"):
        C = X / corpus
        for run in sorted((C / "A1-adopt" / "out").glob("*.json")):
            d = json.load(open(run)); pid = d["paper"]; lp = C / "L1-latex-log" / "out" / f"{pid}.json"
            if not lp.exists() or not d.get("files"): continue
            log = json.load(open(lp))
            if not log["pdf"] or log["latex_errors"]: continue
            papers["compared"] += 1
            src = C / "papers" / pid; files = [f["file"] for f in d["files"]]
            text = "\n".join(naive.nocomment((src / f).read_text(encoding="utf-8", errors="replace")) for f in files if (src / f).exists())
            aux = log["aux_labels"]; undefined = set(log["undefined_references"]) - set(aux)
            stale = stale_biblatex_bbl(src, log["main"]); demands = words_and_prefixes(text)
            errs = naive.check(pid, [f for f in files if (src / f).exists()], src)
            if errs: papers["with an error"] += 1
            for kind, name in errs:
                v = judge(kind, name, log, aux, undefined, stale, demands)
                total[v] += 1; by_kind[(kind, v)] += 1
    print(f"papers compared (LaTeX builds a PDF without errors): {papers['compared']}")
    print(f"papers where the naive checker raises an error: {papers['with an error']}")
    print(f"naive errors: {sum(total.values())}")
    for v in ("defect", "not a defect", "not judged"): print(f"  {v}: {total[v]}")
    for kind in ("declared twice", "declared nowhere", "key in no bibliography", "prefix against class", "prose word against class"):
        print(f"{kind}: " + ", ".join(f"{v} {by_kind[(kind, v)]}" for v in ("defect", "not a defect", "not judged")))


if __name__ == "__main__":
    main()

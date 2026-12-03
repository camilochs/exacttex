#!/usr/bin/env python3
"""The declarations of batches six and seven whose class differs from LaTeX's counter (latex_side_b67.out, part 1),
looked at one by one in the published sources. Additional, not registered (2026-12-03).

For each: the innermost environment around the \\label in the published source, whether that environment numbers
its content (a starred display, or \\[...\\], numbers nothing, so LaTeX's \\label there takes the counter of whatever
was numbered last: an item, a section, a float), and how the papers refer to the name: every `Word \\ref{name}` with
an entity word the check reads, split by whether the word names the class the check gave or the class of LaTeX's
counter. A word that names the check's class is accepted by the check; one that names LaTeX's class is refused by
it (error XT1020), and is a false positive if LaTeX's counter is the one the reader sees.

Usage: python3 class_diff_b67.py > class_diff_b67.out   (reads latex_side_b67.out)
"""
import collections, json, re
from pathlib import Path

X = Path(__file__).resolve().parents[1]
WORDS = {"Figure": "figure", "Figures": "figure", "Fig.": "figure", "Figs.": "figure", "Table": "table", "Tables": "table", "Tab.": "table",
         "Section": "section", "Sections": "section", "Sec.": "section", "Equation": "equation", "Equations": "equation", "Eq.": "equation",
         "Algorithm": "algorithm", "Algorithms": "algorithm", "Alg.": "algorithm", "Appendix": "section", "Appendices": "section"}
FAMILY = {"figure": "figure", "subfigure": "figure", "table": "table", "subtable": "table", "section": "section", "subsection": "section",
          "subsubsection": "section", "paragraph": "section", "chapter": "section", "part": "section", "appendix": "section",
          "equation": "equation", "algorithm": "algorithm", "algocf": "algorithm", "ALC@unique": "algorithm", "ALG@line": "algorithm"}
nocomment = lambda s: re.sub(r"(?<!\\)%.*", "", s)
UNNUMBERED = re.compile(r"\*$")


def where(paper_dir, name):
    """(innermost environment, file) of the first \\label{name} in the paper's sources; \\[ and $$ count as environments."""
    for f in sorted(paper_dir.rglob("*.tex")):
        t = nocomment(f.read_text(encoding="latin-1"))
        m = re.search(r"\\label\s*(?:\[[^\]]*\])?\s*\{" + re.escape(name) + r"\}", t)
        if not m: continue
        stack = []
        for e in re.finditer(r"\\(begin|end)\{([^{}]+)\}|\\\[|\\\]", t[:m.start()]):
            if e.group(0) == "\\[": stack.append("\\[")
            elif e.group(0) == "\\]":
                if "\\[" in stack: del stack[len(stack) - 1 - stack[::-1].index("\\["):]
            elif e.group(1) == "begin": stack.append(e.group(2))
            elif e.group(2) in stack: del stack[len(stack) - 1 - stack[::-1].index(e.group(2)):]
        inner = next((s for s in reversed(stack) if s != "document"), "(top level)")
        return inner, f.name
    return "(label not found as written)", ""


rows = []
for line in (X / "adopt-protocol" / "latex_side_b67.out").read_text().split("\n"):
    m = re.match(r"\s+differ: \('([0-9.]+)', '(.*)', '([a-z]+)', '([^']*)'\)", line)
    if m: rows.append(m.groups())
kinds = collections.Counter(); words = collections.Counter(); per = collections.defaultdict(list); cross = collections.Counter(); named = []; stale = {}; n_stale = 0
for pid, name, cls, anchor in rows:
    corpus = "corpus-6" if (X / "corpus-6" / "papers" / pid).exists() else "corpus-7"; P = X / corpus / "papers" / pid
    env, _ = where(P, name); counter = anchor.split(".")[0].rstrip("*"); latex = FAMILY.get(counter, counter)
    mine = "section" if cls == "appendix" else cls
    # A paper whose .aux gives no anchor to any section or equation (its class writes anchors for floats only):
    # there the anchor beside a heading or an equation is that of the last float, and says nothing of the label.
    L = json.load(open(X / corpus / "L1-latex-log" / "out" / f"{pid}.json"))
    floats_only = not any(v.split(".")[0].rstrip("*") in ("section", "subsection", "subsubsection", "equation", "appendix", "chapter") for v in L["aux_labels"].values())
    stale[pid] = floats_only; n_stale += floats_only
    if env in ("\\[",) or UNNUMBERED.search(env): kind = "the label sits in an unnumbered display; LaTeX gives it the counter numbered last"
    elif env in ("equation", "align", "gather", "multline", "eqnarray", "flalign", "alignat", "subequations", "split", "aligned", "gathered", "cases", "array"):
        kind = "the label sits in a numbered display, and the anchor in the .aux is of another object"
    elif env in ("figure", "table", "figure*", "table*", "wrapfigure", "sidewaystable", "sidewaysfigure", "algorithm", "algorithm2e", "subfigure", "subtable", "minipage", "center", "tabular"):
        kind = "the label sits in a float, away from the caption that numbers it"
    elif env in ("enumerate", "itemize", "description"): kind = "the label sits in a list item"
    else: kind = f"other ({env})"
    kinds[kind] += 1; per[kind].append((pid, name, cls, anchor, env))
    text = "\n".join(nocomment(f.read_text(encoding="latin-1")) for f in P.rglob("*.tex"))
    ws = {WORDS[w] for w in re.findall(r"(?<![A-Za-z])(" + "|".join(re.escape(w) for w in sorted(WORDS, key=len, reverse=True)) + r")(?: ?|~+)\\ref\{" + re.escape(name) + r"\}", text)}
    short = kind.split(";")[0].split(",")[0]
    if not ws: words["never referred to after an entity word"] += 1
    else:
        if mine in ws: words["a word names the class the check gave (accepted)"] += 1; cross[("accepted", short)] += 1; named.append(("accepted", pid, name, cls, anchor, short))
        if latex in ws and latex != mine: words["a word names the class of LaTeX's counter (the check refuses: XT1020)"] += 1; named.append(("refused", pid, name, cls, anchor, short))
        if ws - {mine, latex}: words["a word names neither"] += 1
print(f"declarations whose class differs from LaTeX's counter: {len(rows)}, in {len({r[0] for r in rows})} papers")
for k, v in kinds.most_common():
    print(f"{v:4d}  {k}")
    c = collections.Counter(p for p, *_ in per[k])
    print("        papers: " + ", ".join(f"{p} ({n})" for p, n in c.most_common(6)) + (" ..." if len(c) > 6 else ""))
print("how the papers refer to these names:")
for k, v in words.most_common(): print(f"{v:4d}  {k}")
print(f"in papers whose .aux gives no anchor to any section or equation: {n_stale}, in {sum(stale.values())} papers")
acc = [n for n in named if n[0] == "accepted"]
print(f"accepted words on such papers: {sum(stale[n[1]] for n in acc)}")
print(f"accepted words on the other papers: {sum(not stale[n[1]] for n in acc)}")
print("the accepted ones, by where the label sits:")
for (w, k), v in cross.most_common(): print(f"{v:4d}  {k}")
for n in named: print("   ", n)

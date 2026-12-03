#!/usr/bin/env python3
"""X4: the check written the simple way, with regular expressions, as a baseline for ExactTeX.

Regular expressions over the same files ExactTeX checks (the root and its root-level imports, the
434 files E2 converted), comments stripped, nothing else modelled:
  labels  \\label{x}; class = innermost open float/math environment, else Section (Appendix after \\appendix)
  uses    \\ref{x}, the entity word right before it (the compiler's own vocabulary)
  keys    \\cite-family keys against @entry{key, in .bib files, \\bibitem{key} and .bbl files
  checks  declared twice | referenced but declared nowhere | key in no bibliography |
          prefix against class | prose word against class   (the same five as the compiler)
Also counts, in the 647 unannotated files, the byte sequences ExactTeX reserves, which is all a
naive transport would have to leave alone. Prints a summary; writes out/naive-errors.csv."""
import csv, json, re
from collections import Counter
from pathlib import Path

C = Path(__file__).resolve().parents[1]; OUT = Path(__file__).resolve().parent / "out"; OUT.mkdir(exist_ok=True)
nocomment = lambda s: re.sub(r"(?<!\\)%.*", "", s)
CLASS_OF_ENV = {**{e: "figure" for e in ("figure", "figure*", "subfigure", "wrapfigure", "sidewaysfigure")},
                **{e: "table" for e in ("table", "table*", "sidewaystable", "longtable")},
                **{e: "equation" for e in ("equation", "equation*", "align", "align*", "gather", "multline", "eqnarray", "subequations", "flalign")},
                **{e: "algorithm" for e in ("algorithm", "algorithm*")}}
PREFIX = {"fig": "figure", "tab": "table", "sec": "section", "subsec": "section", "ch": "section", "app": "appendix", "alg": "algorithm", "eq": "equation"}
WORDS = {"Figure": "figure", "Figures": "figure", "Fig.": "figure", "Figs.": "figure", "Table": "table", "Tables": "table", "Tab.": "table",
         "Section": "section", "Sections": "section", "Sec.": "section", "Equation": "equation", "Equations": "equation", "Eq.": "equation",
         "Algorithm": "algorithm", "Algorithms": "algorithm", "Alg.": "algorithm", "Appendix": "appendix", "Appendices": "appendix"}
RX_TOK = re.compile(r"\\(begin|end)\{([^{}]+)\}|\\label\{([^{}]+)\}|\\appendix\b|(?:(?<![A-Za-z])(" + "|".join(re.escape(w) for w in sorted(WORDS, key=len, reverse=True)) + r")( ?|~+))?\\ref\{([^{}]+)\}")
RX_CITE = re.compile(r"\\(?:cite|citep|citet|textcite|parencite)\*?(?:\[[^\]]*\])*\{([^{}]*)\}")
RX_RESERVED = re.compile(r"@(?:id|import|ref|cref|Cref|autoref|pageref|cite|citep|citet|textcite|parencite|add|del|sub|note)\(|\\(?:figure|table)\(")

def bibitems(t):
    """Keys of \\bibitem[opt]{key}, the optional argument skipped by bracket depth (revtex nests braces and brackets in it)."""
    out = set()
    for m in re.finditer(r"\\bibitem\s*", t):
        i = m.end()
        if i < len(t) and t[i] == "[":
            d = 0
            while i < len(t):
                d += {"[": 1, "]": -1}.get(t[i], 0); i += 1
                if d == 0: break
        k = re.match(r"\s*\{([^{}]+)\}", t[i:])
        if k: out.add(k.group(1).strip())
    return out

def check(pid, files, src):
    text = "\n".join(nocomment((src / f).read_text(encoding="utf-8", errors="replace")) for f in files)
    labels, uses, stack, appendix = {}, [], [], False
    for m in RX_TOK.finditer(text):
        if m.group(1) == "begin": stack.append(m.group(2))
        elif m.group(1) == "end":
            if m.group(2) in stack: del stack[len(stack) - 1 - stack[::-1].index(m.group(2)):]
        elif m.group(3) is not None:
            cls = next((CLASS_OF_ENV[e] for e in reversed(stack) if e in CLASS_OF_ENV), "appendix" if appendix else "section")
            labels.setdefault(m.group(3), []).append(cls)
        elif m.group(0) == "\\appendix": appendix = True
        else: uses.append((m.group(4), m.group(6)))
    keys = set()
    for b in list(src.rglob("*.bib")) + list(src.rglob("*.bbl")):
        t = b.read_text(encoding="utf-8", errors="replace")
        keys |= set(re.findall(r"@\w+\s*[{(]\s*([^,\s]+)\s*,", t)) | bibitems(t) | set(re.findall(r"\\entry\{([^{}]+)\}", t))
    keys |= bibitems(text)
    errs = [("declared twice", x) for x, cs in labels.items() if len(cs) > 1]
    for word, x in uses:
        if x not in labels: errs.append(("declared nowhere", x)); continue
        cls = labels[x][0]; pre = PREFIX.get(x.split(":")[0]) if ":" in x else None
        if pre and pre != cls: errs.append(("prefix against class", x))
        if word and WORDS[word] != cls: errs.append(("prose word against class", x))
    for m in RX_CITE.finditer(text):
        for k in (k.strip() for k in m.group(1).split(",")):
            if k and k not in keys: errs.append(("key in no bibliography", k))
    return sorted(set(errs))

def main():
    rows, reserved, nfiles = [], Counter(), 0
    for r in csv.DictReader(open(C / "manifest.csv")):
        pid = r["id"]; src = C / "papers" / pid
        for f in src.rglob("*.tex"):
            nfiles += 1; reserved[pid] += len(RX_RESERVED.findall(f.read_text(encoding="utf-8", errors="replace")))
        e2 = json.load(open(C / "E2-annotation-cost/out" / f"{pid}.json"))
        for kind, name in check(pid, [x["file"] for x in e2["files"]], src): rows.append(dict(paper=pid, kind=kind, name=name))
    with open(OUT / "naive-errors.csv", "w", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=["paper", "kind", "name"]); w.writeheader(); w.writerows(rows)
    print(f"transport: {sum(reserved.values())} reserved sequences in {nfiles} unannotated files ({sum(1 for v in reserved.values() if v)} papers)")
    print(f"naive check: {len(rows)} errors in {len({r['paper'] for r in rows})} papers")
    for k, n in Counter(r["kind"] for r in rows).most_common(): print(f"  {k:26s} {n}")


if __name__ == "__main__":
    main()

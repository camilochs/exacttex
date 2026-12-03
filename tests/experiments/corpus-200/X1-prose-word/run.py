#!/usr/bin/env python3
"""X1: the prose-word defect planted in plain LaTeX, measured against every tool E3 measures.

One twin per paper of the E3 subsample. The plant takes a reference written `Word~\\ref{x}` (or
`Word \\ref{x}`, `Word\\ref{x}`), where Word is one of the compiler's entity words, and replaces Word
by a word naming another class, identically in the ExactTeX twin (`Word~@ref(x)`) and in the LaTeX
source. Unlike E3's A4 plant, nothing is written in a construct only ExactTeX parses: every tool
reads the same LaTeX, so a tool that stays silent read the defect and missed it.

Reuses E3's runner (tools, baselines, detection rule) and only adds the plant.
Usage: XTEX=<abs path> python3 run.py [paper-id ...]   (default: E3's subsample)
Writes X1-prose-word/out/results.csv and out/<paper>/ logs; work/ is removed per paper."""
import csv, importlib.util, os, re, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
E3 = HERE.parent / "E3-spike-in"
spec = importlib.util.spec_from_file_location("e3", E3 / "run.py"); e3 = importlib.util.module_from_spec(spec); spec.loader.exec_module(e3)
e3.OUT = HERE / "out"; e3.WORK = HERE / "work"
CLS = "A7-wrong-word"

# A word naming another class, same grammatical form (singular/plural, full/abbreviated).
SWAP = {"Figure": "Table", "Figures": "Tables", "Fig.": "Tab.", "Figs.": "Tabs.",
        "Table": "Figure", "Tables": "Figures", "Tab.": "Fig.",
        "Section": "Figure", "Sections": "Figures", "Sec.": "Fig.",
        "Equation": "Figure", "Equations": "Figures", "Eq.": "Fig.",
        "Algorithm": "Table", "Algorithms": "Tables", "Alg.": "Tab.",
        "Appendix": "Figure", "Appendices": "Figures"}
WORDS = sorted(SWAP, key=len, reverse=True)
IDENT = r"[A-Za-z][A-Za-z0-9_:.-]*"
RX_X = re.compile(r"(?<![A-Za-z])(" + "|".join(re.escape(w) for w in WORDS) + r")( ?|~+)@ref\((" + IDENT + r")\)")

def plant_word(xroot_dir, xroot, troot_dir, troot, converted):
    files = [xroot] + [f for f in converted if f != xroot]
    for xf in files:
        tf = xf[:-5] + ".tex"
        xl = e3.read(xroot_dir / xf).split("\n"); tl = e3.read(troot_dir / tf).split("\n")
        if len(xl) != len(tl): return None, [], f"line count differs between twin and original for {xf}"
        for i, line in enumerate(xl):
            for m in RX_X.finditer(line):
                word, sep, ident = m.groups()
                tex_use = f"{word}{sep}\\ref{{{ident}}}"
                if tex_use not in tl[i]: continue
                new = SWAP[word]
                xl[i] = line[:m.start()] + f"{new}{sep}@ref({ident})" + line[m.end():]
                tl[i] = tl[i].replace(tex_use, f"{new}{sep}\\ref{{{ident}}}", 1)
                e3.write(xroot_dir / xf, "\n".join(xl)); e3.write(troot_dir / tf, "\n".join(tl))
                return ident, [(xf, i + 1)], f"{word}->{new}"
    return None, [], "no plant site"

_plant = e3.plant
def plant(cls, *a):
    return plant_word(*a) if cls == CLS else _plant(cls, *a)
e3.plant = plant

if __name__ == "__main__":
    ids = [a for a in sys.argv[1:] if not a.startswith("--")] or [r["id"] for r in csv.DictReader(open(E3 / "subsample.csv"))]
    sys.argv = [sys.argv[0], f"--classes={CLS}"] + ids
    e3.main()

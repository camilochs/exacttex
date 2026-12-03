#!/usr/bin/env python3
"""For every undeclared-name report the two readers labelled: is the name written elsewhere in the paper?

Usage: written_elsewhere.py

Reads the labels through score.py (every packet of the five batches) and searches each paper's .tex
files, comments stripped, for the name as a whole word outside the arguments of reference and citation
commands. This is the text-search version of the rule the compiler implements for XT1003 (issue #265 of
the compiler); it is the measurement the rule was chosen on, kept so that the figures can be redone."""
import collections, contextlib, glob, importlib.util, io, re, sys
from pathlib import Path

H = Path(__file__).resolve().parent.parent
sys.argv = ["score.py", "none"]
spec = importlib.util.spec_from_file_location("score", H / "adopt-protocol" / "score.py"); score = importlib.util.module_from_spec(spec)
with contextlib.redirect_stdout(io.StringIO()): spec.loader.exec_module(score)
NAME = r"A-Za-z0-9:_.\-"

def in_a_reference(text, at):
    depth = {"}": 0, "]": 0}
    for i in range(at - 1, max(-1, at - 400), -1):
        ch = text[i]
        if ch in "}]": depth[ch] += 1
        elif ch == "{" and depth["}"]: depth["}"] -= 1
        elif ch == "[" and depth["]"]: depth["]"] -= 1
        elif ch in "{[":
            m = re.search(r"\\([A-Za-z]+)\*?\s*(?:\[[^\]]*\]\s*|\{[^{}]*\}\s*)*$", text[:i])
            return bool(m) and (m.group(1).lower().endswith("ref") or "cite" in m.group(1).lower())
    return False

def written_elsewhere(corpus, paper, name):
    rx = re.compile(rf"(?<![{NAME}]){re.escape(name)}(?![{NAME}])")
    for f in glob.glob(str(H / corpus / "papers" / paper / "**" / "*.tex"), recursive=True):
        text = re.sub(r"(?<!\\)%.*", "", open(f, encoding="latin-1").read())
        if any(not in_a_reference(text, m.start()) for m in rx.finditer(text)): return True
    return False

count = collections.Counter(); rest = []
for (corpus, paper, code, name), label in sorted(score.L.items()):
    if code != "XT1003": continue
    there = written_elsewhere(corpus, paper, name); count[(label, "written elsewhere" if there else "written nowhere else")] += 1
    if (label == "defect") == there: rest.append((corpus, paper, name, label))
print("labelled undeclared-name reports:", sum(count.values()))
for k, v in sorted(count.items()): print(f"  {v:4d}  {k[0]:13s} {k[1]}")
for r in rest: print("  against the rule:", *r)

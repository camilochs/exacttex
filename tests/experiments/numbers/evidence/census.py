#!/usr/bin/env python3
"""Counts, in the .tex files of a corpus, the byte sequences the language reserves and
the nearest shapes it does not. Read-only: it opens the corpus files and writes nothing
there. Raw bytes are counted wherever they stand (comments and verbatim included), so a
count here is an upper bound on what the scanner could meet in live text.

Usage: python3 -I census.py <corpus-dir-with-manifest.csv-and-papers/>
"""
import csv
import re
import sys
from pathlib import Path

corpus = Path(sys.argv[1])
AT = ["id", "import", "add", "del", "sub", "note", "ref", "cref", "Cref", "autoref", "pageref",
      "cite", "citep", "citet", "textcite", "parencite"]
SHAPES = {f"@{k}(": re.compile(rb"@" + k.encode() + rb"\(") for k in AT}
SHAPES["\\figure("] = re.compile(rb"\\figure\(")
SHAPES["\\table("] = re.compile(rb"\\table\(")
SHAPES["latex {  (reserved: no letter, digit or backslash before)"] = re.compile(rb"(?<![A-Za-z0-9\\])latex[ \t\r\n]*\{")
NEAR = {
    "@{": re.compile(rb"@\{"),
    "@ followed by a letter": re.compile(rb"@[A-Za-z]"),
    "@ + letters + (  (any word)": re.compile(rb"@[A-Za-z]+\("),
    "\\figure not followed by (": re.compile(rb"\\figure(?![A-Za-z(])"),
    "\\table not followed by (": re.compile(rb"\\table(?![A-Za-z(])"),
    "latex + space + {  after a letter, digit or backslash": re.compile(rb"(?<=[A-Za-z0-9\\])latex[ \t\r\n]*\{"),
    "the word latex, any case": re.compile(rb"(?i)latex"),
}
papers = [r["id"] for r in csv.DictReader(open(corpus / "manifest.csv"))]
files = []
for pid in papers:
    root = corpus / "papers" / pid
    files += sorted(p for p in root.rglob("*.tex") if p.is_file())
total = sum(p.stat().st_size for p in files)
print(f"corpus: {corpus.name}  papers: {len(papers)}  .tex files: {len(files)}  bytes: {total}")
for title, table in (("reserved sequences", SHAPES), ("near shapes, not reserved", NEAR)):
    print(f"\n{title}: occurrences / files holding one")
    grand = 0
    held = set()
    for name, pattern in table.items():
        n = 0
        in_files = 0
        for path in files:
            hits = len(pattern.findall(path.read_bytes()))
            n += hits
            if hits:
                in_files += 1
                held.add(path)
        grand += n
        print(f"  {name:62s} {n:7d} / {in_files}")
    if table is SHAPES:
        print(f"  {'all reserved sequences':62s} {grand:7d} / {len(held)}")
        for path in sorted(held):
            print(f"    in {path.relative_to(corpus)}")

#!/usr/bin/env python3
"""X6 figures, drawn from the result files and from nothing else.

fig-recall.tex   recall per planted class, ExactTeX against the naive checker (out/results.csv)
fig-alarms.tex   what each tool raises on the 200 unplanted papers, split real / ramp / false
                 (E2 out-<build> relabelled by X3's readers; X4 naive-errors.csv with X3's sample)
Standalone TikZ in the paper's palette; compiled with tectonic by the caller."""
import csv, json, os, collections
from pathlib import Path

H = Path(__file__).resolve().parent; C = H.parent
BUILD = os.environ.get("BUILD", "c69bd22")
NAVY, VIOLET, SOFT, INK, RED, RULE = "082768", "5A23EE", "C9C4F5", "4A5068", "B3261E", "D9DAE3"
HEAD = r"""\documentclass[border=6pt]{standalone}
\usepackage[T1]{fontenc}\usepackage{helvet}\renewcommand{\familydefault}{\sfdefault}
\usepackage{tikz}
\definecolor{navy}{HTML}{%s}\definecolor{violet}{HTML}{%s}\definecolor{soft}{HTML}{%s}
\definecolor{ink}{HTML}{%s}\definecolor{alarm}{HTML}{%s}\definecolor{rule}{HTML}{%s}
\begin{document}
\begin{tikzpicture}[x=1pt,y=1pt,font=\footnotesize,text=ink]
""" % (NAVY, VIOLET, SOFT, INK, RED, RULE)
TAIL = "\\end{tikzpicture}\n\\end{document}\n"

# ---------- figure 1: recall on planted defects
R = [r for r in csv.DictReader(open(H / "out/results.csv")) if r["planted"]]
ROWS = [("A1-broken-ref", "Reference to nothing"), ("A2-missing-cite", "Citation key in no bibliography"),
        ("A3-duplicate-id", "Identifier declared twice"), ("A4-wrong-class", "Name against its object (prefix)"),
        ("A7-wrong-word", "Name against its object (prose word)"), ("A5-missing-figure", "Figure file missing"),
        ("A6-invalid-unit", "Length with an invalid unit")]
W = 230.0; t = HEAD; y = 0
t += "\\node[anchor=west,font=\\footnotesize\\bfseries,text=navy] at (0,%d) {Planted defects that stop the build};\n" % (y + 22)
t += "\\fill[violet] (%d,%d) rectangle +(9,7); \\node[anchor=west] at (%d,%d) {ExactTeX};\n" % (250, y + 19, 262, y + 22)
t += "\\fill[soft] (%d,%d) rectangle +(9,7); \\node[anchor=west] at (%d,%d) {naive checker};\n" % (312, y + 19, 324, y + 22)
for cls, label in ROWS:
    P = [r for r in R if r["cls"] == cls]; n = len(P)
    x = sum(r["xtex"] == "True" for r in P); v = sum(r["naive"] == "True" for r in P)
    y -= 34
    t += "\\node[anchor=east] at (-8,%d) {%s};\n\\node[anchor=east,text=ink!70,font=\\scriptsize] at (-8,%d) {%d planted};\n" % (y + 12, label, y + 2, n)
    t += "\\fill[rule] (0,%d) rectangle (%.1f,%d); \\fill[rule] (0,%d) rectangle (%.1f,%d);\n" % (y + 9, W, y + 17, y - 1, W, y + 7)
    t += "\\fill[violet] (0,%d) rectangle (%.1f,%d); \\node[anchor=west] at (%.1f,%d) {%d\\%%};\n" % (y + 9, W * x / n, y + 17, W + 3, y + 13, round(100 * x / n))
    if cls in ("A5-missing-figure", "A6-invalid-unit"):
        t += "\\node[anchor=west,text=ink!70] at (%.1f,%d) {no such check};\n" % (W + 3, y + 3)
    else:
        t += "\\fill[soft] (0,%d) rectangle (%.1f,%d); \\node[anchor=west] at (%.1f,%d) {%d\\%%};\n" % (y - 1, W * v / n, y + 7, W + 3, y + 3, round(100 * v / n))
(H / "fig-recall.tex").write_text(t + TAIL)

# ---------- figure 2: what each tool raises on the unplanted papers
CHECK = {"XT1001": "declared twice", "XT1003": "declared nowhere", "XT1005": "key in no bibliography", "XT1004": "prefix against class", "XT1020": "prose word against class"}
key = list(csv.DictReader(open(C / "X3-second-reading/key.csv")))
rd = [{int(r["item"]): r["verdict"].strip().lower() for r in csv.DictReader(open(C / f"X3-second-reading/reader-{n}.csv"))} for n in "ab"]
SETTLED = {80: "defect", 129: "not a defect"}                     # X3-second-reading/adjudicate.py
V = lambda i: SETTLED.get(i) or (rd[0][i] if rd[0][i] == rd[1][i] else "split")
item = {(k["paper"], k["check"], k["name"]): int(k["item"]) for k in key if k["origin"] == "exacttex"}
real = ramp = false = 0; seen = set()
for p in sorted((C / f"E2-annotation-cost/out-{BUILD}").glob("*.json")):
    if p.name.endswith(".check.json"): continue
    pid = p.name[:-5]; d = json.load(open(p)); leaks = " ".join(json.dumps(l) for l in d.get("leaks", []))
    for r in d.get("defects", []):
        k = (pid, CHECK[r["code"]], r["name"])
        if k in seen: continue
        seen.add(k)
        if V(item[k]) == "defect": real += 1
        elif r["code"] == "XT1003" and f"@id({r['name']})" in leaks: ramp += 1
        else: false += 1
N = [(r["paper"], r["kind"], r["name"]) for r in csv.DictReader(open(C / "X4-naive-baseline/out/naive-errors.csv"))]
xreal = {k for k in seen if V(item[k]) == "defect"}
tot = collections.Counter(k for _, k, _ in N); shared = collections.Counter(n[1] for n in N if n in xreal)
samp = collections.Counter(); sdef = collections.Counter()
for k in key:
    if k["origin"] == "naive": samp[k["check"]] += 1; sdef[k["check"]] += V(int(k["item"])) == "defect"
nreal = round(sum(shared[c] + (tot[c] - shared[c]) * sdef[c] / samp[c] for c in tot)); nfalse = len(N) - nreal
print(f"ExactTeX {BUILD}: {len(seen)} names = {real} real + {ramp} ramp + {false} false | naive: {len(N)} = about {nreal} real + {nfalse} false")
S = 0.85; t = HEAD
t += "\\node[anchor=west,font=\\footnotesize\\bfseries,text=navy] at (0,58) {Errors raised on 200 published papers};\n"
def bar(y, label, parts):
    global t
    x = 0.0
    t += "\\node[anchor=east] at (-8,%d) {%s};\n" % (y + 6, label)
    for n, colour, text in parts:
        t += "\\fill[%s] (%.1f,%d) rectangle (%.1f,%d);\n" % (colour, x, y, x + n * S, y + 13); x += n * S
    t += "\\node[anchor=west] at (%.1f,%d) {%s};\n" % (x + 4, y + 6, ", ".join(text for _, _, text in parts if text))
bar(30, "ExactTeX", [(real, "violet", f"{real} real"), (ramp, "soft", f"{ramp} from a misplaced annotation, named as such"), (false, "alarm", f"{false} false")])
bar(6, "Naive checker", [(nreal, "violet", f"about {nreal} real"), (nfalse, "alarm", f"about {nfalse} false")])
t += "\\fill[violet] (0,-16) rectangle +(9,7); \\node[anchor=west] at (12,-13) {a defect of the published paper};\n"
t += "\\fill[soft] (160,-16) rectangle +(9,7); \\node[anchor=west] at (172,-13) {an annotation written where none is read};\n"
t += "\\fill[alarm] (370,-16) rectangle +(9,7); \\node[anchor=west] at (382,-13) {a false alarm};\n"
(H / "fig-alarms.tex").write_text(t + TAIL)

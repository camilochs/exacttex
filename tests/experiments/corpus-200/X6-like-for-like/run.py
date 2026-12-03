#!/usr/bin/env python3
"""X6: ExactTeX and the naive checker of X4 on the same planted defects.

Eighty papers (E3's subsample), seven classes: the six of E3 (its own `plant`) and the prose word of
X1. Each plant goes into a fresh copy of the paper, in the annotated twin and in the LaTeX source
alike. A tool is credited when it raises an error that names the planted identifier (or, for
ExactTeX, sits on the planted line) and that it did not raise on the clean paper. This is E3's rule.

ExactTeX reads the annotated twin made by the E2 ramp with the same build (E2 out-<build>/work-<build>).
The naive checker reads the LaTeX source. Neither sees the other's output.
Usage: BUILD=c69bd22 python3 run.py [paper-id ...]. Writes out/results.csv."""
import csv, importlib.util, json, os, re, shutil, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent; C = HERE.parent
BUILD = os.environ.get("BUILD", "c69bd22")
os.environ["XTEX"] = str(C / "bin" / f"xtex-{BUILD}")

def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path); m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m); return m
x1 = load("x1", C / "X1-prose-word" / "run.py")          # brings E3's runner as x1.e3 and the prose-word plant
e3 = x1.e3
naive = load("naive", C / "X4-naive-baseline" / "naive.py")
E2OUT = C / "E2-annotation-cost" / f"out-{BUILD}"; E2WORK = C / "E2-annotation-cost" / f"work-{BUILD}"
WORK = HERE / "work"; OUT = HERE / "out"
CLASSES = e3.CLASSES + [x1.CLS]
def process(pid):
    e2 = json.load(open(E2OUT / f"{pid}.json"))
    if e2.get("failed") or e2.get("check_exit") != 0: return [dict(paper=pid, cls="*", skip="E2 twin unavailable or not clean")]
    xroot = e2["main"][:-4] + ".xtex"; troot = e2["main"]
    files = [f["file"] for f in e2["files"]]; converted = [f[:-4] + ".xtex" for f in files]
    pw = WORK / pid
    if pw.exists(): shutil.rmtree(pw)
    xb = pw / "base-xtex"; shutil.copytree(E2WORK / pid, xb, ignore=shutil.ignore_patterns("build"))
    tb = pw / "base-tex"; shutil.copytree(C / "papers" / pid, tb)   # whole, as E3 does: two plants need the paper's images
    _, xset0, _ = e3.xtex_diags(xb, xroot)
    n0 = set(naive.check(pid, files, tb))
    rows = []
    for cls in CLASSES:
        xd = pw / cls / "xtex"; td = pw / cls / "tex"
        shutil.copytree(xb, xd); shutil.copytree(tb, td)
        name, sites, note = e3.plant(cls, xd, xroot, td, troot, converted)
        ins = re.search(r"\|insert:([^:]+):(\d+)", note or ""); note = re.sub(r"\|insert:[^:]+:\d+", "", note or "")
        row = dict(paper=pid, cls=cls, planted=name or "", sites=";".join(f"{f}:{l}" for f, l in sites), note=note[:120], skip="" if name else note)
        if name:
            base = xset0
            if ins:   # the plant inserted a line: every later baseline diagnostic moves down one
                f0, l0 = ins.group(1), int(ins.group(2)); base = {(a, b, c, d + 1 if (c == f0 and d >= l0) else d) for a, b, c, d in xset0}
            _, xset, xerr = e3.xtex_diags(xd, xroot); new = xset - base; site = set(sites)
            hit = [d for d in new if d[1] == name or (d[2], d[3]) in site]
            nn = set(naive.check(pid, files, td)) - n0
            nhit = [k for k, n in nn if n == name]
            row.update(xtex=bool(hit), xtex_codes=";".join(sorted({d[0] for d in hit})), xtex_new=len(new),
                       naive=bool(nhit), naive_kinds=";".join(sorted(nhit)), naive_new=len(nn))
        rows.append(row)
        shutil.rmtree(pw / cls, ignore_errors=True)   # the runner's own copies, as E3 removes its own
    shutil.rmtree(pw, ignore_errors=True)
    print(pid, " ".join(f"{r['cls'][:2]}:{'X' if r.get('xtex') else '-'}{'N' if r.get('naive') else '-'}" if r["planted"] else f"{r['cls'][:2]}:skip" for r in rows), flush=True)
    return rows

if __name__ == "__main__":
    (Path.home() / ".trash-claude").mkdir(exist_ok=True); OUT.mkdir(exist_ok=True); WORK.mkdir(exist_ok=True)
    ids = sys.argv[1:] or [r["id"] for r in csv.DictReader(open(C / "E3-spike-in" / "subsample.csv"))]
    rows = [r for pid in ids for r in process(pid)]
    keys = ["paper", "cls", "planted", "sites", "note", "skip", "xtex", "xtex_codes", "xtex_new", "naive", "naive_kinds", "naive_new"]
    with open(OUT / "results.csv", "w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=keys); w.writeheader(); w.writerows(rows)
    print("rows:", len(rows))

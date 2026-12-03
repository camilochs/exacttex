#!/usr/bin/env python3
"""X8: `latexmk -Werror` on the planted defects of X6, and on the clean papers.

Eighty papers (E3's subsample) and the seven classes of X6, planted by the same functions into the same
twins (E2 of build c69bd22), so a row here joins a row of X6's results by paper, class and planted name.
latexmk builds the LaTeX source with pdflatex, as `latexmk -pdf -Werror -f -interaction=nonstopmode`:
`-f` keeps it going through every pass when the published source itself carries a LaTeX error, which
many do. A paper whose clean source does not build here to a PDF is left out and counted: the
comparison is over the papers latexmk can read at all.

Credit. latexmk is credited with a plant when it exits non-zero and its log holds a message that the
clean paper's log does not hold: for the classes with a name, an undefined reference or citation, a
multiply defined label or a LaTeX error that names the planted identifier; for a missing figure and an
invalid unit, any new LaTeX error. This is the generous reading of the tool.

Usage: run.py [paper-id ...]. Writes out/rows.jsonl as papers finish and out/results.csv at the end."""
import csv, importlib.util, json, multiprocessing, os, re, shutil, sys, time
from pathlib import Path

HERE = Path(__file__).resolve().parent; C = HERE.parent
BUILD = "c69bd22"                                   # the twins X6 planted into
os.environ["XTEX"] = str(C / "bin" / f"xtex-{BUILD}")
os.environ["max_print_line"] = "10000"              # one warning per log line: names are not wrapped
TIMEOUT = 240

def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path); m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m); return m
x1 = load("x1", C / "X1-prose-word" / "run.py"); e3 = x1.e3
E2OUT = C / "E2-annotation-cost" / f"out-{BUILD}"; E2WORK = C / "E2-annotation-cost" / f"work-{BUILD}"
WORK = HERE / "work"; OUT = HERE / "out"
CLASSES = e3.CLASSES + [x1.CLS]
NAMELESS = ("A5-missing-figure", "A6-invalid-unit")
RX = [("undefined reference", re.compile(r"Reference `([^']+)' on page")),
      ("undefined citation", re.compile(r"Citation [`']([^']+)' (?:on page|undefined)")),
      ("undefined citation", re.compile(r"entry could not be found in the database:\s*(\S+)")),
      ("duplicate label", re.compile(r"Label `([^']+)' multiply defined"))]
RX_ERROR = re.compile(r"^! (.*)$", re.M)

def latexmk(directory, root):
    """(exit code, seconds, messages of the log, whether a PDF was written)."""
    code, _out, secs = e3.sh(["latexmk", "-pdf", "-Werror", "-f", "-interaction=nonstopmode", root], directory, TIMEOUT)
    stem = Path(root).stem
    log = directory / f"{stem}.log"
    text = log.read_text(encoding="latin-1") if log.exists() else ""
    found = {(kind, m.group(1)) for kind, rx in RX for m in rx.finditer(text)}
    found |= {("latex error", m.group(1).strip()) for m in RX_ERROR.finditer(text)}
    return code, secs, found, (directory / f"{stem}.pdf").exists()

def process(pid):
    e2 = json.load(open(E2OUT / f"{pid}.json"))
    if e2.get("failed") or e2.get("check_exit") != 0: return [dict(paper=pid, cls="*", skip="E2 twin unavailable or not clean")]
    xroot = e2["main"][:-4] + ".xtex"; troot = e2["main"]
    converted = [f["file"][:-4] + ".xtex" for f in e2["files"]]
    pw = WORK / pid
    if pw.exists(): shutil.rmtree(pw)
    xb = pw / "base-xtex"; shutil.copytree(E2WORK / pid, xb, ignore=shutil.ignore_patterns("build"))
    tb = pw / "base-tex"; shutil.copytree(C / "papers" / pid, tb)
    clean = pw / "clean"; shutil.copytree(tb, clean)
    code0, secs0, found0, pdf0 = latexmk(clean, troot)
    rows = [dict(paper=pid, cls="clean", exit=code0, secs=round(secs0, 1), pdf=pdf0,
                 warnings=sorted(f"{k}: {n}" for k, n in found0 if k != "latex error"),
                 errors=sorted(n for k, n in found0 if k == "latex error")[:5])]
    shutil.rmtree(clean, ignore_errors=True)
    if pdf0:
        for cls in CLASSES:
            xd = pw / cls / "xtex"; td = pw / cls / "tex"
            shutil.copytree(xb, xd); shutil.copytree(tb, td)
            name, sites, note = e3.plant(cls, xd, xroot, td, troot, converted)
            note = re.sub(r"\|insert:[^:]+:\d+", "", note or "")
            row = dict(paper=pid, cls=cls, planted=name or "", skip="" if name else note[:120])
            if name:
                code, secs, found, pdf = latexmk(td, troot)
                new = found - found0
                named = sorted(f"{k}: {n}" for k, n in new if n == name or (k == "latex error" and name in n))
                errors = sorted(n for k, n in new if k == "latex error")
                hit = code != 0 and bool(errors if cls in NAMELESS else named)
                row.update(exit=code, secs=round(secs, 1), pdf=pdf, refused=code != 0, named=named, new_errors=errors[:5], latexmk=hit)
            rows.append(row)
            shutil.rmtree(pw / cls, ignore_errors=True)
    shutil.rmtree(pw, ignore_errors=True)
    print(pid, f"clean exit {code0} pdf {pdf0} {secs0:.0f}s |", " ".join(f"{r['cls'][:2]}:{'L' if r.get('latexmk') else '-'}" for r in rows[1:] if r.get("planted")), flush=True)
    return rows

if __name__ == "__main__":
    OUT.mkdir(exist_ok=True); WORK.mkdir(exist_ok=True)
    ids = sys.argv[1:] or [r["id"] for r in csv.DictReader(open(C / "E3-spike-in" / "subsample.csv"))]
    t = time.time(); rows = []
    with multiprocessing.Pool(int(os.environ.get("JOBS", "4"))) as pool, open(OUT / "rows.jsonl", "w") as log:
        for part in pool.imap_unordered(process, ids):
            rows += part
            for r in part: log.write(json.dumps(r) + "\n")
            log.flush()
    keys = ["paper", "cls", "planted", "skip", "exit", "secs", "pdf", "refused", "latexmk", "named", "new_errors", "warnings", "errors"]
    with open(OUT / "results.csv", "w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=keys); w.writeheader(); w.writerows(rows)
    shutil.rmtree(WORK, ignore_errors=True)
    print("rows:", len(rows), f"in {time.time() - t:.0f}s")

#!/usr/bin/env python3
"""Planted defects under the adoption protocol: ExactTeX, the naive checker and `latexmk -Werror`.

Usage: planted.py <corpus folder> <xtex binary> <output name> [paper-id ...]
       (no paper given: the first 80 papers of <corpus>/manifest.csv, in its order)

For each paper: a twin made by `xtex adopt --in-place` on a fresh copy, and a fresh copy of the LaTeX
source. A paper the check refuses as adopted is left out and counted: a plant is read against a clean
baseline. Seven classes of defect are planted, one at a time, into the twin and into the LaTeX source
alike, by the functions of `../corpus-200/E3-spike-in/run.py` and `../corpus-200/X1-prose-word/run.py`,
unchanged. Each tool reads its own form and none sees another's output:

  ExactTeX   `xtex check` on the planted twin. "stopped": a new error that names the planted identifier
             or sits on the planted line. "reported": the same for a new advisory.
  naive      `../corpus-200/X4-naive-baseline/naive.py` on the planted LaTeX source: a new finding that
             names the planted identifier.
  latexmk    `latexmk -pdf -Werror -f` on the planted LaTeX source, only where the clean source builds
             to a PDF: it exits non-zero and its log holds a message, absent from the clean log, that
             names the planted identifier (for a missing figure or an invalid unit: any new LaTeX error).

"New" is against the same tool on the clean paper. Writes <corpus>/P1-planted/<output name>/rows.jsonl
as papers finish, and results.csv at the end. Every copy is removed when its paper is done."""
import csv, importlib.util, json, multiprocessing, os, re, shutil, sys, time
from pathlib import Path

CORPUS = Path(sys.argv[1]).resolve(); XTEX = str(Path(sys.argv[2]).resolve())
OUT = CORPUS / "P1-planted" / sys.argv[3]; WORK = CORPUS / "P1-planted" / f"work-{sys.argv[3]}"
R1 = Path(__file__).resolve().parent.parent / "corpus-200"
os.environ["XTEX"] = XTEX; os.environ["max_print_line"] = "10000"
TIMEOUT = 240

def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path); m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m); return m
x1 = load("x1", R1 / "X1-prose-word" / "run.py"); e3 = x1.e3
naive = load("naive", R1 / "X4-naive-baseline" / "naive.py")
CLASSES = e3.CLASSES + [x1.CLS]; NAMELESS = ("A5-missing-figure", "A6-invalid-unit")
RX = [("undefined reference", re.compile(r"Reference `([^']+)' on page")),
      ("undefined citation", re.compile(r"Citation [`']([^']+)' (?:on page|undefined)")),
      ("undefined citation", re.compile(r"entry could not be found in the database:\s*(\S+)")),
      ("duplicate label", re.compile(r"Label `([^']+)' multiply defined"))]
RX_ERROR = re.compile(r"^! (.*)$", re.M)

def xtex(directory, root):
    """(exit code, errors, advisories), each a set of (code, name, file, line)."""
    code, out, _ = e3.sh([XTEX, "check", "--json", root], directory, 120)
    try: diagnostics = json.loads(out.strip().splitlines()[-1]).get("diagnostics", [])
    except Exception: return code, None, None
    row = lambda d: (d["code"], d.get("name") or "", d["span"]["file"], d["span"]["line"])
    return code, {row(d) for d in diagnostics if d.get("severity") == "error"}, {row(d) for d in diagnostics if d.get("severity") != "error"}

def latexmk(directory, root):
    code, _out, secs = e3.sh(["latexmk", "-pdf", "-Werror", "-f", "-interaction=nonstopmode", root], directory, TIMEOUT)
    stem = Path(root).stem; log = directory / f"{stem}.log"
    text = log.read_text(encoding="latin-1") if log.exists() else ""
    found = {(kind, m.group(1)) for kind, rx in RX for m in rx.finditer(text)} | {("latex error", m.group(1).strip()) for m in RX_ERROR.finditer(text)}
    return code, found, (directory / f"{stem}.pdf").exists()

def shifted(base, ins):
    """The baseline with every diagnostic below an inserted line moved down one."""
    if not ins: return base
    f0, l0 = ins.group(1), int(ins.group(2))
    return {(a, b, c, d + 1 if (c == f0 and d >= l0) else d) for a, b, c, d in base}

def process(row):
    pid, main = row["id"], row["main_file"]; pw = WORK / pid
    if pw.exists(): shutil.rmtree(pw)
    src = CORPUS / "papers" / pid; sub = Path(main).parent; root = Path(main).name
    xb = pw / "base-xtex"; shutil.copytree(src, xb); tb = pw / "base-tex"; shutil.copytree(src, tb)
    xdir, tdir = xb / sub, tb / sub
    code, out, _ = e3.sh([XTEX, "adopt", "--in-place", "--json", root], xdir, 120)
    try: report = json.loads(out)
    except Exception: report = {}
    files = [f["file"] for f in report.get("files", []) if f.get("converted")]
    xroot = root[:-4] + ".xtex"; converted = [f[:-4] + ".xtex" for f in files]
    code0, err0, adv0 = xtex(xdir, xroot) if (xdir / xroot).exists() else (None, None, None)
    if code0 != 0 or err0 is None:
        shutil.rmtree(pw, ignore_errors=True)
        return [dict(paper=pid, cls="*", skip="not converted" if code0 is None else "the check refuses the adopted paper")]
    n0 = set(naive.check(pid, files, tdir))
    clean = pw / "clean"; shutil.copytree(tb, clean); lcode0, lfound0, pdf0 = latexmk(clean / sub, root); shutil.rmtree(clean, ignore_errors=True)
    rows = [dict(paper=pid, cls="clean", latexmk_exit=lcode0, latexmk_pdf=pdf0)]
    for cls in CLASSES:
        xd = pw / cls / "xtex"; td = pw / cls / "tex"; shutil.copytree(xb, xd); shutil.copytree(tb, td)
        name, sites, note = e3.plant(cls, xd / sub, xroot, td / sub, root, converted)
        ins = re.search(r"\|insert:([^:]+):(\d+)", note or ""); note = re.sub(r"\|insert:[^:]+:\d+", "", note or "")
        r = dict(paper=pid, cls=cls, planted=name or "", sites=";".join(f"{f}:{l}" for f, l in sites), note=note[:120], skip="" if name else note[:120])
        if name:
            site = set(sites); mine = lambda d: d[1] == name or (d[2], d[3]) in site
            _, err, adv = xtex(xd / sub, xroot)
            new_err = [d for d in (err or set()) - shifted(err0, ins) if mine(d)]; new_adv = [d for d in (adv or set()) - shifted(adv0, ins) if mine(d)]
            nn = [k for k, n in set(naive.check(pid, files, td / sub)) - n0 if n == name]
            r.update(xtex_stopped=bool(new_err), xtex_reported=bool(new_err or new_adv), xtex_codes=";".join(sorted({d[0] for d in new_err + new_adv})),
                     naive=bool(nn), naive_kinds=";".join(sorted(nn)))
            if pdf0:
                lcode, lfound, _ = latexmk(td / sub, root); new = lfound - lfound0
                named = sorted(f"{k}: {n}" for k, n in new if n == name or (k == "latex error" and name in n)); errors = [n for k, n in new if k == "latex error"]
                r.update(latexmk=lcode != 0 and bool(errors if cls in NAMELESS else named), latexmk_exit=lcode, latexmk_named=";".join(named)[:200])
        rows.append(r); shutil.rmtree(pw / cls, ignore_errors=True)
    shutil.rmtree(pw, ignore_errors=True)
    mark = lambda r: ("S" if r.get("xtex_stopped") else "r" if r.get("xtex_reported") else "-") + ("N" if r.get("naive") else "-") + ("L" if r.get("latexmk") else "." if "latexmk" not in r else "-")
    print(pid, f"latexmk clean exit {lcode0} pdf {pdf0} |", " ".join(f"{r['cls'][:2]}:{mark(r)}" if r["planted"] else f"{r['cls'][:2]}:skip" for r in rows[1:]), flush=True)
    return rows

if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True); WORK.mkdir(parents=True, exist_ok=True)
    manifest = list(csv.DictReader(open(CORPUS / "manifest.csv")))
    chosen = [r for r in manifest if r["id"] in sys.argv[4:]] if sys.argv[4:] else manifest[:80]
    t = time.time(); rows = []
    with multiprocessing.Pool(int(os.environ.get("JOBS", "4"))) as pool, open(OUT / "rows.jsonl", "w") as log:
        for part in pool.imap_unordered(process, chosen):
            rows += part
            for r in part: log.write(json.dumps(r) + "\n")
            log.flush()
    keys = ["paper", "cls", "planted", "sites", "note", "skip", "xtex_stopped", "xtex_reported", "xtex_codes", "naive", "naive_kinds", "latexmk", "latexmk_exit", "latexmk_pdf", "latexmk_named"]
    with open(OUT / "results.csv", "w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=keys); w.writeheader(); w.writerows(rows)
    shutil.rmtree(WORK, ignore_errors=True)
    print("rows:", len(rows), f"in {time.time() - t:.0f}s")

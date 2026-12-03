#!/usr/bin/env python3
"""LaTeX's own log on each paper of a batch: the arbiter that owes nothing to the readers or to ExactTeX.

Usage: latex_log.py <corpus folder> <output name> [paper-id ...]

For each paper of <corpus>/manifest.csv: a fresh copy of the published source, then
`latexmk -pdf -f -interaction=nonstopmode <main file>` (pdfLaTeX; `-f` keeps going through the LaTeX
errors many published sources carry). Where the bundle ships a `.bbl` beside the main file, latexmk is
told never to run BibTeX or Biber (`-bibtex-`): arXiv builds from the shipped `.bbl`, and a BibTeX run
here over a `.bib` that is absent, partial or named differently would empty it. From the
log of the last pass it takes what LaTeX itself reports: references and citations it could not
resolve, and labels defined more than once. From the `.aux` files of that pass it takes every label
LaTeX defined, with the anchor hyperref gives it (`figure.caption.3`, `table.2`, `section.4`): the
anchor names the counter that numbered the label, which is LaTeX's own word on what kind of object the
label is on. `max_print_line` is raised so that a name is never wrapped. Each latexmk runs in its own process group, killed as a group on timeout, under a file-size
limit. The copy is removed when the paper is done.

Writes <corpus>/L1-latex-log/<output name>/<paper>.json and prints one line per paper."""
import csv, json, multiprocessing, os, re, resource, shutil, signal, subprocess, sys, time
from pathlib import Path

CORPUS = Path(sys.argv[1]).resolve(); OUT = CORPUS / "L1-latex-log" / sys.argv[2]; WORK = CORPUS / "L1-latex-log" / f"work-{sys.argv[2]}"
TIMEOUT = int(os.environ.get("TIMEOUT", "300"))
RX = {"undefined_references": [re.compile(r"eference `([^'\n]+)'[^\n]*undefined")],
      "undefined_citations": [re.compile(r"Citation [`']([^'\n]+)'[^\n]*undefined"), re.compile(r"entry could not be found in the database:\s*(\S+)")],
      "labels_defined_twice": [re.compile(r"Label `([^'\n]+)' multiply defined")]}
RX_ERROR = re.compile(r"^! (.*)$", re.M)

def groups(text, at, limit=5):
    """The balanced `{...}` groups that start at `at`, up to `limit` of them."""
    out = []
    while at < len(text) and text[at] == "{" and len(out) < limit:
        depth = 0; start = at
        while at < len(text):
            if text[at] == "\\": at += 2; continue
            if text[at] == "{": depth += 1
            elif text[at] == "}":
                depth -= 1
                if depth == 0: break
            at += 1
        out.append(text[start + 1:at]); at += 1
    return out

def aux_labels(directory):
    """{label: anchor} over every .aux file of the build; the anchor is "" where hyperref is not loaded."""
    found = {}
    for aux in directory.rglob("*.aux"):
        text = aux.read_text(encoding="latin-1")
        for m in re.finditer(r"\\newlabel\{([^{}]+)\}", text):
            if "@" in m.group(1): continue                      # labels packages write for themselves
            inner = groups(text, m.end(), 1)
            parts = groups(inner[0], 0) if inner else []
            found[m.group(1)] = parts[3] if len(parts) > 3 else ""
    return found

def limits():
    os.setsid(); resource.setrlimit(resource.RLIMIT_FSIZE, (2 * 1024 ** 3, 2 * 1024 ** 3))

def latexmk(directory, root, shipped_bbl):
    t = time.time(); env = dict(os.environ, max_print_line="10000")
    p = subprocess.Popen(["latexmk", "-pdf", "-f", "-interaction=nonstopmode"] + (["-bibtex-"] if shipped_bbl else []) + [root], cwd=directory, env=env,
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, stdin=subprocess.DEVNULL, preexec_fn=limits)
    try: code = p.wait(timeout=TIMEOUT)
    except subprocess.TimeoutExpired:
        os.killpg(p.pid, signal.SIGKILL); p.wait(); code = "timeout"
    return code, round(time.time() - t, 1)

def process(row):
    pid, main = row["id"], row["main_file"]; wd = WORK / pid
    if wd.exists(): shutil.rmtree(wd)
    shutil.copytree(CORPUS / "papers" / pid, wd)
    root_dir = (wd / main).parent; root = Path(main).name; stem = Path(root).stem
    shipped_bbl = any(root_dir.glob("*.bbl"))
    code, secs = latexmk(root_dir, root, shipped_bbl)
    log = root_dir / f"{stem}.log"; text = log.read_text(encoding="latin-1") if log.exists() else ""
    res = dict(paper=pid, main=main, exit=code, secs=secs, pdf=(root_dir / f"{stem}.pdf").exists(), log=bool(text), shipped_bbl=shipped_bbl,
               latex_errors=len(RX_ERROR.findall(text)))
    for kind, rxs in RX.items(): res[kind] = sorted({m.group(1) for rx in rxs for m in rx.finditer(text)})
    res["aux_labels"] = aux_labels(root_dir)
    shutil.rmtree(wd, ignore_errors=True)
    (OUT / f"{pid}.json").write_text(json.dumps(res, indent=1))
    return f"{pid}: exit {code} {secs}s pdf {res['pdf']} refs {len(res['undefined_references'])} cites {len(res['undefined_citations'])} twice {len(res['labels_defined_twice'])}"

if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True); WORK.mkdir(parents=True, exist_ok=True)
    rows = [r for r in csv.DictReader(open(CORPUS / "manifest.csv")) if not sys.argv[3:] or r["id"] in sys.argv[3:]]
    rows = [r for r in rows if not (OUT / f"{r['id']}.json").exists()]          # a paper already done is not built again
    t = time.time()
    with multiprocessing.Pool(int(os.environ.get("JOBS", "6"))) as pool:
        for line in pool.imap_unordered(process, rows): print(line, flush=True)
    shutil.rmtree(WORK, ignore_errors=True)
    print(f"done: {len(rows)} papers in {time.time() - t:.0f}s")

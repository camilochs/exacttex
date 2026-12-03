#!/usr/bin/env python3
"""The adoption protocol: annotate each paper with the tool's own `xtex adopt`, then check it once.

Usage: run.py <corpus folder> <xtex binary> <output name> [paper-id ...]

For each paper of <corpus>/manifest.csv: a fresh copy of the source; `xtex adopt --in-place --json` on
its main file (the converter of the compiler itself, which writes an annotation only where the compiler
reads one and verifies, before writing, that the emission equals the original); `xtex check --json` on
the converted root; and, when the check passes, `xtex build` with every emitted file compared with the
original bytes. Nothing is reverted and nothing is repaired: what the check says about the paper as
`xtex adopt` left it is the record. The copy is removed when the paper is done.

Writes <corpus>/A1-adopt/<output name>/<paper>.json and prints one line per paper."""
import csv, json, multiprocessing, os, re, shutil, subprocess, sys, time
from pathlib import Path

CORPUS = Path(sys.argv[1]).resolve(); XTEX = str(Path(sys.argv[2]).resolve()); OUT = CORPUS / "A1-adopt" / sys.argv[3]
WORK = CORPUS / "A1-adopt" / f"work-{sys.argv[3]}"
RX_INPUT = re.compile(r"\\input\{([^{}]+?)(\.tex)?\}")

def run(cmd, cwd, timeout=120):
    try:
        p = subprocess.run(cmd, cwd=cwd, capture_output=True, text=True, errors="replace", timeout=timeout)
        return p.returncode, p.stdout, p.stderr
    except subprocess.TimeoutExpired:
        return "timeout", "", ""

def process(row):
    pid, main = row["id"], row["main_file"]
    wd = WORK / pid
    if wd.exists(): shutil.rmtree(wd)
    shutil.copytree(CORPUS / "papers" / pid, wd)
    root_dir = (wd / main).parent; root = Path(main).name
    originals = {p: p.read_bytes() for p in root_dir.rglob("*.tex")}
    res = dict(paper=pid, main=main)
    code, out, err = run([XTEX, "adopt", "--in-place", "--json", root], root_dir)
    res["adopt_exit"] = code; res["adopt_stderr"] = err[-300:]
    try: report = json.loads(out)
    except Exception: report = {}
    files = report.get("files", [])
    res["files"] = [dict(file=f["file"], converted=f.get("converted"), citations=f.get("citations", 0), citation_keys=f.get("citation_keys", 0),
                         ids=f.get("ids", 0), refs=f.get("refs", 0), imports=f.get("imports", 0), left=len(f.get("left", [])),
                         reason=f.get("reason", "")) for f in files]
    left = {}
    for f in files:
        for l in f.get("left", []): left[l["reason"]] = left.get(l["reason"], 0) + 1
    res["left"] = left
    xroot = root[:-4] + ".xtex"
    if (root_dir / xroot).exists():
        code, out, err = run([XTEX, "check", "--json", xroot], root_dir)
        try: check = json.loads(out.strip().splitlines()[-1])
        except Exception: check = {}
        res["check_exit"] = code; res["coverage"] = check.get("coverage"); res["bibliography"] = check.get("bibliography")
        res["errors"] = [dict(code=d["code"], name=d.get("name") or "", file=d["span"]["file"], line=d["span"]["line"], message=d["message"])
                         for d in check.get("diagnostics", []) if d.get("severity") == "error"]
        adv = {}
        for d in check.get("diagnostics", []):
            if d.get("severity") != "error": adv[d["code"]] = adv.get(d["code"], 0) + 1
        res["advisories"] = adv
        # The advisories that name one identifier or key: they go to the readers beside the errors.
        res["advisory_items"] = [dict(code=d["code"], name=d.get("name") or "", file=d["span"]["file"], line=d["span"]["line"], message=d["message"])
                                 for d in check.get("diagnostics", []) if d.get("severity") != "error" and d["code"] in ("XT2004", "XT2005", "XT2006", "XT2007")]
        if code == 0:
            bcode, _, berr = run([XTEX, "build", xroot], root_dir)
            res["build_exit"] = bcode; verdicts = {}
            for f in files:
                if not f.get("converted"): continue
                orig = root_dir / f["file"]; emitted = root_dir / "build" / f["file"]
                if not emitted.exists(): verdicts[f["file"]] = "not emitted"; continue
                o = originals.get(orig, b""); e = emitted.read_bytes()
                if o == e: verdicts[f["file"]] = "identical"
                else:
                    ol, el = o.decode("latin-1").split("\n"), e.decode("latin-1").split("\n")
                    same = len(ol) == len(el) and all(a == b or (RX_INPUT.search(a) and RX_INPUT.sub(lambda m: "\\input{" + m.group(1) + ".tex}", a) == b) for a, b in zip(ol, el))
                    verdicts[f["file"]] = "identical but for the extension an import writes" if same else "differs"
            res["identity"] = verdicts
    else:
        res["check_exit"] = None; res["errors"] = []; res["advisories"] = {}; res["advisory_items"] = []
    shutil.rmtree(wd, ignore_errors=True)
    (OUT / f"{pid}.json").write_text(json.dumps(res, indent=1))
    conv = sum(1 for f in res["files"] if f["converted"])
    return f"{pid}: adopt {res['adopt_exit']} files {conv}/{len(res['files'])} ids {sum(f['ids'] for f in res['files'])} refs {sum(f['refs'] for f in res['files'])} cites {sum(f['citations'] for f in res['files'])} check {res['check_exit']} errors {[(e['code'], e['name']) for e in res['errors']][:4]}"

if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True); WORK.mkdir(parents=True, exist_ok=True)
    rows = [r for r in csv.DictReader(open(CORPUS / "manifest.csv")) if not sys.argv[4:] or r["id"] in sys.argv[4:]]
    t = time.time()
    with multiprocessing.Pool(int(os.environ.get("JOBS", "6"))) as pool:
        for line in pool.imap_unordered(process, rows): print(line, flush=True)
    shutil.rmtree(WORK, ignore_errors=True)
    print(f"done: {len(rows)} papers in {time.time() - t:.0f}s")

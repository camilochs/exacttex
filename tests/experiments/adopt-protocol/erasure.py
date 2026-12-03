#!/usr/bin/env python3
"""Partial erasure on real papers: the adoption guarantee tested outside hand-made probes.

Usage: erasure.py <corpus folder> <xtex binary> <output name> [paper-id ...]

For each paper the check accepts after `xtex adopt --in-place` (A1-adopt/$ADOPTED/<paper>.json,
check_exit 0; ADOPTED defaults to out): a fresh copy, `xtex adopt --in-place` again, and the annotations it wrote, in every
converted file. An annotation is erased by writing what the compiler emits for it:

  @id(x) -> \\label{x}    @ref(x), @cref(x), @Cref(x), @autoref(x), @pageref(x) -> \\ref{x}, ...
  @cite(a,b), @citep, @citet, @textcite, @parencite, with optional arguments -> \\cite{a,b}, ...

`@import` is never erased: the converted tree holds `.xtex` files, and an erased import would name a
file that is not there. The eraser is checked first, paper by paper: erasing every annotation must give
back the original bytes of each converted file. A paper where it does not is left out and counted.

Then, per paper, the check runs on: every declaration erased with every use kept; every use erased
with every declaration kept; and SUBSETS random subsets of all annotations (each annotation erased with
a probability drawn per subset from 0.1 to 0.9; fixed seed). The guarantee says each of these is
accepted. A refusal is recorded with its diagnostics.

Writes <corpus>/E4-erasure/<output name>/<paper>.json and prints one line per paper."""
import csv, json, multiprocessing, os, random, re, shutil, subprocess, sys, time
from pathlib import Path

CORPUS = Path(sys.argv[1]).resolve(); XTEX = str(Path(sys.argv[2]).resolve()); NAME = sys.argv[3]
OUT = CORPUS / "E4-erasure" / NAME; WORK = CORPUS / "E4-erasure" / f"work-{NAME}"
SUBSETS = int(os.environ.get("SUBSETS", "20"))
REFS = "ref|cref|Cref|autoref|pageref|eqref|nameref|vref"
CITES = "cite|citep|citet|textcite|parencite|autocite|citeauthor|citeyear|citealp|citealt"
RX = re.compile(r"@(id|" + REFS + "|" + CITES + r")((?:\[[^\[\]\n]*\])*)\(([^()\n]*)\)")


def emit(m):
    word, opts, arg = m.group(1), m.group(2), m.group(3)
    return ("\\label{" + arg + "}") if word == "id" else ("\\" + word + opts + "{" + arg + "}")


def check(directory, root):
    p = subprocess.run([XTEX, "check", "--json", root], cwd=directory, capture_output=True, text=True, timeout=120)
    try: diagnostics = json.loads(p.stdout.strip().splitlines()[-1]).get("diagnostics", [])
    except Exception: diagnostics = []
    return p.returncode, [(d["code"], d.get("name") or "") for d in diagnostics if d.get("severity") == "error"]


def process(row):
    pid, main = row["id"], row["main_file"]; wd = WORK / pid
    if wd.exists(): shutil.rmtree(wd)
    shutil.copytree(CORPUS / "papers" / pid, wd)
    root_dir = (wd / main).parent; root = Path(main).name; xroot = root[:-4] + ".xtex"
    originals = {p.relative_to(root_dir).as_posix(): p.read_text(encoding="latin-1") for p in root_dir.rglob("*.tex")}
    subprocess.run([XTEX, "adopt", "--in-place", "--json", root], cwd=root_dir, capture_output=True, text=True, timeout=120)
    files = {}
    for rel, text in originals.items():
        x = root_dir / (rel[:-4] + ".xtex")
        if x.exists(): files[rel[:-4] + ".xtex"] = x.read_text(encoding="latin-1")
    res = dict(paper=pid, main=main)
    sites = [(f, m.start(), m.end(), m.group(1) == "id") for f, t in files.items() for m in RX.finditer(t)]
    res["annotations"] = len(sites); res["declarations"] = sum(s[3] for s in sites)
    def written(chosen):
        out = {}
        for f, t in files.items():
            mine = sorted((s for s in sites if s[0] == f and s in chosen), key=lambda s: s[1])
            parts, at = [], 0
            for _, a, b, _ in mine: parts += [t[at:a], emit(RX.match(t, a))]; at = b
            out[f] = "".join(parts) + t[at:]
        return out
    everything = written(set(sites))
    faithful = all(everything[f] == originals[f[:-5] + ".tex"] for f in files if "@import(" not in files[f])
    res["faithful"] = faithful
    if not faithful or not sites:
        shutil.rmtree(wd, ignore_errors=True); res["skipped"] = "eraser not faithful" if sites else "no annotation"
        (OUT / f"{pid}.json").write_text(json.dumps(res, indent=1)); return f"{pid}: skipped ({res['skipped']})"
    code0, err0 = check(root_dir, xroot)
    if code0 != 0:
        shutil.rmtree(wd, ignore_errors=True); res["skipped"] = "not accepted as adopted"
        (OUT / f"{pid}.json").write_text(json.dumps(res, indent=1)); return f"{pid}: skipped (not accepted)"
    rng = random.Random(f"{pid}:20261202")
    trials = [("declarations", {s for s in sites if s[3]}), ("uses", {s for s in sites if not s[3]})]
    for k in range(SUBSETS):
        p = rng.uniform(0.1, 0.9); trials.append((f"random-{k}", {s for s in sites if rng.random() < p}))
    res["trials"] = []
    for label, chosen in trials:
        for f, t in written(chosen).items(): (root_dir / f).write_text(t, encoding="latin-1")
        code, err = check(root_dir, xroot)
        res["trials"].append(dict(trial=label, erased=len(chosen), exit=code, errors=err[:10]))
    for f, t in files.items(): (root_dir / f).write_text(t, encoding="latin-1")
    shutil.rmtree(wd, ignore_errors=True)
    (OUT / f"{pid}.json").write_text(json.dumps(res, indent=1))
    bad = [t for t in res["trials"] if t["exit"] != 0]
    return f"{pid}: {len(sites)} annotations, {len(res['trials'])} trials, {len(bad)} refused" + (f" {bad[0]['errors'][:3]}" if bad else "")


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True); WORK.mkdir(parents=True, exist_ok=True)
    adopted = CORPUS / "A1-adopt" / os.environ.get("ADOPTED", "out")      # the adoption run that says which papers are accepted
    assert adopted.is_dir(), f"no adoption run at {adopted}"
    accepted = {json.load(open(p))["paper"] for p in adopted.glob("*.json") if json.load(open(p)).get("check_exit") == 0}
    rows = [r for r in csv.DictReader(open(CORPUS / "manifest.csv")) if r["id"] in accepted and (not sys.argv[4:] or r["id"] in sys.argv[4:])]
    t = time.time()
    with multiprocessing.Pool(int(os.environ.get("JOBS", "6"))) as pool:
        for line in pool.imap_unordered(process, rows): print(line, flush=True)
    shutil.rmtree(WORK, ignore_errors=True)
    print(f"done: {len(rows)} papers in {time.time() - t:.0f}s")

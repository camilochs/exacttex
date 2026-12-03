#!/usr/bin/env python3
"""How often the word check could have fired on batches six and seven: the annotated references that carry an
entity word and point at a name whose class the check knows. Additional, not registered (2026-12-03).

For each of the 400 papers: a fresh `xtex adopt --in-place` with the frozen build, `xtex inventory --json` for the
class of every declared name, and a count, over every converted file, of `@ref(x)` written right after an entity
word the check reads (the vocabulary of corpus-200/X4-naive-baseline/naive.py, capitalised, directly before the reference or parted from it by a space or ties)
where x has one of the six classes. These uses are the exposure of the check XT1020: each is a place where a wrong
word would be an error.

Usage: python3 word_exposure_b67.py <xtex binary> > word_exposure_b67.out
"""
import json, multiprocessing, re, shutil, subprocess, sys
from pathlib import Path

X = Path(__file__).resolve().parents[1]; XTEX = str(Path(sys.argv[1]).resolve()); WORK = X / "adopt-protocol" / "work-word-exposure"
WORDS = ["Figure", "Figures", "Fig.", "Figs.", "Table", "Tables", "Tab.", "Section", "Sections", "Sec.", "Equation", "Equations", "Eq.",
         "Algorithm", "Algorithms", "Alg.", "Appendix", "Appendices"]
RX = re.compile(r"(?<![A-Za-z])(" + "|".join(re.escape(w) for w in sorted(WORDS, key=len, reverse=True)) + r")(?: ?|~+)@ref\(([^()\s,]+)\)")
CLASSES = {"figure", "table", "section", "appendix", "equation", "algorithm"}


def process(job):
    corpus, pid, main = job; wd = WORK / f"{corpus}-{pid}"
    if wd.exists(): shutil.rmtree(wd)
    shutil.copytree(X / corpus / "papers" / pid, wd)
    root_dir = (wd / main).parent
    subprocess.run([XTEX, "adopt", "--in-place", "--json", Path(main).name], cwd=root_dir, capture_output=True, text=True, timeout=120)
    inv = subprocess.run([XTEX, "inventory", "--json", Path(main).name[:-4] + ".xtex"], cwd=root_dir, capture_output=True, text=True, timeout=120)
    try: cls = {e["name"]: e.get("class") for e in json.loads(inv.stdout.strip().splitlines()[-1])}
    except Exception: cls = {}
    uses = known = 0
    for f in root_dir.rglob("*.xtex"):
        for m in RX.finditer(f.read_text(encoding="latin-1")):
            uses += 1; known += cls.get(m.group(2)) in CLASSES
    shutil.rmtree(wd)
    return uses, known, bool(known)


def main():
    jobs = []
    for corpus in ("corpus-6", "corpus-7"):
        for p in sorted((X / corpus / "A1-adopt" / "out").glob("*.json")):
            d = json.load(open(p))
            if d.get("main"): jobs.append((corpus, d["paper"], d["main"]))
    WORK.mkdir(exist_ok=True)
    with multiprocessing.Pool(8) as pool: rs = pool.map(process, jobs)
    shutil.rmtree(WORK, ignore_errors=True)
    print(f"papers: {len(jobs)}")
    print(f"annotated references after an entity word: {sum(r[0] for r in rs)}")
    print(f"  of which the target has one of the six classes: {sum(r[1] for r in rs)}")
    print(f"papers with at least one such use: {sum(r[2] for r in rs)}")


if __name__ == "__main__":
    main()

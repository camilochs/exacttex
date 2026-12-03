#!/usr/bin/env python3
"""Annotated references the check leaves unchecked because the label inventory is unavailable. Additional, not
registered (2026-12-03).

The measured build says nothing when the inventory is unavailable (Appendix A.8 of the paper, issue #295). A later
build reports each annotated reference it leaves unchecked as advisory XT2009 (pull request #324). Each paper of
batches six and seven is converted with the measured build, exactly as in the registered run, and checked with the
later build; the XT2009 advisories are counted.

Usage: python3 unchecked_b67.py <measured build> <later build> > unchecked_b67.out
       (run 2026-12-03 with xtex-f34d31d and xtex-6d30f7c, main after pull request #324)
"""
import collections, json, multiprocessing, shutil, subprocess, sys
from pathlib import Path

X = Path(__file__).resolve().parents[1]; WORK = X / "adopt-protocol" / "work-unchecked"
MEASURED, LATER = str(Path(sys.argv[1]).resolve()), str(Path(sys.argv[2]).resolve())


def one(job):
    corpus, pid, main = job; wd = WORK / f"{corpus}-{pid}"
    try:
        if wd.exists(): shutil.rmtree(wd)
        shutil.copytree(X / corpus / "papers" / pid, wd); rd = (wd / main).parent
        subprocess.run([MEASURED, "adopt", "--in-place", "--json", Path(main).name], cwd=rd, capture_output=True, timeout=120)
        root = Path(main).name[:-4] + ".xtex"
        if not (rd / root).exists(): return dict(corpus=corpus, paper=pid, skipped="no root after conversion")
        p = subprocess.run([LATER, "check", "--json", root], cwd=rd, capture_output=True, text=True, timeout=120)
        d = json.loads(p.stdout.strip().splitlines()[-1]).get("diagnostics", [])
        return dict(corpus=corpus, paper=pid, unchecked=sorted({x.get("name") or "" for x in d if x["code"] == "XT2009"}),
                    reason=sorted({x["message"].split(": ", 1)[-1] for x in d if x["code"] == "XT2009"}))
    except Exception as e:
        return dict(corpus=corpus, paper=pid, failed=repr(e)[:200])
    finally:
        shutil.rmtree(wd, ignore_errors=True)


if __name__ == "__main__":
    jobs = []
    for corpus in ("corpus-6", "corpus-7"):
        for run in sorted((X / corpus / "A1-adopt" / "out").glob("*.json")):
            d = json.load(open(run))
            if d.get("main"): jobs.append((corpus, d["paper"], d["main"]))
    WORK.mkdir(exist_ok=True)
    with multiprocessing.Pool(8) as pool: rs = pool.map(one, jobs, chunksize=1)
    shutil.rmtree(WORK, ignore_errors=True)
    ok = [r for r in rs if "unchecked" in r]; hit = [r for r in ok if r["unchecked"]]
    print(f"papers converted and checked: {len(ok)} of {len(rs)}; failed: {sum('failed' in r for r in rs)}; skipped: {sum('skipped' in r for r in rs)}")
    print(f"papers with an annotated reference left unchecked (XT2009): {len(hit)}")
    print(f"annotated references left unchecked: {sum(len(r['unchecked']) for r in hit)}")
    c = collections.Counter(reason for r in hit for reason in r["reason"])
    for reason, k in c.most_common(): print(f"  cause, in {k} papers: {reason}")
    for r in hit: print("  ", r["corpus"], r["paper"], len(r["unchecked"]), r["unchecked"][:4])

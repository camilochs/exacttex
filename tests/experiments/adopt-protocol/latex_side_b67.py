#!/usr/bin/env python3
"""Batches six and seven against LaTeX's own run, on the papers LaTeX builds without errors. Additional, not
registered (written 2026-12-03, after both batches were read). Three questions, all answered from files already
in the folders plus a fresh `xtex adopt --in-place` of each paper with the frozen build:

1. Class: for every name the converted paper declares (`xtex inventory --json`), does the class the check gives
   it agree with the counter LaTeX's .aux records for it (the anchor hyperref writes, as arbiter.py reads it)?
2. Coverage: of the problems LaTeX's log reports (an undefined reference, a label defined twice, an undefined
   citation; citations not judged under a stale biblatex .bbl, AMENDMENT-2-6-7.md), how many does the check stop
   with an error, how many does it report as an advisory, and why is it silent on the rest? A silent case is
   put in the first class that fits: the name is written in no annotation of the converted files (the
   converter left that use or declaration as LaTeX); the check reports the bibliography unavailable (XT2001);
   otherwise "annotated, not reported".
3. latexmk -Werror on the planted-defect sample: on the clean papers where it already fails before any plant
   (P1-planted/out/rows.jsonl), what does LaTeX's log of the same paper (L1-latex-log/out) report?

Usage: python3 latex_side_b67.py <xtex binary> > latex_side_b67.out
"""
import collections, json, multiprocessing, re, shutil, subprocess, sys
from pathlib import Path

X = Path(__file__).resolve().parents[1]; XTEX = str(Path(sys.argv[1]).resolve())
WORK = X / "adopt-protocol" / "work-latex-side"
FAMILY = {"figure": "figure", "subfigure": "figure", "table": "table", "subtable": "table", "section": "section", "subsection": "section",
          "subsubsection": "section", "paragraph": "section", "chapter": "section", "part": "section", "appendix": "section",
          "equation": "equation", "algorithm": "algorithm", "algocf": "algorithm", "algocfline": "algorithm", "ALC@unique": "algorithm", "ALG@line": "algorithm",
          "lstlisting": "listing", "lstnumber": "listing", "listing": "listing"}
CHECK_CLASS = {"figure": "figure", "table": "table", "section": "section", "appendix": "section", "equation": "equation", "algorithm": "algorithm"}
RX_BBL = re.compile(r"biblatex bbl format version ([0-9.]+)")
RX_ANN = re.compile(r"@(?:id|ref|cref|Cref|autoref|pageref|cite|citep|citet|textcite|parencite)(?:\[[^\[\]\n]*\])*\(([^()\n]*)\)")


def stale(paper_dir, main):
    for bbl in (paper_dir / main).parent.glob("*.bbl"):
        m = RX_BBL.search(bbl.read_text(encoding="latin-1", errors="replace")[:400])
        if m and m.group(1) != "3.3": return True
    return False


def family(anchor):
    c = anchor.split(".")[0].rstrip("*"); return FAMILY.get(c, c)


def process(job):
    corpus, pid = job; C = X / corpus; d = json.load(open(C / "A1-adopt" / "out" / f"{pid}.json"))
    log = json.load(open(C / "L1-latex-log" / "out" / f"{pid}.json"))
    res = dict(corpus=corpus, paper=pid, classes=collections.Counter(), mismatches=[], coverage=collections.Counter())
    wd = WORK / f"{corpus}-{pid}"
    if wd.exists(): shutil.rmtree(wd)
    shutil.copytree(C / "papers" / pid, wd)
    main = d["main"]; root_dir = (wd / main).parent
    subprocess.run([XTEX, "adopt", "--in-place", "--json", Path(main).name], cwd=root_dir, capture_output=True, text=True, timeout=120)
    inv = subprocess.run([XTEX, "inventory", "--json", Path(main).name[:-4] + ".xtex"], cwd=root_dir, capture_output=True, text=True, timeout=120)
    try: decls = json.loads(inv.stdout.strip().splitlines()[-1])
    except Exception: decls = []
    aux = log["aux_labels"]
    for e in decls:
        cls = e.get("class") or "?"; anchor = aux.get(e["name"], "")
        if cls not in CHECK_CLASS: res["classes"]["unknown type"] += 1; continue
        if not anchor: res["classes"]["no anchor in the .aux"] += 1; continue
        if CHECK_CLASS[cls] == family(anchor): res["classes"]["agree"] += 1
        else: res["classes"]["differ"] += 1; res["mismatches"].append((e["name"], cls, anchor))
    annotated = set()
    for f in root_dir.rglob("*.xtex"):
        for m in RX_ANN.finditer(f.read_text(encoding="latin-1")): annotated |= {x.strip() for x in m.group(1).split(",")}
    shutil.rmtree(wd)
    errs = {(r["code"], r.get("name") or "") for r in d.get("errors", [])}; advs = {(r["code"], r.get("name") or "") for r in d.get("advisory_items", [])}
    unavailable = "XT2001" in (d.get("advisories") or {})
    undefined = set(log["undefined_references"]) - set(aux); is_stale = stale(C / "papers" / pid, log["main"])
    problems = [("reference", x, ("XT1003",), ("XT2004", "XT2006")) for x in undefined] + \
               [("duplicate", x, ("XT1001",), ()) for x in log["labels_defined_twice"]] + \
               ([] if is_stale else [("citation", x, ("XT1005",), ("XT2005",)) for x in log["undefined_citations"]])
    for kind, name, err_codes, adv_codes in problems:
        if "@" in name: continue
        if any((c, name) in errs for c in err_codes): how = "stopped"
        elif any((c, name) in advs for c in adv_codes): how = "advisory"
        elif name not in annotated: how = "silent: left as LaTeX by the converter"
        elif kind == "citation" and unavailable: how = "silent: bibliography unavailable"
        else: how = "silent: annotated, not reported"
        res["coverage"][(kind, how)] += 1; res["coverage"][(kind, "papers", how)] += 0
        res.setdefault("silent_examples", []).append((kind, name, how)) if how.startswith("silent: annotated") else None
    res["coverage"] = {f"{k[0]}|{k[1]}" if len(k) == 2 else "": v for k, v in res["coverage"].items() if len(k) == 2}
    return res


def main():
    jobs = []
    for corpus in ("corpus-6", "corpus-7"):
        C = X / corpus
        for p in sorted((C / "A1-adopt" / "out").glob("*.json")):
            pid = p.stem; lp = C / "L1-latex-log" / "out" / f"{pid}.json"
            if not lp.exists(): continue
            log = json.load(open(lp))
            # a run that timed out left the log of an early pass, which reports what a full build resolves
            if log["pdf"] and not log["latex_errors"] and log.get("exit") != "timeout" and json.load(open(p)).get("main"): jobs.append((corpus, pid))
    WORK.mkdir(exist_ok=True)
    cls = collections.Counter(); cov = collections.Counter(); mism = []; silent = []; per_paper = collections.defaultdict(set)
    with multiprocessing.Pool(8) as pool:
        for r in pool.imap_unordered(process, jobs):
            cls.update(r["classes"]); mism += [(r["paper"],) + m for m in r["mismatches"]]; silent += [(r["paper"],) + s for s in r.get("silent_examples", [])]
            for k, v in r["coverage"].items():
                cov[k] += v
                if v: per_paper[k].add(r["paper"])
    shutil.rmtree(WORK, ignore_errors=True)
    print(f"papers compared (LaTeX builds a PDF without errors, within the time limit): {len(jobs)}")
    print("1. class of every declaration the converted papers hold, against LaTeX's .aux")
    for k in ("agree", "differ", "unknown type", "no anchor in the .aux"): print(f"   {k}: {cls[k]}")
    for m in mism: print(f"   differ: {m}")
    print("2. problems LaTeX's log reports, and what the check does")
    for k in sorted(cov): print(f"   {k}: {cov[k]} in {len(per_paper[k])} papers")
    for s in silent[:40]: print(f"   annotated, not reported: {s}")
    print("3. latexmk -Werror on the planted-defect sample, clean papers where it already fails")
    rows = [json.loads(l) for l in open(X / "corpus-6" / "P1-planted" / "out" / "rows.jsonl")]
    failing = sorted(r["paper"] for r in rows if r.get("cls") == "clean" and r.get("latexmk_pdf") and r.get("latexmk_exit") != 0)
    why = collections.Counter()
    for pid in failing:
        log = json.load(open(X / "corpus-6" / "L1-latex-log" / "out" / f"{pid}.json")); aux = log["aux_labels"]
        und = [x for x in set(log["undefined_references"]) - set(aux) if "@" not in x]; cit = log["undefined_citations"]; dup = log["labels_defined_twice"]
        tags = [t for t, v in (("undefined reference", und), ("undefined citation", cit), ("label defined twice", dup)) if v]
        why[" + ".join(tags) if tags else "none of the three in LaTeX's log"] += 1
        print(f"   {pid}: {', '.join(tags) or 'none of the three'}{' (LaTeX errors in the log run)' if log['latex_errors'] else ''}")
    print(f"   papers: {len(failing)}")
    for k, v in why.most_common(): print(f"   {k}: {v}")


if __name__ == "__main__":
    main()

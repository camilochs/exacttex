#!/usr/bin/env python3
"""Opt-in by name, exercised: each paper of batches six and seven annotated in part, under two policies an author
could choose, and checked once. Additional, not registered (2026-12-03), with the frozen build.

The registered run annotates every name `xtex adopt` reaches. Here, after the same conversion, the annotations
outside a policy are written back as the LaTeX they stand for (as adopt-protocol/erasure.py erases them), and the
check runs on what is left:

  floats      only the names of figures, tables and algorithms stay annotated (the class `xtex inventory` gives the
              declaration), with the references to them; every other label, reference and citation is LaTeX;
  used        only the names that an annotated reference uses stay annotated, with every reference and citation;
              a label that no annotated reference names is LaTeX (a name the paper refers to only through a command
              the converter leaves in LaTeX, as \\eqref, is therefore not kept).

For each policy: how many declarations stay annotated; the papers the check refuses; its errors, with the judgement
each error has in the registered run (classification/key.csv with reader-a.csv and settled.csv) and the group
visible_b67.py gives a defect (on the page; a duplicate the paper refers to; a duplicate never referred to). Two
properties of opting in by name are checked on every paper: no error appears that the full annotation does not
raise, and every error of the full annotation on a name that stayed annotated is raised.

Usage: python3 partial_b67.py <xtex binary> > partial_b67.out
"""
import collections, csv, json, multiprocessing, os, re, shutil, subprocess, sys
from pathlib import Path

X = Path(__file__).resolve().parents[1]; XTEX = str(Path(sys.argv[1]).resolve()); WORK = X / "adopt-protocol" / "work-partial"
REFS = "ref|cref|Cref|autoref|pageref|eqref|nameref|vref"
CITES = "cite|citep|citet|textcite|parencite|autocite|citeauthor|citeyear|citealp|citealt"
RX = re.compile(r"@(id|" + REFS + "|" + CITES + r")((?:\[[^\[\]\n]*\])*)\(([^()\n]*)\)")
nocomment = lambda s: re.sub(r"(?<!\\)%.*", "", s)
POLICIES = ("floats", "used")


def lowered(m):
    word, opts, arg = m.group(1), m.group(2), m.group(3)
    return ("\\label{" + arg + "}") if word == "id" else ("\\" + word + opts + "{" + arg + "}")


def keep(m, policy, floats, used):
    word = m.group(1); names = [x.strip() for x in m.group(3).split(",")]
    if re.fullmatch(CITES, word): return policy == "used"
    if policy == "floats": return all(x in floats for x in names)
    return word != "id" or names[0] in used            # used: every reference; a declaration only when referred to


def errors(cwd, root):
    p = subprocess.run([XTEX, "check", "--json", root], cwd=cwd, capture_output=True, text=True, timeout=120)
    try: d = json.loads(p.stdout.strip().splitlines()[-1]).get("diagnostics", [])
    except Exception: d = []
    return p.returncode, sorted({(x["code"], x.get("name") or "") for x in d if x.get("severity") == "error"})


def process(job):
    corpus, pid, main = job; wd = WORK / f"{corpus}-{pid}"
    if wd.exists(): shutil.rmtree(wd)
    shutil.copytree(X / corpus / "papers" / pid, wd)
    root_dir = (wd / main).parent; root = Path(main).name[:-4] + ".xtex"
    subprocess.run([XTEX, "adopt", "--in-place", "--json", Path(main).name], cwd=root_dir, capture_output=True, text=True, timeout=120)
    if not (root_dir / root).exists(): shutil.rmtree(wd); return dict(corpus=corpus, paper=pid, skipped="no root after conversion")
    inv = subprocess.run([XTEX, "inventory", "--json", root], cwd=root_dir, capture_output=True, text=True, timeout=120)
    try: cls = {e["name"]: e.get("class") for e in json.loads(inv.stdout.strip().splitlines()[-1])}
    except Exception: cls = {}
    files = {f: f.read_text(encoding="latin-1") for f in root_dir.rglob("*.xtex")}
    used = {x.strip() for t in files.values() for m in RX.finditer(t) if re.fullmatch(REFS, m.group(1)) for x in m.group(3).split(",")}
    floats = {x for x, c in cls.items() if c in ("figure", "table", "algorithm")}
    res = dict(corpus=corpus, paper=pid, declarations=sum(m.group(1) == "id" for t in files.values() for m in RX.finditer(t)))
    full_exit, full = errors(root_dir, root); res["full"] = dict(exit=full_exit, errors=full)
    for policy in POLICIES:
        kept_names = set(); kept_decl = 0
        for f, t in files.items():
            def one(m):
                nonlocal kept_decl
                if keep(m, policy, floats, used):
                    kept_names.update(x.strip() for x in m.group(3).split(",")); kept_decl += m.group(1) == "id"; return m.group(0)
                return lowered(m)
            f.write_text(RX.sub(one, t), encoding="latin-1")
        code, errs = errors(root_dir, root)
        res[policy] = dict(exit=code, errors=errs, declarations=kept_decl,
                           new=[e for e in errs if e not in full],
                           lost=[e for e in full if e[1] in kept_names and e not in errs and e[0] in ("XT1001", "XT1003", "XT1005", "XT1020")])
        for f, t in files.items(): f.write_text(t, encoding="latin-1")
    shutil.rmtree(wd)
    return res


def main():
    jobs = []; judged = {}; group = {}
    for corpus in ("corpus-6", "corpus-7"):
        C = X / corpus / "classification"
        verdict = {r["item"]: r["verdict"] for r in csv.DictReader(open(C / "reader-a.csv"))}
        if (C / "settled.csv").exists():
            for r in csv.DictReader(open(C / "settled.csv")): verdict[r["item"]] = r.get("label") or verdict[r["item"]]
        for r in csv.DictReader(open(C / "key.csv")):
            if r.get("severity", "error") == "error": judged[(r["paper"], r["code"], r["name"])] = verdict.get(r["item"])
        for p in sorted((X / corpus / "A1-adopt" / "out").glob("*.json")):
            d = json.load(open(p))
            if d.get("main"): jobs.append((corpus, d["paper"], d["main"]))
    # the group of each defect, as visible_b67.py: a paper refers to a name when a command other than \label carries it in an argument
    rx_braced = re.compile(r"\\([A-Za-z@]+)\*?(?:\s*\[[^\]]*\])*\s*\{([^{}]*)\}"); rx_bracket = re.compile(r"\\([A-Za-z@]+)\*?\s*\[([^\]]*)\]")
    def referred(corpus, pid, name):
        for root, _, fs in os.walk(X / corpus / "papers" / pid):
            for f in fs:
                if not f.endswith((".tex", ".sty", ".cls", ".ltx")): continue
                for line in open(os.path.join(root, f), errors="ignore"):
                    s = nocomment(line)
                    if any(m.group(1) != "label" and name in [x.strip() for x in m.group(2).split(",")] for rx in (rx_braced, rx_bracket) for m in rx.finditer(s)): return True
        return False
    WORK.mkdir(exist_ok=True)
    with multiprocessing.Pool(8) as pool: rs = pool.map(process, jobs)
    shutil.rmtree(WORK, ignore_errors=True)
    n = {p: collections.Counter() for p in ("full",) + POLICIES}
    for r in rs:
        if r.get("skipped"): continue
        for p in ("full",) + POLICIES:
            c = n[p]; c["papers"] += 1; c["declarations"] += r["declarations"] if p == "full" else r[p]["declarations"]
            c["papers refused"] += bool(r[p]["errors"])
            for code, name in r[p]["errors"]:
                v = judged.get((r["paper"], code, name), "not judged"); c["errors"] += 1; c[f"errors: {v}"] += 1
                if v == "defect":
                    g = "on the page" if code != "XT1001" else ("a duplicate the paper refers to" if referred(r["corpus"], r["paper"], name) else "a duplicate never referred to")
                    c[f"defects: {g}"] += 1
            if p != "full": c["errors the full annotation does not raise"] += len(r[p]["new"]); c["errors of the full annotation on kept names not raised"] += len(r[p]["lost"])
            if p != "full":   # what the policy leaves out: the errors of the full annotation it does not raise, by group, and the papers it no longer refuses
                groups = []
                for code, name in r["full"]["errors"]:
                    v = judged.get((r["paper"], code, name), "not judged")
                    g = v if v != "defect" else ("on the page" if code != "XT1001" else ("a duplicate the paper refers to" if referred(r["corpus"], r["paper"], name) else "a duplicate never referred to"))
                    groups.append(g)
                    if (code, name) not in r[p]["errors"]: c[f"not raised: {g}"] += 1
                if r["full"]["errors"] and not r[p]["errors"]:
                    c["papers refused in full and accepted here"] += 1
                    c["papers refused in full and accepted here: for duplicates never referred to alone"] += all(g == "a duplicate never referred to" for g in groups)
    for p in ("full",) + POLICIES:
        print(f"== {p}")
        for k, v in n[p].items(): print(f"   {k}: {v}")
        for k in ("errors the full annotation does not raise", "errors of the full annotation on kept names not raised"):
            if p != "full" and k not in n[p]: print(f"   {k}: 0")


if __name__ == "__main__":
    main()

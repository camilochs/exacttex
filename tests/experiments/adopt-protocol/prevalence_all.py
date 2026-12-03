#!/usr/bin/env python3
"""How common the defects are in published papers, by LaTeX's own files, on all seven batches (1,400 papers).
Additional, not registered (2026-12-03). No paper is downloaded: the sources and the LaTeX runs are those of the
batches (L1-latex-log/out, one clean latexmk build per paper).

Prevalence is a property of the papers, not of the check, so the five batches on which the rules were written count
here as the two registered ones do. On the papers LaTeX builds without error within the time limit:

1. the wrong word: an entity word of the check's vocabulary, written right before a \\ref, that names another class
   than the counter LaTeX's .aux records for the label (as aux_script_b67.py, strict width; a paper whose .aux
   anchors floats alone is set apart, since there the anchor beside a heading is that of the last float);
2. what LaTeX warns about and builds: a reference or a citation it cannot resolve, a label defined twice. A paper
   with any of them is one that `latexmk -Werror` refuses as published.
For each word that disagrees with LaTeX's counter: whether the measured build of ExactTeX (f34d31d, after
`xtex adopt`) stops it, and, with the class that build gives the name (`xtex inventory`), which of two defects it is:
  a wrong word     the word names another class than the object the label stands in ("Figure" before a table);
  a wrong number   the word is that of the object the label stands in, or the check holds no class for the name,
                   and LaTeX numbers the label by another counter (a label written before its caption, or after
                   the float it belongs to): the page prints the right word with the number of another object.
The check compares the word with the class; it does not look for the second defect.

Usage: python3 prevalence_all.py <xtex binary of the measured build> > prevalence_all.out
"""
import collections, json, re, shutil, subprocess, sys
from pathlib import Path

X = Path(__file__).resolve().parents[1]; XTEX = str(Path(sys.argv[1]).resolve()); WORK = X / "adopt-protocol" / "work-prevalence"
BATCHES = [("one", "corpus-200", "out-f34d31d"), ("two", "corpus-heldout", "out-f34d31d"), ("three", "corpus-round3", "out-f34d31d"),
           ("four", "corpus-final", "out-f34d31d"), ("five", "corpus-confirm", "out-f34d31d"), ("six", "corpus-6", "out"), ("seven", "corpus-7", "out")]
WORDS = {"figure": "figure", "figures": "figure", "fig.": "figure", "figs.": "figure", "table": "table", "tables": "table", "tab.": "table",
         "section": "section", "sections": "section", "sec.": "section", "equation": "equation", "equations": "equation", "eq.": "equation",
         "algorithm": "algorithm", "algorithms": "algorithm", "alg.": "algorithm", "appendix": "section", "appendices": "section"}
FAMILY = {"figure": "figure", "subfigure": "figure", "table": "table", "subtable": "table", "section": "section", "subsection": "section",
          "subsubsection": "section", "paragraph": "section", "chapter": "section", "part": "section", "appendix": "section",
          "equation": "equation", "algorithm": "algorithm", "algocf": "algorithm", "ALC@unique": "algorithm", "ALG@line": "algorithm"}
RX = re.compile(r"(?<![A-Za-z])(" + "|".join(re.escape(w.capitalize()) for w in sorted(WORDS, key=len, reverse=True)) + r")(?: ?|~+)\\ref\{([^{}]+)\}")
nocomment = lambda s: re.sub(r"(?<!\\)%.*", "", s)
family = lambda anchor: FAMILY.get(anchor.split(".")[0].rstrip("*"))

CHECK_WORD = dict(WORDS, appendix="appendix", appendices="appendix")   # the check keeps Appendix apart from Section and holds them consistent


def check_classes(corpus, pid, main):
    """The class the measured build gives each declared name of the paper, after a fresh conversion."""
    wd = WORK / f"{corpus}-{pid}"
    if wd.exists(): shutil.rmtree(wd)
    shutil.copytree(X / corpus / "papers" / pid, wd); rd = (wd / main).parent
    subprocess.run([XTEX, "adopt", "--in-place", "--json", Path(main).name], cwd=rd, capture_output=True, text=True, timeout=120)
    inv = subprocess.run([XTEX, "inventory", "--json", Path(main).name[:-4] + ".xtex"], cwd=rd, capture_output=True, text=True, timeout=120)
    try: cls = {e["name"]: e.get("class") for e in json.loads(inv.stdout.strip().splitlines()[-1])}
    except Exception: cls = {}
    shutil.rmtree(wd)
    return cls


def kind_of(row, cls):
    """wrong word or wrong number, and why the check did not stop it."""
    if row["stopped"]: return "wrong word", "stopped"
    c = cls.get(row["name"], "absent"); w = CHECK_WORD[row["word"].lower()]
    if c == "absent": return "wrong word", "the name is left as LaTeX by the converter"
    if c in (None, "unknown", "unknown-open"): return "wrong number", "the check holds no class for the name"
    if c == w or {c, w} <= {"section", "appendix"}: return "wrong number", "the word is that of the object the label stands in"
    return "wrong word", "accepted by the check"


tot = collections.Counter(); rows = []; per = {}; WORK.mkdir(exist_ok=True)
for tag, corpus, adopt in BATCHES:
    C = X / corpus; n = collections.Counter()
    for p in sorted((C / "A1-adopt" / adopt).glob("*.json")):
        d = json.load(open(p)); pid = d["paper"]; lp = C / "L1-latex-log" / "out" / f"{pid}.json"
        if not lp.exists(): continue
        L = json.load(open(lp)); n["papers"] += 1
        if not (L["pdf"] and not L["latex_errors"] and L.get("exit") != "timeout"): continue
        n["built"] += 1; aux = L["aux_labels"]; src = C / "papers" / pid
        errs = {(e["code"], e.get("name") or "") for e in d.get("errors", [])}
        text = "\n".join(nocomment((src / f["file"]).read_text(encoding="latin-1")) for f in d.get("files") or [] if (src / f["file"]).exists())
        floats_only = not any(v.split(".")[0].rstrip("*") in ("section", "subsection", "subsubsection", "equation", "appendix", "chapter") for v in aux.values())
        seen = set(); uses = 0
        for m in RX.finditer(text):
            fam = family(aux.get(m.group(2), ""))
            if not fam: continue
            uses += 1
            if WORDS[m.group(1).lower()] != fam and m.group(2) not in seen:
                seen.add(m.group(2))
                rows.append(dict(batch=tag, paper=pid, name=m.group(2), word=m.group(1), anchor=aux[m.group(2)], floats_only=floats_only, stopped=("XT1020", m.group(2)) in errs))
        mine = [r for r in rows if r["batch"] == tag and r["paper"] == pid and not r["floats_only"]]
        if mine:
            cls = check_classes(corpus, pid, d["main"])
            for r in mine: r["kind"], r["why"] = kind_of(r, cls)
        n["uses"] += uses; n["papers with a use"] += bool(uses)
        undefined = set(L["undefined_references"]) - set(aux)
        warn = dict(ref=bool(undefined), cite=bool(L["undefined_citations"]), dup=bool(L["labels_defined_twice"]))
        for k, v in warn.items(): n[f"warn {k}"] += v
        n["warn any"] += any(warn.values())
    real = [r for r in rows if r["batch"] == tag and not r["floats_only"]]
    n["wrong words"] = len(real); n["papers with a wrong word"] = len({r["paper"] for r in real}); n["stopped"] = sum(r["stopped"] for r in real)
    n["artefact"] = sum(1 for r in rows if r["batch"] == tag and r["floats_only"])
    per[tag] = n; tot.update(n)

def wilson(k, m, z=1.959964):
    if not m: return (0, 0)
    p = k / m; c = p + z * z / (2 * m); h = z * ((p * (1 - p) / m + z * z / (4 * m * m)) ** 0.5); d = 1 + z * z / m
    return (100 * (c - h) / d, 100 * (c + h) / d)

print("batch  papers built  word-uses  wrong-words papers-with stopped artefacts | LaTeX warns and builds: ref cite dup any")
for tag, n in list(per.items()) + [("all", tot)]:
    print(f"{tag:6s} {n['papers']:6d} {n['built']:5d} {n['uses']:9d} {n['wrong words']:11d} {n['papers with a wrong word']:10d} {n['stopped']:7d} {n['artefact']:9d} | {n['warn ref']:4d} {n['warn cite']:4d} {n['warn dup']:4d} {n['warn any']:4d}")
b = tot["built"]; lo, hi = wilson(tot["papers with a wrong word"], b)
print(f"papers LaTeX builds without error: {b} of {tot['papers']}")
print(f"papers with at least one wrong word, by LaTeX's counter: {tot['papers with a wrong word']} of {b} ({100 * tot['papers with a wrong word'] / b:.1f}%, Wilson {lo:.1f}% to {hi:.1f}%)")
lo, hi = wilson(tot["warn any"], b)
print(f"papers LaTeX warns about and builds (an unresolved reference or citation, or a label defined twice): {tot['warn any']} of {b} ({100 * tot['warn any'] / b:.1f}%, Wilson {lo:.1f}% to {hi:.1f}%)")
print(f"   an unresolved reference: {tot['warn ref']}; an unresolved citation: {tot['warn cite']}; a label defined twice: {tot['warn dup']}")
real = [r for r in rows if not r["floats_only"]]
print(f"words that disagree with LaTeX's counter: {tot['wrong words']}; set apart as artefacts of the anchor: {tot['artefact']}")
for kind in ("wrong word", "wrong number"):
    K = [r for r in real if r["kind"] == kind]; lo, hi = wilson(len({r["paper"] for r in K}), b)
    print(f"{kind}: {len(K)} in {len({r['paper'] for r in K})} papers ({100 * len({r['paper'] for r in K}) / b:.1f}% of the built papers, Wilson {lo:.1f}% to {hi:.1f}%); the measured build stops {sum(r['stopped'] for r in K)}")
    for why, c in collections.Counter(r["why"] for r in K if not r["stopped"]).most_common(): print(f"   not stopped, {why}: {c}")
    six7 = [r for r in K if r["batch"] in ("six", "seven")]
    print(f"   in batches six and seven: {len(six7)}, stopped {sum(r['stopped'] for r in six7)}")
for r in real: print(f"   {r['batch']:5s} {r['paper']} {r['name']}: \"{r['word']}\" before a label LaTeX anchors at {r['anchor']}; {r['kind']}; {r['why']}")
shutil.rmtree(WORK, ignore_errors=True)

#!/usr/bin/env python3
"""The honest competitor of the word check: a script run after the build that pairs every entity word before a
\\ref with the counter LaTeX's .aux records for the label. Batches six and seven. Additional, not registered
(2026-12-03).

It can run only where LaTeX builds the paper without errors within the time limit (L1-latex-log/out). There, over
the files ExactTeX converted, every `\\ref{x}` with an entity word before it is paired with the anchor of x in the
.aux. The script reports a wrong word when the class the word names differs from the class of the anchor's counter
(appendix counts as section, as in arbiter.py). Words are taken at three widths:
  strict   the check's own vocabulary: capitalised, directly before the reference or parted by a space or ties;
  loose    the same words in any letter case, and with a line break allowed between word and reference;
  chapter  "Chapter"/"Chap." before the reference (the check has no such word).
For each wrong word the script reports: whether ExactTeX stopped it (error XT1020 on that name in A1-adopt/out), and
whether the paper's .aux holds an anchor for floats alone (then the anchor beside a heading or an equation is that
of the last float, and the script's report is an artefact of the anchor, class_diff_b67.py).
It also counts what a post-build script cannot see: the errors of the check in papers LaTeX does not build cleanly.

Usage: python3 aux_script_b67.py > aux_script_b67.out
"""
import collections, csv, json, re, statistics
from pathlib import Path

X = Path(__file__).resolve().parents[1]
WORDS = {"figure": "figure", "figures": "figure", "fig.": "figure", "figs.": "figure", "table": "table", "tables": "table", "tab.": "table",
         "section": "section", "sections": "section", "sec.": "section", "equation": "equation", "equations": "equation", "eq.": "equation",
         "algorithm": "algorithm", "algorithms": "algorithm", "alg.": "algorithm", "appendix": "section", "appendices": "section"}
FAMILY = {"figure": "figure", "subfigure": "figure", "table": "table", "subtable": "table", "section": "section", "subsection": "section",
          "subsubsection": "section", "paragraph": "section", "chapter": "section", "part": "section", "appendix": "section",
          "equation": "equation", "algorithm": "algorithm", "algocf": "algorithm", "ALC@unique": "algorithm", "ALG@line": "algorithm"}
ALT = "|".join(re.escape(w) for w in sorted(WORDS, key=len, reverse=True))
RX_LOOSE = re.compile(r"(?<![A-Za-z])(" + ALT + r")(?:[ \t]*\n?[ \t]*|~+)\\ref\{([^{}]+)\}", re.I)
RX_STRICT = re.compile(r"(?<![A-Za-z])(" + "|".join(re.escape(w.capitalize()) for w in sorted(WORDS, key=len, reverse=True)) + r")(?: ?|~+)\\ref\{([^{}]+)\}")
RX_CHAPTER = re.compile(r"(?<![A-Za-z])(Chapters?|Chap\.)(?:[ \t]*\n?[ \t]*|~+)\\ref\{([^{}]+)\}", re.I)
RX_BARE = re.compile(r"\\ref\{([^{}]+)\}"); RX_EQREF = re.compile(r"\\eqref\{([^{}]+)\}")
nocomment = lambda s: re.sub(r"(?<!\\)%.*", "", s)


def family(anchor):
    c = anchor.split(".")[0].rstrip("*"); return FAMILY.get(c)


n = collections.Counter(); wrong = []; secs = []; unbuilt_errors = collections.Counter()
for corpus in ("corpus-6", "corpus-7"):
    C = X / corpus
    verdict = {r["item"]: r["verdict"] for r in csv.DictReader(open(C / "classification" / "reader-a.csv"))}
    if (C / "classification" / "settled.csv").exists():
        for r in csv.DictReader(open(C / "classification" / "settled.csv")): verdict[r["item"]] = r.get("label") or verdict[r["item"]]
    judged = {(r["paper"], r["code"], r["name"]): verdict.get(r["item"]) for r in csv.DictReader(open(C / "classification" / "key.csv"))}
    for p in sorted((C / "A1-adopt" / "out").glob("*.json")):
        d = json.load(open(p)); pid = d["paper"]; lp = C / "L1-latex-log" / "out" / f"{pid}.json"
        L = json.load(open(lp)) if lp.exists() else None
        if L and isinstance(L.get("secs"), (int, float)) and L.get("pdf"): secs.append(L["secs"])
        built = bool(L and L["pdf"] and not L["latex_errors"] and L.get("exit") != "timeout")
        n["papers"] += 1; n["papers built cleanly"] += built
        errs = {(e["code"], e.get("name") or "") for e in d.get("errors", [])}
        if not built:
            for code, name in errs:
                v = judged.get((pid, code, name)); unbuilt_errors[(code, v)] += 1; unbuilt_errors[("all", v)] += 1
            continue
        src = C / "papers" / pid; aux = L["aux_labels"]
        text = "\n".join(nocomment((src / f["file"]).read_text(encoding="latin-1")) for f in d.get("files") or [] if (src / f["file"]).exists())
        floats_only = not any(v.split(".")[0].rstrip("*") in ("section", "subsection", "subsubsection", "equation", "appendix", "chapter") for v in aux.values())
        strict = {(m.start(2), m.group(2)) for m in RX_STRICT.finditer(text)}
        n["references"] += len(RX_BARE.findall(text)); n["eqref"] += len(RX_EQREF.findall(text))
        seen = set()
        for m in RX_LOOSE.finditer(text):
            name = m.group(2); width = "strict" if (m.start(2), name) in strict else "loose"
            n[f"uses {width}"] += 1
            fam = family(aux.get(name, ""))
            if not fam: n[f"uses {width}, no anchor of a known class"] += 1; continue
            n[f"uses {width}, comparable"] += 1
            if WORDS[m.group(1).lower()] != fam and (name, width) not in seen:
                seen.add((name, width))
                wrong.append(dict(corpus=corpus, paper=pid, name=name, word=m.group(1), anchor=aux[name], width=width,
                                  stopped=("XT1020", name) in errs, floats_only=floats_only))
        for m in RX_CHAPTER.finditer(text):
            n["uses chapter"] += 1
            fam = family(aux.get(m.group(2), "")); n["uses chapter, anchor is a section"] += fam == "section"
print(f"papers: {n['papers']}; LaTeX builds without errors within the time limit: {n['papers built cleanly']}")
print(f"median seconds of the LaTeX build (latexmk, papers with a PDF): {statistics.median(secs):.1f}")
print(f"in the built papers: \\ref commands {n['references']}; \\eqref commands {n['eqref']} (not annotated, no word)")
for w in ("strict", "loose"):
    print(f"entity word before \\ref, {w}: {n[f'uses {w}']}; comparable with a counter: {n[f'uses {w}, comparable']}")
print(f"'Chapter' before \\ref: {n['uses chapter']}")
for w in ("strict", "loose"):
    W = [x for x in wrong if x["width"] == w]
    art = [x for x in W if x["floats_only"]]; real = [x for x in W if not x["floats_only"]]
    print(f"wrong words the script reports, {w}: {len(W)} names in {len({x['paper'] for x in W})} papers")
    print(f"   in papers whose .aux anchors floats alone (artefacts of the anchor): {len(art)} in {len({x['paper'] for x in art})} papers")
    print(f"   the others: {len(real)} in {len({x['paper'] for x in real})} papers; ExactTeX stops {sum(x['stopped'] for x in real)}")
    for x in real: print(f"      {x['paper']} {x['name']}: \"{x['word']}\" before a label LaTeX anchors at {x['anchor']}; ExactTeX {'stops it' if x['stopped'] else 'accepts it'}")
print("errors of the check in papers LaTeX does not build cleanly (a post-build script has nothing to read there):")
for (code, v), c in sorted(unbuilt_errors.items(), key=str): print(f"   {code} {v}: {c}")

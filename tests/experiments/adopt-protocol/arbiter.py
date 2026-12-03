#!/usr/bin/env python3
"""ExactTeX's reports against LaTeX's own log and auxiliary files, paper by paper.

Usage: arbiter.py <corpus folder> <output name of run.py> <output name of latex_log.py>

Only the papers LaTeX builds to a PDF with no LaTeX error are compared: after an error the engine
skips material, and a label it skipped is undefined in this build and defined in arXiv's.

  XT1003 (error), XT2004 and XT2006 (advisories): is the name defined in LaTeX's .aux?
      defined      a \\newlabel for it is in the .aux
      undefined    none is, and the log warns that the reference is undefined
      not typeset  none is, and the log has no warning: LaTeX never set the reference
  XT1001: the log must say the label is multiply defined.
  XT1005: the log must say the citation is undefined.
  XT1020 (error) and XT2007 (advisory): the kind of object the check says the label is on, against the
      counter LaTeX numbered it with (the anchor hyperref writes in the .aux). Sections and appendices
      are one family, as in the check. Without hyperref there is no anchor and nothing is judged.

The other way: what LaTeX reports that ExactTeX reports neither as an error nor as an advisory. An
undefined reference counts only when the .aux has no \\newlabel for it.

Citations are not compared in a paper whose shipped biblatex .bbl has another format version than the
installed biblatex expects (3.3, TeX Live 2026): that biblatex refuses the file, and every citation of
the local build is undefined while arXiv's build, with the biblatex the authors used, resolves them
(AMENDMENT-2-6-7.md). Such papers are counted.
Prints the counts and every disagreement."""
import collections, glob, json, re, sys
from pathlib import Path

C = Path(sys.argv[1]).resolve(); A = C / "A1-adopt" / sys.argv[2]; L = C / "L1-latex-log" / sys.argv[3]
FAMILY = {"figure": "figure", "subfigure": "figure", "table": "table", "subtable": "table", "section": "section", "subsection": "section",
          "subsubsection": "section", "paragraph": "section", "chapter": "section", "part": "section", "appendix": "section",
          "equation": "equation", "algorithm": "algorithm", "algocf": "algorithm", "algocfline": "algorithm", "ALC@unique": "algorithm", "ALG@line": "algorithm",
          "lstlisting": "listing", "lstnumber": "listing", "listing": "listing"}
CLASS = re.compile(r"(?:is an?|target is(?: an?)?) ([a-z]+)")
BBL_VERSION = "3.3"
RX_BBL = re.compile(r"biblatex bbl format version ([0-9.]+)")
n = collections.Counter(); out = collections.defaultdict(list)


def stale_biblatex_bbl(paper_dir, main):
    """Whether the main file's folder ships a biblatex .bbl of another format version than the installed one."""
    for bbl in (paper_dir / main).parent.glob("*.bbl"):
        m = RX_BBL.search(bbl.read_text(encoding="latin-1", errors="replace")[:400])
        if m and m.group(1) != BBL_VERSION: return True
    return False

def note(key, pid, name, disagreement):
    n[key] += 1
    if disagreement: out[key].append((pid, name))

for p in sorted(glob.glob(str(A / "*.json"))):
    d = json.load(open(p)); pid = d["paper"]; lp = L / f"{pid}.json"
    if not lp.exists(): n["papers with no LaTeX run"] += 1; continue
    log = json.load(open(lp)); n["papers"] += 1
    if not log["pdf"]: n["papers LaTeX does not build"] += 1; continue
    if log["latex_errors"]: n["papers LaTeX builds with errors (not compared)"] += 1; continue
    n["papers compared"] += 1; aux = log["aux_labels"]; undefined = set(log["undefined_references"]) - set(aux)
    stale = stale_biblatex_bbl(C / "papers" / pid, log["main"])
    if stale: n["papers compared, citations not (a biblatex .bbl of another format version)"] += 1
    reported = collections.defaultdict(set); seen = set()
    for severity, records in (("error", d.get("errors", [])), ("advisory", d.get("advisory_items", []))):
        for r in records:
            code, name = r["code"], r.get("name") or ""
            if (code, name) in seen: continue
            seen.add((code, name))
            if code in ("XT1003", "XT2004", "XT2006"):
                reported["references"].add(name)
                state = "defined" if name in aux else "undefined" if name in undefined else "not typeset"
                note(f"{severity} {code}: LaTeX has the name {state}", pid, name, (severity == "error") != (state == "undefined"))
            elif code == "XT1001":
                reported["twice"].add(name); both = name in log["labels_defined_twice"]
                note(f"error XT1001: LaTeX {'reports it too' if both else 'does not report it'}", pid, name, not both)
            elif code == "XT1005" and stale:
                reported["citations"].add(name); note("error XT1005: not judged (a biblatex .bbl of another format version)", pid, name, False)
            elif code == "XT1005":
                reported["citations"].add(name); both = name in log["undefined_citations"]
                note(f"error XT1005: LaTeX {'reports it too' if both else 'does not report it'}", pid, name, not both)
            elif code in ("XT1020", "XT2007"):
                said = CLASS.search(r.get("message", "")); anchor = aux.get(name, "")
                kind = FAMILY.get(anchor.split(".")[0], anchor.split(".")[0]) if anchor else ""
                if not said or not kind: note(f"{severity} {code}: no anchor in the .aux, not judged", pid, name, False); continue
                mine = FAMILY.get(said.group(1), said.group(1))
                note(f"{severity} {code}: LaTeX's counter {'agrees with' if mine == kind else 'differs from'} the kind the check gave", pid, f"{name} (check: {mine}; LaTeX: {anchor})", mine != kind)
    unavailable = bool((d.get("advisories") or {}).get("XT2001"))
    for kind, names, mine in (("an undefined reference", undefined, reported["references"]), ("a label defined twice", log["labels_defined_twice"], reported["twice"]),
                              ("an undefined citation", [] if stale else log["undefined_citations"], reported["citations"])):
        for name in sorted(set(names) - mine):
            if "@" in name: continue
            why = ", and the check says the bibliography is unavailable (XT2001)" if kind == "an undefined citation" and unavailable else ""
            note(f"LaTeX only: {kind}{why}", pid, name, True)
for k, v in sorted(n.items()): print(f"{v:5d}  {k}")
for k, items in sorted(out.items()):
    papers = collections.Counter(p for p, _ in items)
    print(f"\n{k}: {len(items)} in {len(papers)} papers")
    for p, c in papers.most_common(12): print(f"    {p}: {c}  e.g. {[x for q, x in items if q == p][:4]}")

# Batch six: results

Run 2026-12-02T21:49Z, once, by `../adopt-protocol/run-batch.sh corpus-6` (log `run-batch.log`).
Registered in `../adopt-protocol/PREREG-6-7.md` (SHA-256 62e2d3ef…5748, public in the compiler's
repository at 20:30:54Z; the download began at 20:31:23Z), `AMENDMENT-1-6-7.md` (21:09Z) and
`AMENDMENT-2-6-7.md` (22:00Z, before the arbiter read this batch). Compiler `f34d31d`. Every figure below
is printed by `score_batch.py` (`score.out`), `arbiter.py` (`arbiter.out`) or `planted_summary.py`.

## The batch

Two hundred arXiv papers from the week 07-23 of the public draw; no further week was needed. None was
met in an earlier batch. 80 computer science, 31 mathematics, 30 physics, 20 biology, 18 economics,
15 statistics, 6 electrical engineering; 69 document classes.

## The registered result

| | |
|---|---|
| Files renamed and not annotated: no diagnostic, emitted byte for byte | 577 of 577 |
| Files converted by `xtex adopt` | 405 of 405, in 200 papers |
| Emitted files, after the check passed | 321 identical, 25 identical but for the extension an import writes |
| Papers refused | 18 of 200 |
| Distinct errors | 24 |
| a defect of the published paper (both readers) | 23, in 18 papers |
| **a false positive of the compiler** | **1, in 1 paper** |
| errors with a code outside the brief | 0 |
| Distinct advisories naming an identifier or key | 19 |
| a defect the build is not stopped for | 9, in 6 papers |
| the document is right | 10, in 3 papers |

Share of distinct errors that are defects: 23 of 24, 95.8% (Wilson 95% interval 79.8% to 99.3%).

The two readers (the `opus` and `sonnet` models of the session's agent tool) labelled 43 items and agree
on 42 (Cohen's kappa 0.94). The one split is item 13 (arXiv 2406.18531, `alg:NGSC`, an advisory): reader a
"not a defect", reader b "defect". Settled "defect" in `classification/settled.csv`: the `\label` is in
a `figure*` (SBM.tex:226-271), LaTeX numbers it with the figure counter (`figure.caption.1` in the
`.aux`), and the brief defines the defect by the kind of object the label is attached to; both readers
called item 10, a figure holding a grid laid out as a table, a defect on the same ground.

### The false positive

arXiv 1607.08116 declares `\label{PCM}` twice, on an equation and on a table (a real defect, reported as
`XT1001` and labelled so by both readers). The text writes "Tab.\ref{PCM}". LaTeX keeps the last
definition, the table, so the word is right. The check gives the name the class of its first
declaration, the equation, and reports `XT1020`. LaTeX's own `.aux` says the same as the readers
(`table.5`). The paper is refused in any case, for the duplicate.

### The defects among the advisories

Eight are a prefix against the class (`XT2007`): four names `eq:` on subsections in arXiv 1807.08932,
`fig:` on a table (arXiv 1702.04164), `tab:` on a figure (arXiv 2003.02567), `sec:` on a figure (arXiv
2502.10094) and `alg:` on a figure (arXiv 2406.18531). Where LaTeX writes an anchor, it names the same
kind of object as the check. One is
`XT2006` in arXiv 2207.10772: a label taken from an external document whose `.aux` is not in the bundle;
LaTeX leaves it undefined.

### The advisories on correct documents

Seven are `XT2004` in arXiv 1806.02245, where every label is written `\label {eq:…}` with a space before
the brace. TeX accepts it; the check does not read it as a `\label`, finds the name written elsewhere and
reports an advisory. Three are `XT2005`: a key that differs only in case from an entry, which BibTeX
matches (arXiv 2508.07708, two keys; arXiv 1401.8008, one).

## Against the prediction

- Transport, every file byte-identical and clean: held, 577 of 577.
- Every paper converted: held, 200 of 200.
- False positives of the compiler in 0 to 2 papers: held, 1 paper. It is a cause the 1,000 earlier
  papers had not shown.
- No error with a code outside the brief: held.
- Defects stopped, 18 to 40 distinct in 12 to 25 papers: held, 23 in 18.
- Defects among the advisories, 0 to 4: **not held**, 9.

## LaTeX's own log and `.aux` (amendments 1 and 2)

LaTeX builds 196 papers to a PDF; 29 of them with LaTeX errors, so 167 are compared.

| What ExactTeX reports | Items | LaTeX agrees |
|---|---|---|
| Error `XT1001` (declared twice) | 14 | 14 |
| Error `XT1005` (key in no bibliography) | 3 | 3 |
| Error `XT1020`, the kind of object | 4 | 3; the fourth is the false positive above |
| Advisory `XT2004` (name written elsewhere) | 7 | the name is defined, 7 |
| Advisory `XT2006` | 1 | the name is undefined |
| Advisory `XT2007`, the kind of object | 7 | 7 |

What LaTeX reports that ExactTeX reports neither as an error nor as an advisory, read paper by paper:

- 7 labels defined twice in 3 papers: in display mathematics or `align` (arXiv 2107.13894, 1601.07236),
  where `xtex adopt` leaves the `\label`, or defined through a macro (arXiv 1907.08820). The check
  compares declarations an author annotated; it does not compare two `\label` commands left as LaTeX.
- 9 undefined references in 3 papers: 7 in arXiv 1907.08906, written `\label[constr]{…}` (an optional
  argument the converter leaves) and referred to inside `\tag{…}`; `LastBibItem` and `LastPage`, labels a
  package writes, in two papers.
- 95 undefined citations in 4 papers: 88 in arXiv 2108.06686, whose shipped revtex `.bbl` holds 100 of
  the 102 cited keys, so the count is an artefact of the local build whose cause is not settled; 5 in
  arXiv 2406.15667, cited with `\citeauthor` and `\citeyear`, which are not among the citation commands
  the language checks; 1 in arXiv 2301.03714 with `\citealp`, likewise; 1 in arXiv 2306.11232 inside a
  command's argument, where the converter writes no annotation.

Every one of these is in text the converter left as LaTeX. None is a refusal.

## Planted defects (amendment 1)

The first 80 papers of the manifest. Nine are left out because the check refuses them as adopted, so a
plant there would be read against a refusal; 71 carry plants. LaTeX builds 69 of them to a PDF, and
`latexmk -Werror` refuses 18 of those before anything is planted. Printed by `planted_summary.py`
(`planted.out`).

| Planted defect | Plants | ExactTeX stops | ExactTeX reports | Naive checker | Plants where LaTeX builds | latexmk -Werror |
|---|---|---|---|---|---|---|
| Reference to nothing | 60 | 58 (97%) | 58 (97%) | 60 (100%) | 59 | 57 (97%) |
| Citation key in no bibliography | 70 | 70 (100%) | 70 (100%) | 70 (100%) | 68 | 67 (99%) |
| Identifier declared twice | 62 | 62 (100%) | 62 (100%) | 62 (100%) | 60 | 60 (100%) |
| Name against its object (prefix) | 38 | 0 (0%) | 38 (100%) | 38 (100%) | 38 | 0 (0%) |
| Name against its object (prose word) | 56 | 52 (93%) | 52 (93%) | 54 (96%) | 55 | 0 (0%) |
| Figure file missing | 70 | 70 (100%) | 70 (100%) | no such check | 68 | 67 (99%) |
| Length with an invalid unit | 61 | 61 (100%) | 61 (100%) | no such check | 59 | 58 (98%) |

Against the prediction: every ExactTeX figure is within five points of the development subsample, held;
the prefix row is stopped in no case and reported in every case, held; `latexmk -Werror` refuses no
plant of either row of a name against its object, held.

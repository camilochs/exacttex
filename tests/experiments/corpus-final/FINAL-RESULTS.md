# The final batch: results

Run 2026-12-02T17:39Z to 17:40Z, once, by `run-final.sh` (log `run-final.log`). Registered in
`PREREG.md` (SHA-256 7c32ccd9…dee7b, quoted in the compiler's repository before the draw) with
`AMENDMENT-1.md` (the compiler, e1a71cf), `AMENDMENT-2.md` (a description corrected) and
`AMENDMENT-3.md` (how a record gets its class), all written before the run. Every figure below is
printed by `score.py` from `classification/` and `E2-annotation-cost/out/`.

## The batch

Two hundred arXiv papers from the week drawn by the lottery, 12-24 (`draw.out`); no second week was
needed (`harvest-weeks.log`). None was met in an earlier round. 80 computer science, 33 physics, 31
mathematics, 19 biology, 15 economics, 14 statistics, 8 electrical engineering; 76 document classes.

## Results

| | |
|---|---|
| Files renamed and not annotated: clean and byte-identical | 850 of 850 |
| Papers annotated by the mechanical ramp | 200, none failed |
| Error records | 208, in 33 papers |
| A defect of the published paper | 49 records, 23 identifiers, 17 papers |
| An annotation the ramp wrote where none is read | 96 records, 71 identifiers, 14 papers |
| A fault of the harness | 1 record |
| **A false positive of the compiler** | **62 records, 54 identifiers, 2 papers** |

The two readers (the `opus` and `sonnet` models of the session's agent tool on 2026-12-02; the
environment lists Claude Opus 5.5 and Claude Sonnet 5.5 as current) labelled 149 items each and agree
on 148 (Cohen's kappa 0.97). The one split is `fig:CoMem_HumanPancreas` in arXiv 2501.11760: line 562
of `new.tex` writes "Table \ref{fig:CoMem_HumanPancreas}c" and the label is on a `figure*`. It is
settled as a defect and counted in the defects above (48 records before it, 49 with it).

The defects by kind (identifiers): 14 declared twice, 5 word against the object, 2 prefix against the
object, 2 citation keys in no bibliography.

## The compiler's false positives

Both are in the compiler as frozen, and neither had appeared in the 600 papers of the rounds.

| Paper | Records | Cause |
|---|---|---|
| arXiv 2412.18030 | 49 (`XT1005`, 45 keys) | Entry 37 of the paper's own bibliography holds `\href{https://…/A%20Stochastic%20Model…pdf}{…}`. The scanner reads `%` as a comment, the address never closes, recognition stops, and the 45 entries after it are not read. The bibliography is still reported as complete. The build before the last change (428f482) does the same. |
| arXiv 2305.00349 | 13 (`XT1003`, 9 names) | The paper loads the labels of its web appendix with the `xr` package (`\externaldocument{WebAppendix}`, with `WebAppendix.aux` shipped). The check does not read them. |

Per paper: 2 of 200 annotated papers are refused for a reason that is the compiler's, 1.0% (Wilson
95% interval 0.3% to 3.6%). Per record: 62, of which 49 come from one line of one paper.

## Against the prediction

- Transport, every file byte-identical and clean: held, 850 of 850.
- Compiler false positives between 0 and 4 records: **not held**, 62 records in 2 papers.
- Defects between 35 and 80 records in 12 to 25 papers: held, 49 in 17.

## The supplement: the frozen build on rounds 1 to 3

`classification-supplement/` holds the 15 errors of rounds 1 to 3 under the frozen build that no reader
of those rounds had labelled. The two readers agree on 13. The two splits are the same case twice
(arXiv 2006.01958, `epsilondelta` and `hardness2`): the second `\label` of each stands inside
`\nop{…}`, and line 26 of the source defines `\newcommand{\nop}[1]{}`, so LaTeX never sees it. Both
are settled as not a defect.

| Round | Items | Defect | Harness (import) | Compiler false positive |
|---|---|---|---|---|
| 1 | 3 | 2 (`eq:placeholder_label`, `CapDun07`) | 0 | 1 (`sec:testc-minim`, arXiv 2212.14779: the second label is inside `\hide{…}`, defined as `\newcommand{\hide}[1]{}`) |
| 2 | 2 | 2 (`fig:f10`, `hauert2007via`) | 0 | 0 |
| 3 | 10 | 0 | 8 | 2 (arXiv 2006.01958, above) |

So on the 600 papers of the rounds the frozen build leaves **3 compiler false-positive records in 2
papers**, one cause: a `\label` inside the argument of a macro the document defines to discard its
argument, reported as a second declaration (`XT1001`). These errors arise after the last turn of the
ramp's loop, were in no record, and had been counted as zero. That count was wrong.

## What is done with this

The registered result is the table above and is not changed by anything that follows. The three
causes are fixed afterwards (issues in the compiler's repository) and a confirmation batch, from the
next week of the same draw (04-30), is read once by the compiler that holds the fixes. It is
registered in `../corpus-confirm/` before any paper of it is downloaded, and reported beside this one.

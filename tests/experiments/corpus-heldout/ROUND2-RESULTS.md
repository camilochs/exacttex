# Round 2: two hundred papers the compiler had never been run on

Run 2026-12-02. Batch: 200 arXiv papers (weeks of 09-10 and 06-15), 836 `.tex` files, 67 document
classes, 80 computer science, 33 physics, 30 mathematics, 20 biology, 20 statistics, 15 engineering,
2 economics; none shared with round 1. Frozen build: 25a047b. Runners copied unchanged from round 1
(same SHA-256). Every first-pass error record classified blind by two independent readers under the
brief of `../corpus-200/X7-same-sites/READER-BRIEF.md`: 212 identifiers, the readers agree on all 212
(Cohen's kappa 1.00). `R2-classification/score.py`.

## On the frozen build (25a047b)

| | Round 1 after its fixes | Round 2 |
|---|---|---|
| Files renamed and not annotated: clean and byte-identical | 647 of 647 | 835 of 836 |
| First-pass error records after the ramp | 129 | 478 |
| Defects of the published papers | 62 records, 29 identifiers, 21 papers | 67 records, 30 identifiers, 15 papers |
| From an `@id` the ramp wrote where none is read | 53 | 121 |
| **Compiler false positives** | **0** | **290 records, 97 identifiers, 10 papers** |

The defects found in round 2: 26 duplicated identifiers, 1 reference to a label declared nowhere,
2 prefixes against the object, 1 prose word against the object.

## What the false positives were, and what was done

| Cause | Records | Fix |
|---|---|---|
| A file not transported: the parameter text of `\def\pgfoo@id(#1){` read as an `@id(` token | 1 file | PR #234 |
| A label declared by a command other than `\label` (`\Label`, `\nllabel`, `\namedlabel`, `\lab`, `\rtask`) | 253 | PR #236: advisory XT2004 naming the command |
| A `\label` escaped inside a listing body (`@\label{…}@`) | 30 | PR #239: advisory XT2004 |
| A `\label` inside inline math, which LaTeX defines (1 identifier) | 1 | issue #238, in progress |
| An `@id` after `\captionof{algorithm}` inside a figure, classed as a figure (1 identifier, two checks) | 2 | open |
| A figure whose `\figurename` the authors redefined to "Supplemental Table" (2 identifiers) | 4 | open |

The three rows above are the 7 records left; with the 253 and the 30 they make the 290.

After every fix of the round (PRs #234, #236, #239, #240, #243, #244; main 7ca9a5e, 407 tests,
`main-7ca9a5e-run.log`):

| | Round 1 | Round 2 |
|---|---|---|
| Files renamed and not annotated: clean and byte-identical | 647 of 647 | 836 of 836 |
| First-pass error records | 129 | 188 |
| Defects of the published papers (identifiers the readers call defects) | 30 identifiers (29 read in X3, and `eq:placeholder_label`, read in X7), 21 papers | 30 identifiers, 15 papers |
| From an `@id` the ramp wrote where none is read | 53 | 121 |
| Compiler false positives | 0 | 0 |

Round 1 was re-run after each of the sixteen fixes of the two rounds: its files and the
identifiers it reports as defects never changed, except for one real defect gained with PR #230.

## Prediction check (`ROUND2-PREDICTION.md`)

- Transport, every file byte-identical: **failed by one file** of 836.
- Compiler false positives between 3 and 10 records: **failed high**, 290. Two causes account for 283
  of them, and neither occurs in round 1.
- Real defects between 30 and 100 records in 10 to 30 papers: **held**, 67 in 15.
- At least one false positive from a cause not seen in round 1: **held**; every cause is new.

## What it means for the stopping rule

The rule is at most 3 compiler false-positive records per 200 papers. Round 2 is far above it, so
the rounds continue: round 3 (`../corpus-round3/`) runs on the build that holds these fixes.

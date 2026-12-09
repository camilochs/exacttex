# X8: `latexmk -Werror` on the planted defects, and LaTeX's own log on the clean papers

Run 2026-12-02. latexmk 4.87, pdfTeX, TeX Live 2026, `latexmk -pdf -Werror -f -interaction=nonstopmode`.
Eighty papers (E3's subsample), the seven classes and the same plants as X6. Every figure below is
printed by `summarize.py` from `out/rows.jsonl` (`out/summary.txt`). The ExactTeX and naive columns are
X6's rows for the same plants (build c69bd22).

## What it shows

**1. The class LaTeX cannot see is the one ExactTeX adds.** A name used against its object ("Figure"
before a table, a `tab:` name on a figure) is planted 91 times in the papers latexmk builds. latexmk
refuses none; ExactTeX refuses 89. Nothing in LaTeX's log says the word is wrong.

**2. For a missing reference, key or a duplicate, `latexmk -Werror` is as good as ExactTeX or better.**

| Planted defect | Plants | latexmk -Werror | ExactTeX | Naive checker |
|---|---|---|---|---|
| Reference to nothing | 64 | 63 (98%) | 61 (95%) | 64 (100%) |
| Citation key in no bibliography | 70 | 70 (100%) | 36 (51%) | 70 (100%) |
| Identifier declared twice | 70 | 68 (97%) | 70 (100%) | 69 (99%) |
| Name against its object (prefix) | 34 | 0 (0%) | 34 (100%) | 34 (100%) |
| Name against its object (prose word) | 57 | 0 (0%) | 55 (96%) | 55 (96%) |
| Figure file missing | 73 | 73 (100%) | 72 (99%) | no such check |
| Length with an invalid unit | 65 | 65 (100%) | 64 (98%) | no such check |

ExactTeX's 51% on citation keys has one cause. Where the paper ships a `.bib` or writes its list by
hand, ExactTeX refuses 36 of 36 planted keys. The 34 it misses are in papers that ship only the `.bbl`
(31) or whose bibliography it cannot read for another reason (3): build c69bd22, like the frozen
428f482, does not take a `.bbl` as the list of keys, reports the bibliography as unavailable and
judges no citation. LaTeX reads the `.bbl`, so latexmk sees the planted key.

**3. On published sources the gate is already closed.** 73 of the 80 clean sources build here to a
PDF. On 29 of those 73, `latexmk -Werror` exits non-zero before anything is planted: 16 carry a
reference, citation or label warning and 16 a LaTeX error the build passes over. A team that turns
the flag on meets it on four papers in ten.

**4. LaTeX's own log agrees with the blind readers on every ExactTeX record.** In the 73 papers,
ExactTeX's first pass (frozen build 428f482) has 28 records of these three kinds. The 7 the readers
of X3 called defects are all in LaTeX's log; the 21 they called "not a defect" (an annotation the
ramp wrote where none is read) are all absent from it. This is the check against LaTeX's log that
four sources asked for, and a third arbiter for labels given by two model readers.

**5. What LaTeX's log reports and the annotated twin does not.** Seven duplicated labels and five
undefined references, in files or places the mechanical ramp left as LaTeX: for each of the seven
labels the source holds the `\label` twice and the twin holds no `@id`; the five references are in a
file the ramp did not convert. They are not annotated, so they are not checked: the same rule that
lets every unannotated file pass. Also 202 undefined
citations: 163 in papers that ship no `.bib` (ExactTeX says the bibliography is unavailable, an
advisory), 39 in one paper whose BibTeX run fails here on the class files it ships.

**6. Cost.** A latexmk build that writes a PDF takes 2.8 s (median; mean 4.3 s, longest 38.6 s) and
needs a working TeX installation with the paper's classes: 7 of 80 sources did not build here.

## Against the prediction

Held: 73 papers build (55 to 75 predicted); 98%, 100% and 97% on the first three classes (95% or more);
100% on the missing figure and the invalid unit; 0 on both forms of name against object. Not held: the
published source exits non-zero under `-Werror` in 29 papers, where 5 to 15 were predicted.

The three plants latexmk is not credited with: one reference the build never reaches (exit 0), and two
duplicates it refuses without naming the label (one class prints "There were multiply-defined labels").
Under a rule that credits any refusal, the third row is 70 of 70.

## What the paper may say

- An existing tool refuses a build for an undefined reference, an undefined citation and a duplicated
  label, after TeX has run. ExactTeX refuses for those before TeX runs, and for a class no log reports.
- Not "ExactTeX finds more": on real duplicates in these papers LaTeX's log lists 12 and the annotated
  twin 5. What is checked is what is annotated.

# Round 3: two hundred more papers the compiler had never been run on

Run 2026-12-02. Batch: 200 arXiv papers (week of 11-05), 687 `.tex` files, 73 document classes; 81
computer science, 31 physics, 30 mathematics, 21 biology, 18 statistics, 13 economics, 6 engineering;
none shared with rounds 1 and 2. Frozen build: 7ca9a5e (`PREREG.md`). Runners and readers' brief are
byte-identical copies of round 1's. Every first-pass error record of the five name checks was
classified blind by two independent readers: 97 identifiers, they agree on 96 (Cohen's kappa 0.98).
The one they split on is settled from the source: `table:3gauss` is a defect (arXiv 1910.00707, line
164 writes "(Fig.~\ref{table:3gauss}" and the label is on a table).

## Result

| | Round 1 | Round 2 | Round 3 |
|---|---|---|---|
| Build | 7ed9eb1, then its fixes | 25a047b | 7ca9a5e |
| Files renamed and not annotated: clean and byte-identical | 647 of 647 | 835 of 836 | 687 of 687 |
| First-pass error records after the ramp | 136 | 478 | 158 |
| Defects of the published papers | 62 records, 21 papers | 67 records, 15 papers | 53 records, 31 identifiers, 20 papers |
| From the ramp: an `@id` written where none is read | 53 | 121 | 96 |
| From the harness: an `@import` the ramp wrote to a file it did not create | 0 | 0 | 8 |
| **Compiler false positives, before the round's fixes** | **21** | **290** | **1** |

The defects of round 3: 40 records of a duplicated identifier, 10 of a prose word against the
object, 2 of a prefix against the object, 1 of a citation key in no bibliography.

No reference to a label was called undeclared except where the ramp had removed the label itself
(96 records, each with an advisory naming the cause): the class that produced 285 false records in
round 2 produced none in round 3.

## The one false positive

arXiv 2410.14383 cites `bettiniHeterogeneousMultiRobotReinforcement2023`; its `references.bib`
defines `bettiniHeterogeneousMultirobotReinforcement2023`. The two differ in the case of one letter.
The document uses BibTeX, which matches keys without regard to case: the citation resolves (checked
on a two-line document with BibTeX 0.99e, which prints "[1]"). The compiler compares keys exactly and
reports XT1005. Under Biber the same pair would be a defect, so the fix must depend on which
processor the document declares.

## The eight harness records

`XT1009` (an import path does not resolve), read by one reader, not blind: in arXiv 1611.02007 the
harvester took `attic/acl2016.tex`, an abandoned draft, as the root, and its `\input{input/…}` paths
resolve only from the top directory; in arXiv 1611.03313 the root sits in a folder whose name holds a
space, and the ramp wrote `@import("definitions.xtex")` without creating that file. Neither is a
claim of the compiler about the document: the import it was handed does not exist.

## Prediction check (`PREREG.md`)

- Transport, every file byte-identical or at most one that is not: **held**, 687 of 687.
- Compiler false positives between 2 and 15 records, from causes not seen before: **below the range**,
  1 record; its cause is new.

## The stopping rule

At most 3 compiler false-positive records per 200 papers: **met**. The improvement rounds end here.
What remains is the final exam: the known false positive is fixed, the compiler is frozen, one more
batch that no tool has read is harvested from a week drawn by a published lottery, and it is run once.

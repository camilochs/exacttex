# Held-out corpus: what is fixed before anything is measured

Written 2026-12-02T10:14Z, before the first paper was downloaded.

## Why this corpus exists

The two hundred papers of `../corpus-200/` are the development set: six compiler defects were found
in them and fixed on 2026-12-02 (PRs #214, #216, #218, #220, #222, #224 of camilochs/exacttex), and
the annotation ramp and the classification rules were written against them. A false-positive count
measured on those papers after those fixes is an in-sample number. This corpus is the test set.

## What the harvester does

`harvest.py` is the harvester of `../corpus-200/` with three changes, all in its header: the week
sampled in each year starts on 09-10 (the first campaign: 03-04), every paper the first campaign
accepted or refused is refused, and the manifest marks the source as `heldout-2026-12`. Same fields,
year list, licences (CC BY, CC BY-SA, CC0), quotas, class cap and target (200).

## The rule

Nothing but the harvester reads these papers until `FREEZE.md` exists in this folder. `FREEZE.md`
will name, by commit or file hash, the compiler build, the ramp, the naive checker, the planting
code, the classification protocol for the readers, and the predictions. After it is written, each
of those runs once on this corpus, and no number from this corpus is used to change any of them. A
defect found here is reported as found here; a fix for it does not change the reported numbers.

## What will be reported from this corpus

Transport (files byte-identical, diagnostics on unannotated files); first-pass error records after
the ramp, every one classified blind by two independent readers (no sampling); the same for every
error of the naive checker and of texlab; all three restricted to the sites the ramp annotated; and
recall on planted defects.

## Amendment, 2026-12-02T10:16Z: this batch is improvement round 2, not the test set

Decided by the director while the harvest was running and before any tool had read a paper of this
batch. The compiler is meant to improve with every batch of papers it meets; reporting a final
number needs a batch it has never met. So the two uses are separated:

- **Improvement rounds.** Round 1 is `../corpus-200/` (21 compiler false positives found, 20 fixed).
  Round 2 is this batch: the compiler at c69bd22 runs on it as it is, every error record is
  classified blind by two readers, and every compiler false positive found is fixed.
- **Stopping rule.** Rounds continue until one yields at most 3 compiler false-positive records per
  200 papers. The count of each round is reported in the paper as the saturation curve.
- **The test set.** One last batch, harvested after the last fix from a third week of each year,
  run once on the frozen compiler under the rule above ("The rule"), and reported. It is not this batch.

The rule "nothing but the harvester reads these papers until `FREEZE.md` exists" now applies to
that last batch. For this round the build is fixed in advance instead: c69bd22, unchanged, for the
first pass; the prediction is written in `ROUND2-PREDICTION.md` before that pass runs.

## Note, 2026-12-02T10:38Z: the first window gave 100 papers

The week of 09-10 yielded 100 accepted papers (78 computer science, 8 mathematics, 6 physics, 5
engineering, 2 biology, 1 statistics; 35 document classes; 413 .tex files; none shared with round 1):
the pool of openly licensed candidates outside computer science ran out. The harvester is run again
on the week of 06-15 with the same rules, to reach 200 and widen the fields. No tool has read any
paper of this batch yet. The stopping rule is a rate: at most 1.5 compiler false-positive records
per 100 papers.

## Note, 2026-12-02T11:29Z: the batch is complete and the build for round 2 is 25a047b

Two hundred papers accepted (weeks of 09-10 and 06-15), none shared with round 1. No tool but the
harvester has read them. Since the amendment above, four more fixes were merged into the compiler
(PRs #226, #229, #230, #232): each came from round 1 or from checking the paper's formal section
against the code, none from this batch. Round 2 therefore runs on main at 25a047b
(`../corpus-200/bin/xtex-25a047b`, 402 tests), not on c69bd22. The ramp (`E2-annotation-cost/run.py`)
and the transport runner (`E1-specificity/run.py`) are copied unchanged from round 1.
`ROUND2-PREDICTION.md` stands as written.

# Final exam: what is fixed before anything is measured

Written 2026-12-02, before the week of the batch is drawn and before a paper of it is downloaded.

Three improvement rounds, two hundred never-seen arXiv papers each, were used to find and fix defects
of the compiler (`../corpus-200`, `../corpus-heldout`, `../corpus-round3`). Compiler false-positive
records per round, on the build each round was run with: 21, 290, 1. The stopping rule (at most 3 per
200 papers) was met in round 3. This batch is the examination: one more never-seen batch, the compiler
frozen, run once. Its figures are the ones reported as the result; nothing found in it changes them.

## What is frozen

| Item | Value |
|---|---|
| Compiler | camilochs/exacttex, commit `428f48268e539d48c2950bbf38dc7193fb110d85` (main after PR #252) |
| Binary | `../corpus-200/bin/xtex-428f482`, built from `git archive` of that commit; SHA-256 `b037e060eeec2038b23fec6e3c2362f8a28b10ebb56d7f663f6e3aa4fc0b47b4` |
| Harvester | `harvest.py`; SHA-256 `35b627f2223e435e0bde2cb289a49107e91f150a03b47a107dd634e4002b5caf`. Round 3's with three constants changed: the week comes from the lottery, round 3's papers are refused too, the source tag |
| Lottery | `draw.py`; SHA-256 `aaeb3d86f516eb98bea4be10b4a5372f47db55f1347a63cd89f4f0574b864daa` |
| Transport runner | `E1-specificity/run.py`; SHA-256 `f10893bb2479dcf9343b8d16b369426a6a5c50f0a7aeeaa4da8d045e1957c1ac`, the same bytes as round 1's |
| Ramp runner | `E2-annotation-cost/run.py`; SHA-256 `5e5d9f928240e8e33a4dc098833c87e36fd3180145b38f8f3355ed5dd00aada7`, the same bytes as round 1's |
| Readers' brief | `../corpus-200/X7-same-sites/READER-BRIEF.md`; SHA-256 `ed7e698a49025b4fd60f302fb147982ea9ebcbfa3079f1c8e80931769873632e` |

On rounds 1 to 3 this binary gives 2,170 of 2,170 files not annotated clean and byte-identical, and
129, 188 and 157 first-pass error records, none of them a compiler false positive under the readers'
labels of each round (`../corpus-round3/FIX250-PREDICTION.md`; the binary measured there, 33d7d64, has
the same SHA-256).

## The batch

Two hundred papers, the strata and licence rules of round 1, never read by any tool of this project:
every paper a round accepted or refused is refused. The week is drawn, not chosen. The rule is
published in the compiler's repository (`tests/corpus/final-batch.md`) before the draw, with the time
of the pulse of the NIST Randomness Beacon that decides it; `draw.py` turns that pulse into an order of
the 22 candidate weeks. The first week is harvested; the next ones only if the batch is short of two
hundred, in that order.

## The run

1. `harvest.py` until two hundred papers are accepted. No other tool reads a paper before step 2.
2. `E1-specificity/run.py`: every file renamed, checked and built with no annotation.
3. `E2-annotation-cost/run.py`: the mechanical ramp, then the check.
4. Every first-pass error record goes to two independent readers who do not see the compiler's code,
   each other's labels or these predictions. They label under the brief above. A disagreement is
   settled by reading the source, and is reported.

Each step runs once. A run a fault of the machine interrupts (the disk filled once today) is repeated
whole on the same batch, and the interruption is reported. No compiler change after 428f482 and no
change to a runner enters a reported number. Defects of the compiler this batch shows are reported as
found and fixed afterwards, outside the result.

## What is reported

- Transport: files clean and byte-identical, of all files.
- First-pass error records, each in one class: a defect of the published paper; an annotation the ramp
  wrote where none is read; a fault of the harness; a false positive of the compiler. With the number
  of papers and of distinct identifiers in each class, and the readers' agreement.

## Prediction

- Transport: every file byte-identical and clean, or at most one that is not.
- Compiler false positives: between 0 and 4 records. Round 3 had 1; a new batch brings idioms the
  three rounds did not.
- Defects of the published papers: between 35 and 80 records, in 12 to 25 papers.

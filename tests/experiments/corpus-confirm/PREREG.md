# Confirmation batch: what is fixed before anything is measured

Written 2026-12-02, after the final batch was read and scored (`../corpus-final/FINAL-RESULTS.md`) and
before any paper of this batch is downloaded.

## Why it exists

The final batch is the registered result and stays as it is: 62 false-positive records of the
compiler in 2 of 200 papers, from two causes, with a third cause found in the earlier rounds by the
same reading. All three were fixed afterwards (compiler issues #261, #262, #263). This batch asks one
question: what does the compiler that holds those fixes do on two hundred more papers it has never
read? It is read once and reported beside the final batch, whatever it shows. It does not replace the
final batch, and no further batch follows it for this paper.

## What is frozen

| Item | Value |
|---|---|
| Compiler | camilochs/exacttex, commit `b9f1d75063e91f9d4666b1ba589d3bc343691387` (branch `261-percent-in-a-url`: e1a71cf plus the three fixes; GitHub's checks were unavailable when this was written, so it is not merged yet) |
| Binary | `../corpus-200/bin/xtex-b9f1d75`, built from `git archive` of that commit; SHA-256 `187dc947740819bb400a7608a37131409dbef38735269bdce8911852980447d7` |
| Harvester | `harvest.py`; SHA-256 `8a3a8d889767339f9705576cc04b7de8d3beaa80f76203c2e8cd6af7335ecc4e`. The final batch's with two constants changed: the final batch's papers are refused too, and the source tag |
| Weeks | The public draw of the final batch (`../corpus-final/draw.out`, in the compiler's repository since 2026-12-02T16:24Z). The final batch used its first week, 12-24. This batch takes the next, 04-30, and the ones after it (07-23, 04-02, …) only if it is short of two hundred |
| Transport runner | `E1-specificity/run.py`; SHA-256 `f10893bb2479dcf9343b8d16b369426a6a5c50f0a7aeeaa4da8d045e1957c1ac`, the same bytes as round 1's |
| Ramp runner | `E2-annotation-cost/run.py`; SHA-256 `5e5d9f928240e8e33a4dc098833c87e36fd3180145b38f8f3355ed5dd00aada7`, the same bytes as round 1's |
| Packet builder | `classification/packet.py`; SHA-256 `23a927c1f931483517de5e86b9294d60d3cae05b158f3fd4a3bf644d64d6664b`, the same bytes as the final batch's |
| Readers' brief | `classification/READER-BRIEF.md`; SHA-256 `ed7e698a49025b4fd60f302fb147982ea9ebcbfa3079f1c8e80931769873632e`, the frozen brief |
| Scoring | `score.py`; SHA-256 `cdd3374529bb20a35090f215c7cf504695984d3be7348d459b432efb41df649c`, the same bytes as the final batch's |

On the 800 papers already read, this binary gives 3,020 of 3,020 files not annotated clean and
byte-identical, and no error that the readers of those batches labelled a false positive of the
compiler (`FIX261-PREDICTION.md`, `FIX262-PREDICTION.md`, `FIX263-PREDICTION.md`). The fixes were
written for those papers, so that figure says the three causes are closed and nothing more.

## The run

As the final batch's (`../corpus-final/PREREG.md`), once:

1. `harvest-all.sh` until two hundred papers are accepted. No other tool reads a paper before step 2.
2. Transport, then the ramp and the check, by `run-confirm.sh`, which refuses to run unless the
   binary, the runners, the harvester, the brief and the batch are the ones above.
3. Every distinct error the compiler reported at any turn of the ramp goes to two independent readers
   under the frozen brief; neither sees the other's labels, the compiler's code or the predictions.

## From labels to classes

The rules of `../corpus-final/AMENDMENT-3.md`, unchanged: both readers "defect" is a defect of the
published paper; both "not a defect" with code XT1003 and the name among the ramp's own reverted leaks
is an annotation the ramp wrote where none is read; code XT1009 without two "defect" labels is a fault
of the harness; every other record both call "not a defect" is a false positive of the compiler; a
disagreement is a split, settled by reading the source and reported.

## What is reported

The same table as the final batch: transport; error records, identifiers and papers per class; the
readers' agreement; each false positive of the compiler with its cause.

## Prediction

- Transport: every file byte-identical and clean, or at most one that is not.
- Compiler false positives: the last three never-read batches gave 290, 1 and 62 records, in 10, 1
  and 2 papers, each time from causes the earlier papers had not shown. A fourth cause in this batch
  is more likely than not. Prediction: between 0 and 3 papers hold a false positive, and the number
  of records depends on how often those papers repeat one construct.
- Defects of the published papers: between 35 and 80 records, in 12 to 25 papers.

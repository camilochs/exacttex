# Amendment 1 to the registration of the final exam

Written 2026-12-02 after the draw and before any paper of the batch is downloaded (`papers/` does not
exist; `harvest.log` has no line). `PREREG.md` is left as it was: its SHA-256 is quoted in the public
file `tests/corpus/final-batch.md`.

## What changes: the compiler

While the registration waited for its pulse, X8 (`../corpus-200/X8-latexmk-werror`) compared ExactTeX
with `latexmk -Werror` on planted defects and showed that build 428f482 judged no citation in a
bundle that ships its `.bbl` without the `.bib`: 34 of 70 planted keys missed. That was fixed before
the batch (issue #255, PR #257). The public file was amended at 2026-12-02T15:57:45Z (PR #256), before
the pulse of 16:10:00Z existed, to say that the frozen commit would be replaced.

| Item | Value |
|---|---|
| Compiler | camilochs/exacttex, commit `e1a71cfdc9a5643c6acb2d70832ca03bbb9ff996` (main after PR #257) |
| Binary | `../corpus-200/bin/xtex-e1a71cf`; SHA-256 `e895bf80eca55ac122a147553a61112a7605b9a9d9c16fba1ecb6ac40f28d14c` (the same bytes as `xtex-073c910`, the build measured on rounds 1 to 3) |

On rounds 1 to 3 this binary gives 2,170 of 2,170 files not annotated clean and byte-identical, and
130, 189 and 157 first-pass records: the records of 428f482 and two more, both read in their sources
as defects of the papers (`../corpus-round3/FIX255-PREDICTION.md`). The fix was developed on rounds 1
to 3 and on X6's plants only.

## What does not change

The harvester, the lottery, the runners, the readers' brief, the steps of the run, what is reported,
and the predictions. With more bibliographies readable the batch will hold more citation records
than the earlier rounds did; the predicted ranges are left as written.

## The draw

Pulse 2026-12-02T16:10:00.000Z, index 2046536 (`draw.out`). Order of the 22 candidate weeks:
12-24 04-30 07-23 04-02 08-06 01-22 08-13 07-30 07-16 04-16 05-14 12-10 10-08 05-07 01-15 04-23 12-03 01-29 01-01 12-17 01-08 04-09. The week of the batch is the first, 12-24; the next are used in
that order only if the batch is short of two hundred papers.

# Round 3: what is fixed before anything is measured

Written 2026-12-02T11:41Z, before the first paper of this batch was downloaded.

Improvement round 3 of the compiler (see `../corpus-heldout/PREREG.md` for the scheme). Round 2 ran the
build 25a047b on two hundred never-seen papers and found two compiler defects that round 1 had not
shown: the parameter text of a `\def` read as prose (1 file of 836 not transported; fixed, PR #234),
and labels declared through a command other than `\label` (`\Label`, `\nllabel`, `\namedlabel`)
reported as undeclared, about 270 first-pass records in six papers. The fix for the second is being
written as this file is; round 3 runs on main once it is merged, and the commit is recorded here
before the first run.

- Harvester: `harvest.py`, the round-1 harvester with the week changed to 11-05 and every paper of
  rounds 1 and 2 refused. Target 200.
- Runners: `E1-specificity/run.py` and `E2-annotation-cost/run.py` copied unchanged from round 1.
- Classification: every first-pass error record, by two independent readers under the brief of
  `../corpus-200/X7-same-sites/READER-BRIEF.md`, unchanged.
- Stopping rule (unchanged): at most 3 compiler false-positive records per 200 papers ends the
  improvement rounds; the final exam is then one more never-seen batch on the frozen compiler.

## Prediction

- Transport: every file byte-identical with no diagnostic, or at most one file that is not.
- Compiler false positives after the ramp: between 2 and 15 records, from causes not seen in rounds 1 and 2.

## Note, 2026-12-02T12:35Z: the build for round 3 is 7ca9a5e

Written while the harvest was at 180 of 200 papers and before any tool but the harvester had read
one. Round 2's fixes are merged (PRs #234, #236, #239, #240, #243, #244); main is at 7ca9a5e, 407
tests, CI green, and on rounds 1 and 2 it leaves no compiler false positive
(`../corpus-heldout/ROUND2-RESULTS.md`). Round 3 runs on `../corpus-200/bin/xtex-7ca9a5e`, once:
transport first, then the ramp. The runners and the readers' brief are byte-identical copies of
round 1's (same SHA-256 as the originals). The prediction above stands.

## Note, 2026-12-02T12:52Z: the batch is complete

The harvester ended; the counts are printed by the command that follows this note in the session
and are in `manifest.csv`. No tool but the harvester has read a paper of this batch. The run starts now.

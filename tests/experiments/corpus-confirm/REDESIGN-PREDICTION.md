# Prediction: the redesigned check on the confirmation batch, adoption protocol

Written 2026-12-02 before the run. Build `3c0e4ce` (branch for issues #265 to #270, from main e9bed77).
Protocol: `adopt-protocol/run.py` (`xtex adopt --in-place`, then `xtex check` once). In sample: the six
causes this build answers were found on this batch.

Reference, same protocol, build `b9f1d75` (`A1-adopt/out-b9f1d75`): 200 of 200 converted, 51 errors in
24 papers (XT1001 24, XT1003 17, XT1005 3, XT1020 5, XT1004 2).

Predicted for `3c0e4ce`:

| Code | b9f1d75 | Predicted | Why |
|---|---|---|---|
| XT1001 | 24 | 24 | no change touches duplicates |
| XT1003 | 17 | 2 to 6 | only names written nowhere else stay errors (#265) |
| XT1004 | 2 | 0 | advisory XT2007 (#267) |
| XT1005 | 3 | 2 | the key cited only in a switched-off environment goes (#269) |
| XT1020 | 5 | 3 | floatrow and algorithm2e (#266) |
| XT1022 | none | 0 | `xtex adopt` writes an annotation only where the compiler reads one |
| XT1008 | none | 0 | `xtex adopt` writes no typed block |

Emitted files identical to the originals: 368 plus 25 "but for the import extension" under b9f1d75;
predicted the same, since no change touches the emission.

What would refute the redesign: any XT1022 (the converter and the check disagree on where constructs
are read), or an XT1003 on a name the paper declares.

## Outcome for `3c0e4ce`, and the prediction for `3f8e61f`

`3c0e4ce` on the confirmation batch: 30 records, 25 distinct errors (XT1001 19, XT1003 1, XT1005 2,
XT1020 3), each labelled a defect by both readers; XT1004, XT1022 and XT1008 at 0 as predicted. XT1003
came out at 1, below the predicted 2 to 6. On the five batches (`adopt-protocol/score.py out-3c0e4ce`):
138 distinct errors, 136 labelled defects, 1 not a defect (`tab:obf-sum` of arXiv 2212.04008, declared
in both branches of a conditional), 1 never read by the readers (`fig_sim` of arXiv 1603.02780).

`3f8e61f` adds two changes: a conditional's branches are searched for a name (#265), and `\fi` closes a
conditional only as a whole word (#271). Written before the run. Predicted on the five batches: the one
"not a defect" goes; distinct errors between 132 and 138, since conditionals now run to their real
`\fi` and what they hold is no longer read; no error on a name the readers called no defect.
What would refute it: an error labelled "not a defect", or fewer files converted by `xtex adopt`
than under `3c0e4ce` by more than a handful.

# Prediction before measuring issue #262 (labels imported from another document with xr)

Written 2026-12-02, before the run. Reference: build 3d10b83 on rounds 1 to 3 and on the final batch
(into `out-<commit>`; the registered `out/` of the final batch is not written).

1. Files not annotated: 2,170 of 2,170 and 850 of 850 clean and byte-identical.
2. Final batch: the 13 records of arXiv 2305.00349 go (its `WebAppendix.aux` is shipped). Nothing else
   changes.
3. Rounds 1 to 3: a paper that loads `\externaldocument` may lose `XT1003` records. Between 0 and 10
   records go; none appears. A record that appears is a defect of this fix.

## Outcome (build 97fe6c7)

1. Held: 2,170 of 2,170 and 850 of 850 files clean and byte-identical.
2. Held: the 9 names of arXiv 2305.00349 (13 records) are gone from the final batch; nothing else
   changes (104 distinct records before, 95 after).
3. Held at its lower end: no record of rounds 1 to 3 changes, and none appears. No paper of the four
   batches raises the new advisory XT2006.

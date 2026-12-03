# Prediction before measuring issue #261 (a percent sign in a URL; entries in a file not read to its end)

Written 2026-12-02, before the run. Reference: the frozen build e1a71cf (binary 073c910) on rounds 1 to 3
and on the final batch. The final batch's registered result is `../corpus-final/` with `out/` and is not
touched: this build's run on it goes to `out-<commit>` and is reported as a later measurement.

1. Files not annotated: 2,170 of 2,170 and 850 of 850 clean and byte-identical.
2. Final batch: the 49 records of arXiv 2412.18030 go. Every other record stays.
3. Rounds 1 to 3: a file that holds a `%` inside a URL was not read past it and now is, so the ramp
   annotates more of it. Records may appear or go in such papers: between 0 and 20 changes in all,
   each read in its source. A change in a paper with no `%` in a URL is a defect of this fix.

## Outcome (build 3d10b83)

1. Held: 2,170 of 2,170 and 850 of 850 files clean and byte-identical.
2. Held: the 45 keys of arXiv 2412.18030 (49 records) are gone from the final batch; no other record
   changes and none appears (149 distinct records before, 104 after).
3. Held at its lower end: no record of rounds 1 to 3 changes (130, 189, 157), no identity verdict, ramp
   statistic or leak differs.

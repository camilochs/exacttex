# Prediction before measuring issue #263 (a label inside the argument of a macro that discards it)

Written 2026-12-02, before the run. Reference: build 97fe6c7 on rounds 1 to 3 and on the final batch.
Errors are counted as the readers' packets count them: the records of the ramp's loop and the errors
left in its last check.

1. Files not annotated: 2,170 of 2,170 and 850 of 850 clean and byte-identical.
2. The three errors the readers called false go: `sec:testc-minim` (arXiv 2212.14779, round 1),
   `hardness2` and `epsilondelta` (arXiv 2006.01958, round 3).
3. A name whose only `\label` is in a discarded argument is no longer declared, so a reference to it
   becomes `XT1003`. Between 0 and 8 such records appear over the 800 papers. Each is read in its
   source: if LaTeX prints "??" there, it is a defect of the paper found by this change.
4. Anything else that changes is a defect of this fix.

## Outcome (build b9f1d75)

1. Held: 2,170 of 2,170 and 850 of 850 files clean and byte-identical.
2. Held: `sec:testc-minim`, `hardness2` and `epsilondelta` are gone.
3. Held at its lower end: no new record in any of the 800 papers.
4. Nothing else changes: the only papers whose ramp statistics differ are the two that held the three
   errors.

With the three fixes (b9f1d75) and the labels the readers already gave, the final batch holds 95
distinct errors and none is a false positive of the compiler; nor is any error of rounds 1 to 3. That
is a measurement made after the fixes on papers the fixes were written for: it shows the three causes
are closed, and it is not a result.

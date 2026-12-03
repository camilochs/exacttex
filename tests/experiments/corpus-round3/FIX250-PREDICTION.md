# Prediction before measuring issue #250 (a field of a typed block is read as the float it lowers to)

Written 2026-12-02, before the run. Reference: build cf187bd on rounds 1 to 3.

The mechanical ramp writes no typed block, and published LaTeX holds none, so nothing may move: 2,170
files clean and byte-identical; 129, 188 and 157 first-pass records with the same identifiers; the same
identity verdicts, ramp statistics and leaks in all 600 papers. Any difference is a defect of the change.

## Outcome (build 33d7d64, 2026-12-02)

Held: 647, 836 and 687 files clean and byte-identical; 129, 188 and 157 records, the same identifiers;
no identity verdict, ramp statistic or leak differs from cf187bd in any of the 600 papers.

# Partial erasure on real papers

Run 2026-12-02, 22:20Z to 22:24Z, by `erasure.py` with compiler `f34d31d`, on the six batches read so
far (the five earlier batches and batch six). Not registered in advance: it tests a stated property of
the language, the adoption guarantee, and nothing in it was tuned to these papers.

Method, in short: every paper the check accepts after `xtex adopt --in-place` is converted again; per
paper the check runs on 22 erasures, each replacing a set of annotations by what the compiler emits for
them (every declaration; every use; 20 random subsets with an erasure rate drawn from 0.1 to 0.9).
`@import` is never erased. The eraser is checked on each paper first: erasing everything gives back the
original bytes of each converted file. A broken eraser (one that deletes `@id(x)` instead of writing
`\label{x}`) is refused in 41 of 44 trials on two papers, so the test can fail.

| Batch | Papers accepted | Tested | Annotations | Erasures checked | Refused |
|---|---|---|---|---|---|
| corpus-200 | 177 | 172 | 18,077 | 3,784 | 0 |
| corpus-heldout | 184 | 179 | 18,948 | 3,938 | 0 |
| corpus-round3 | 180 | 178 | 17,419 | 3,916 | 0 |
| corpus-final | 183 | 176 | 16,437 | 3,872 | 0 |
| corpus-confirm | 183 | 176 | 19,541 | 3,872 | 0 |
| corpus-6 | 182 | 179 | 20,422 | 3,938 | 0 |
| **All** | **1,089** | **1,060** | **110,844** | **23,320** | **0** |

The 29 papers not tested carry no annotation the eraser handles. No paper was left out for an
unfaithful eraser. Outputs: `<batch>/E4-erasure/<out>/<paper>.json`.

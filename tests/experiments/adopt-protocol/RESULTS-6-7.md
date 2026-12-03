# Batches six and seven together

Registered in `PREREG-6-7.md`; per-batch results in `../corpus-6/RESULTS.md` and
`../corpus-7/RESULTS.md`. Compiler `f34d31d`, frozen across both. Figures from
`loop/draft/numbers.json` (keys `b67.*`), recomputed there from the raw outputs.

| | Batch six | Batch seven | Both |
|---|---|---|---|
| Papers never read by any tool of the project | 200 | 200 | 400 |
| Files not annotated: clean and byte-identical | 577 of 577 | 674 of 674 | 1,251 of 1,251 |
| Papers refused after `xtex adopt` | 18 | 24 | 42 |
| Distinct errors | 24 | 38 | 62 |
| a defect of the published paper | 23 | 36 | 59 |
| a false positive of the compiler | 1 (1 paper) | 2 (2 papers) | 3 (3 papers) |
| Share of errors that are defects | 95.8% | 94.7% | 95.2% (Wilson 95% 86.7 to 98.3) |
| Advisories that are defects | 9 | 5 | 14 |
| Readers' agreement | 42 of 43 | 61 of 61 | 103 of 104 |

The three false positives, one cause each: the word check reads the first of two declarations of a
name where LaTeX keeps the last (the paper is refused anyway for the duplicate); a `\vspace*` between
`\captionof{table}` and its `\label`; and a root chosen by the harvester that is an archived draft, in
which the check is right about the file it was given.

For comparison, the four never-read batches read before the rules changed, under the earlier
protocol (a script that annotated every convertible command and reverted what the check refused) and
the builds of their day, gave 290, 1, 62 and 18 false-positive records, in 10, 1, 2 and 6 papers. The
counts are of records, not of distinct errors, so they are a rough guide and not a paired comparison.
The paired comparison is on the five earlier batches under this protocol: build `b9f1d75`, 18
distinct errors labelled not a defect; build `f34d31d`, none (in sample, `score.py`).

Thirteen of the fourteen defects among the advisories are prefix reports, advisory by decision 0022 of
the compiler (one of them, batch six item 13, settled by reading the source); the fourteenth is a label
taken from an external document whose `.aux` is absent.

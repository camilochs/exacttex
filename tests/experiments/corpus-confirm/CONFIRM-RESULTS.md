# The confirmation batch: results

Run 2026-12-02T19:26Z to 19:27Z, once, by `run-confirm.sh` (log `run-confirm.log`). Registered in
`PREREG.md` (SHA-256 705894a0…6340, pushed to the compiler's repository at 18:13:38Z and shown in pull
request #264, created 18:13:43Z; the download began at 18:13:59Z) and `AMENDMENT-1.md` (the paired run,
written during the download). Every figure below is printed by `score.py`.

## The batch

Two hundred arXiv papers from the next week of the public draw, 04-30; no further week was needed. None
was met in an earlier batch. 81 computer science, 31 physics, 30 mathematics, 20 biology, 20 statistics,
11 economics, 7 electrical engineering; 72 document classes.

## The registered result (compiler b9f1d75, the three fixes included)

| | |
|---|---|
| Files renamed and not annotated: clean and byte-identical | 619 of 619 |
| Papers annotated by the mechanical ramp | 200, none failed |
| Error records | 146, in 38 papers |
| A defect of the published paper | 48 records, 26 identifiers, 18 papers |
| An annotation the ramp wrote where none is read | 76 records, 45 identifiers, 15 papers |
| A fault of the harness | 4 records, 1 paper |
| **A false positive of the compiler** | **18 records, 17 identifiers, 6 papers** |

The two readers (the `opus` and `sonnet` models of the session's agent tool) labelled 92 items each and
agree on all 92 (Cohen's kappa 1.00). Per paper: 6 of 200, 3.0% (Wilson 95% interval 1.4% to 6.4%).

## The false positives: six papers, six constructs, none seen before

| Paper | Records | What the source does |
|---|---|---|
| arXiv 2302.08099 | 9 (`XT1003`) | The JMLR class's `\floatconts{name}{caption}{body}` declares the label from its first argument |
| arXiv 2112.11131 | 4 (`XT1003`) | `\lstinputlisting[label={lst:x}]{file}`: the label is an option of a command, not of an environment |
| arXiv 1403.5006 | 2 (`XT1003`) | pgfplots `legend to name=named`, retrieved with `\ref{named}` |
| arXiv 2011.10616 | 1 (`XT1020`) | The label is in a `\capbtabbox` of `floatrow`: a table set inside a figure environment |
| arXiv 2011.14965 | 1 (`XT1020`) | The label follows the caption of an algorithm2e environment and carries the algorithm's number |
| arXiv 2104.13795 | 1 (`XT1005`) | The citation is in a `SHORT` environment that `\excludeversion{SHORT}` removes from the build |

## Against the prediction

- Transport, every file byte-identical and clean: held, 619 of 619.
- "A fourth cause in this batch is more likely than not": held.
- "Between 0 and 3 papers hold a false positive": **not held**, 6 papers.
- Defects between 35 and 80 records in 12 to 25 papers: held, 48 in 18.

## The paired run (compiler e1a71cf, the build of the final batch, on the same papers)

| | e1a71cf | b9f1d75 |
|---|---|---|
| Files not annotated: clean and byte-identical | 619 of 619 | 619 of 619 |
| Distinct errors | 99 | 92 |
| Compiler false positives | 25 records in 7 papers | 18 records in 6 papers |

The seven errors only the earlier build raises are all in arXiv 1804.11195: its own bibliography holds
`\url{https://doi.org/10.1007%2F…}`, the scanner of e1a71cf stops at the `%`, reads 38 of 49 entries and
reports seven cited keys as missing. Both readers label all seven "not a defect". This is the cause of
issue #261 met again in a paper never read, and the fix closes it. The later build raises no error the
earlier one does not. The other two fixes (#262, #263) meet no case in this batch.

## What the five batches say together

Compiler false positives, by the unit of `../corpus-final/AMENDMENT-3.md`, on the build each batch was
read with: 21 (development set), 290 (10 papers), 3 (2 papers), 62 (2 papers), 18 (6 papers). Every
never-read batch showed constructs no earlier paper had shown, and fixing the earlier ones did not make
the next batch clean. The registration said no batch follows this one, and none does.

One regularity across all five, computed after this batch from the readers' labels (432 distinct
"declared nowhere" items): the name of a record the readers call "not a defect" occurs somewhere else
in the paper's source in 425 of 426 cases; the name of a record they call a defect occurs nowhere else
in 4 of 7. A reference is rarely to nothing when its name is written elsewhere in the source.

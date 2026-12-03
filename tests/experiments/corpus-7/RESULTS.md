# Batch seven: results

Run 2026-12-02T22:56Z, once, by `../adopt-protocol/run-batch.sh corpus-7` (log `run-batch.log`), after
batch six and with the same compiler, `f34d31d`, unchanged between the two. Registered in
`../adopt-protocol/PREREG-6-7.md` and its two amendments (see `../corpus-6/RESULTS.md`). Every figure
below is printed by `score_batch.py` (`score.out`) or `arbiter.py` (`arbiter.out`).

## The batch

Two hundred arXiv papers from the week 04-02 of the public draw, the week after the last one batch six
opened; no further week was needed. None was met in an earlier batch. 81 computer science, 32 physics,
31 mathematics, 23 biology, 20 statistics, 12 electrical engineering, 1 economics; 67 document classes.

## The registered result

| | |
|---|---|
| Files renamed and not annotated: no diagnostic, emitted byte for byte | 674 of 674 |
| Files converted by `xtex adopt` | 476 of 476, in 200 papers |
| Emitted files, after the check passed | 358 identical, 26 identical but for the extension an import writes |
| Papers refused | 24 of 200 |
| Distinct errors | 38 |
| a defect of the published paper (both readers) | 36, in 22 papers |
| **a false positive of the compiler** | **2, in 2 papers** |
| errors with a code outside the brief | 0 |
| Distinct advisories naming an identifier or key | 23 |
| a defect the build is not stopped for | 5, in 4 papers |
| the document is right | 18, in 2 papers |

Share of distinct errors that are defects: 36 of 38, 94.7% (Wilson 95% interval 82.7% to 98.5%).

The two readers labelled 61 items and agree on all 61 (Cohen's kappa 1.00).

### The two false positives

- arXiv 1904.00935: inside a `figure` environment the source writes `\captionof{table}{…}`, then
  `\vspace*{-1em}`, then `\label{fig:classes}`, and the text says "Table~\ref{fig:classes}". The label
  takes the table counter, so the word is right. The check reads a `\label` as belonging to
  `\captionof` only when nothing stands between them; here `\vspace*` does, the check falls back to
  the enclosing `figure`, and reports `XT1020`. A cause the 1,200 earlier papers had not shown.
- arXiv 2203.03906: the harvester took `save/ym-manuscript.tex` as the main file. It is one of five
  roots in the bundle, an archived draft; the published document is `manuscript.tex`. In the draft the
  `\label{outline}` is commented out (line 425) and line 696 refers to it, so in that file the reference
  is undefined and the check is right about the file it was given. The readers judged the paper by its
  published root, where nothing refers to `outline`. LaTeX does not build the draft to a PDF, so it
  cannot arbitrate. Counted as the registration says: an error both readers call "not a defect" is a
  false positive of the compiler. The cause is the choice of root, made before the compiler runs.

Neither paper is refused for anything else.

### The defects among the advisories

Five prefix reports (`XT2007`): `tab:` on a figure (arXiv 1811.08982), `fig:` on tables (arXiv
2004.00377, two; arXiv 2109.11406; arXiv 2110.12033). Where LaTeX writes an anchor, it names the same
kind of object as the check.

### The advisories on correct documents

Seventeen are `XT2004` in arXiv 2403.09184, whose labels are declared by the paper's own macros
`\plabel` and `\alabel`; the names are written elsewhere, so the build is not refused. One is in arXiv
2212.07316, declared through `\mylabel`.

## Against the prediction

- Transport, every file byte-identical and clean: held, 674 of 674.
- Every paper converted: held, 200 of 200.
- False positives of the compiler in 0 to 2 papers: held, 2 papers.
- At least one of batches six and seven shows a cause the earlier papers did not: held (batch six, the
  class of a name declared twice; batch seven, a command between `\captionof` and `\label`).
- No error with a code outside the brief: held.
- Defects stopped, 18 to 40 distinct in 12 to 25 papers: held, 36 in 22.
- Defects among the advisories, 0 to 4: **not held**, 5.

## LaTeX's own log and `.aux` (amendments 1 and 2)

LaTeX builds 195 papers to a PDF; 24 of them with LaTeX errors, so 171 are compared (one of them without
its citations: a biblatex `.bbl` of another format version).

| What ExactTeX reports | Items | LaTeX agrees |
|---|---|---|
| Error `XT1001` (declared twice) | 23 | 23 |
| Error `XT1003` (declared nowhere) | 1 | 1 |
| Error `XT1005` (key in no bibliography) | 6 | 6 |
| Error `XT1020`, the kind of object | 3 | 3 |
| Advisory `XT2004` (name written elsewhere) | 1 | the name is defined, 1 |
| Advisory `XT2007`, the kind of object | 4 | 4 |

Neither false positive is among the compared papers: the first paper has LaTeX errors, the second is
not built.

What LaTeX reports that ExactTeX reports neither as an error nor as an advisory, read paper by paper:
labels defined twice in display mathematics, theorem environments or a package's own labels (14 in 8
papers); in arXiv 1901.00802, which writes its bibliography in a form the check cannot read and says so
(`XT2001`), 36 citations and 5 references through the paper's own `\Figref` macro; in arXiv 2412.01114,
7 references written as `\eqref` in files reached by `\input`, which the converter leaves as LaTeX. All
are in text the converter left as LaTeX, or under a bibliography the check reports it cannot read. None
is a refusal.

## Partial erasure

176 papers accepted as adopted; 169 tested, 7 carry no annotation the eraser handles. 17,740 annotations,
3,718 erasures checked, 0 refused (`erasure.log`).

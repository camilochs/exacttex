# Amendment 2 to the registration of batches six and seven: citations the local LaTeX cannot judge

Written 2026-12-02T22:00Z, after batch six was run and its packet sent to the readers, and before
`arbiter.py` was run on batch six or seven. The LaTeX builds of batch six were in progress; none of
their output had been read.

## What was found

Run on the five earlier batches, the comparison of `AMENDMENT-1-6-7.md` listed papers where LaTeX
reports dozens of undefined citations that ExactTeX does not report: 92 in arXiv 2103.02667, 46 in
2212.14882, 34 in 2306.08564, 37 in 2404.19077, 42 in 2302.00788. Rebuilt by hand, each log says
`File '<name>.bbl' is wrong format version - expected 3.3`. These papers ship a biblatex `.bbl` written
by an older biblatex (format 2.9 or 3.2); the biblatex of the local TeX Live 2026 (format 3.3) refuses it
and leaves every citation undefined. arXiv builds them with the biblatex the authors used, and the
citations resolve. The local build measures the age of the file, not the paper.

## The change

`arbiter.py` does not compare citations in a paper whose shipped biblatex `.bbl` has another format
version than 3.3. The paper is still compared on references and labels, and it is counted in a line of
its own. Nothing else changes. `latex_log.py` is unchanged.

| Item | Value |
|---|---|
| Comparison | `arbiter.py`; SHA-256 `ec636e4581840ca54f69e1bbdf3fc9cbde90671626063a90e52a82cc6537f79d` (the version of amendment 1 is kept as `arbiter.amendment-1.py`, SHA-256 `522c0456f4ad768c32b6a3bfce56c49950bbe90446a25c44a09d52ca576b0b7a`) |

## Also found, and reported as it is

The same comparison lists labels LaTeX reports as multiply defined that ExactTeX does not report: 13,
11, 16, 13 and 7 in the five batches. Read in the sources, those checked sit where `xtex adopt` leaves
the `\label` as LaTeX (inside a `\subfigure` or `\subfloat` argument, inside display mathematics).
The check judges declarations an author annotated; two `\label` commands the converter left as they
were are not compared with each other. This is a limit of coverage of the language, not a false
refusal, and the results of batches six and seven report it with its count.

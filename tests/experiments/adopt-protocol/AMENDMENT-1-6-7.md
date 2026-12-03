# Amendment 1 to the registration of batches six and seven: the two further analyses

Written 2026-12-02 during the download of batch six, before `run-batch.sh` is started on it. No paper
of either batch has been read by any tool. `PREREG-6-7.md` said the runners of the two further
analyses would be fixed here. Nothing of the registered run changes.

## LaTeX's own log and auxiliary files, as an arbiter

Run on every paper of both batches, after `run-batch.sh`.

| Item | Value |
|---|---|
| Builder | `latex_log.py`; SHA-256 `8965f4315a741e29da115965bb1b27f6f25c65a266d792a36014cc438aaa3abf`. `latexmk -pdf -f -interaction=nonstopmode` on a fresh copy of each published source; with `-bibtex-` where the bundle ships a `.bbl`, as arXiv builds from the shipped one |
| Comparison | `arbiter.py`; SHA-256 `522c0456f4ad768c32b6a3bfce56c49950bbe90446a25c44a09d52ca576b0b7a` |

Only the papers LaTeX builds to a PDF with no LaTeX error are compared, because after an error the
engine skips material and what it skipped is undefined in that build only. What is reported, per batch:

- each error XT1003, XT1001, XT1005: whether LaTeX reports the same thing (no `\newlabel` in the
  `.aux` and an undefined-reference warning; a multiply-defined label; an undefined citation);
- each advisory XT2004, XT2006: whether LaTeX has the name defined;
- each XT1020 and XT2007: the kind of object the check gave the label against the counter LaTeX numbered
  it with (hyperref's anchor in the `.aux`), where an anchor exists;
- the other way: what LaTeX reports that ExactTeX reports neither as an error nor as an advisory. Each
  such paper is read and the reason is given.

The readers' labels stay the registered measure. This analysis is reported beside them, and a
disagreement between LaTeX and the readers on an item is listed with both.

On the confirmation batch, read before this was written (`../corpus-confirm/L1-latex-log/out`, build
f34d31d): 161 of 200 papers are compared; LaTeX reports all 17 errors of the three kinds too, has all 19
advisory names defined, and its counter agrees on all 3 names judged by kind.

Prediction for the two batches: 150 to 175 papers compared per batch; at most one error per batch that
LaTeX does not report; at most one advisory name per batch that LaTeX has undefined.

## Planted defects, for the comparison with other tools

Run on batch six only, on the first 80 papers of its manifest, in its order.

| Item | Value |
|---|---|
| Runner | `planted.py`; SHA-256 `3143e40a3368ecf0006dbf441106640831175e6d439dc3138fc2d7852694a50b`. The plants are the functions of `../corpus-200/E3-spike-in/run.py` (SHA-256 `bcb6428f70ffa94436a404b041ba6d7fac78faba8a0de24211b018c6e37079d6`) and `../corpus-200/X1-prose-word/run.py` (SHA-256 `ead78ba86a02ad771757da3b006acde06a5817d76c956dc477c07e94cef73367`), unchanged; the naive checker is `../corpus-200/X4-naive-baseline/naive.py` (SHA-256 `22d47bfbe34c3850fb8294e362dba7e1190f69beda43ce6b3f758951074b9793`) |
| Table | `planted_summary.py`; SHA-256 `dad107746596389acfa844f7d5179505e8caa32464003508b4801e04a7f5770f` |

Seven classes, one plant per class per paper, into the twin `xtex adopt` makes and into the LaTeX
source alike. A paper the check refuses as adopted is left out and counted. Credit, for each tool, is a
finding that names the planted identifier (for ExactTeX, or sits on the planted line) and that the tool
does not raise on the clean paper. For ExactTeX two figures are given: plants that stop the build, and
plants reported at all. `latexmk -Werror` is scored on the papers LaTeX builds to a PDF.

On the 80-paper subsample of the development set (`../corpus-200/P1-planted/out-f34d31d`, build f34d31d):

| Planted defect | Plants | ExactTeX stops | ExactTeX reports | Naive checker | Plants where LaTeX builds | latexmk -Werror |
|---|---|---|---|---|---|---|
| Reference to nothing | 64 | 61 (95%) | 61 (95%) | 64 (100%) | 57 | 56 (98%) |
| Citation key in no bibliography | 70 | 70 (100%) | 70 (100%) | 70 (100%) | 63 | 63 (100%) |
| Identifier declared twice | 68 | 68 (100%) | 68 (100%) | 68 (100%) | 62 | 61 (98%) |
| Name against its object (prefix) | 33 | 0 (0%) | 33 (100%) | 33 (100%) | 32 | 0 (0%) |
| Name against its object (prose word) | 56 | 53 (95%) | 53 (95%) | 54 (96%) | 50 | 0 (0%) |
| Figure file missing | 71 | 70 (99%) | 70 (99%) | no such check | 65 | 65 (100%) |
| Length with an invalid unit | 61 | 60 (98%) | 60 (98%) | no such check | 57 | 57 (100%) |

Prediction for batch six: within five points of each figure above for ExactTeX, except the prefix row,
where it stops none and reports all by the rule; `latexmk -Werror` at 0% on both rows of a name against
its object.

# Seven batches of arXiv papers

The compiler has been run on seven batches of 200 arXiv papers each. This page says which folder holds
which batch, which build read it, and what each subfolder answers. Batch one is also described in
`corpus-200/DATA.md`.

| Batch | Folder | Build that read it first | Registered in |
|---|---|---|---|
| one | `corpus-200` | `7ed9eb1` | `corpus-200/PREDICTION.md` |
| two | `corpus-heldout` | `25a047b` | `corpus-heldout/PREREG.md` |
| three | `corpus-round3` | `7ca9a5e` | `corpus-round3/PREREG.md` |
| four | `corpus-final` | `e1a71cf` | `corpus-final/PREREG.md` and its amendments |
| five | `corpus-confirm` | `b9f1d75` | `corpus-confirm/PREREG.md` and its amendment |
| six | `corpus-6` | `f34d31d` | `adopt-protocol/PREREG-6-7.md` and its two amendments |
| seven | `corpus-7` | `f34d31d` | the same |

The weeks of batches four to seven come from one public lottery. `tests/corpus/final-batch.md` has its
rule and the beacon pulse that put the weeks in order; each later batch took the next weeks of that
order (`corpus-final/draw.out`). The same file holds the SHA-256 of each registration.

## Two protocols

Batches one to five were first read under an earlier protocol: a script annotated every construct it
could convert and withdrew each annotation the check refused, round after round. Its runs are in
`E2-annotation-cost/out-<build>/`.

All seven batches were then read under the adoption protocol, which `adopt-protocol/` holds: each paper
is annotated by `xtex adopt --in-place` and checked once, with nothing withdrawn. Batches six and seven
were read this way only, once, by the frozen build `f34d31d`. `adopt-protocol/RESULTS-6-7.md` gives
their result, and `adopt-protocol/ERASURE-RESULTS.md` the erasure test.

## Additional analyses of batches six and seven

Written after both batches had been read; additional, not registered.

| Script | Output | What it answers |
|---|---|---|
| `adopt-protocol/revisions.py` | `corpus-6|7/E5-revisions/out/`, `corpus-6|7/revisions.log` | proposed changes on every published paper the check accepts: six kinds of change, five properties checked against the change applied by hand |
| `adopt-protocol/naive_b67.py` | `adopt-protocol/naive_b67.out` | the naive checker of `corpus-200/X4-naive-baseline` on the same papers, judged by LaTeX's own log and `.aux` alone |
| `adopt-protocol/agent_edits.py` | `agent-edits/run2/`, `adopt-protocol/agent_edits_run2.out` | an open-weight model edits published papers through anchored proposals; what LaTeX finds broken in the edited paper and what the check reported while the proposals were pending (the edited text of each paper is left out) |
| `adopt-protocol/word_exposure_b67.py` | `adopt-protocol/word_exposure_b67.out` | annotated references written after an entity word to a name with a class |
| `adopt-protocol/check_time_b67.py` | `adopt-protocol/check_time_b67.out` | the time of one check per paper |
| (traced by hand from the sources and logs) | `adopt-protocol/silent_b67.csv` | each problem LaTeX reports on an annotated name that the check passes, and each planted defect it missed, with its cause |
| `adopt-protocol/class_diff_b67.py` | `adopt-protocol/class_diff_b67.out` | the declarations whose class differs from LaTeX's counter, one by one: where the label sits, and how the paper refers to it |
| `adopt-protocol/visible_b67.py` | `adopt-protocol/visible_b67.out` | the defects by what the reader sees: on the page, a duplicate that is referred to, a duplicate never referred to |
| `adopt-protocol/aux_script_b67.py` | `adopt-protocol/aux_script_b67.out` | a post-build script that pairs each entity word with the counter in LaTeX's `.aux`, on the same papers: what it reports, what the check stops, what neither can see |
| `adopt-protocol/decisions.py` | `corpus-6|7/E6-decisions/out-a4d3659/` (and `out-135b00f/`, the first run, and `out-8e2751b/`, the last), with their logs | four sequences of decisions on two dependent proposals in every accepted paper, with a build that holds #302 |
| `adopt-protocol/versions_b67.py` | `adopt-protocol/versions_b67.out`, `corpus-versions/` | the first arXiv version of each paper of batches six and seven against the latest: the errors that real revisions of the source brought in and took out |
| `adopt-protocol/texlab_b67.py` | `adopt-protocol/texlab_b67.out`, `texlab_b67.published.json`, `texlab_b67.planted.json`, `texlab_b67.proposals.json` | the texlab language server, run as an editor runs it, on the 400 papers of batches six and seven, the planted defects of batch six and the patched copies of the proposals; each diagnostic judged by LaTeX's own log and `.aux`, as the check's errors are |
| `adopt-protocol/advisories_b67.py` | `adopt-protocol/advisories_b67.out` | the check's advisories on names and keys, judged by LaTeX's log and `.aux` as texlab's diagnostics are |
| `adopt-protocol/unchecked_b67.py` | `adopt-protocol/unchecked_b67.out` | the annotated references an unavailable label inventory leaves unchecked: the conversion of the measured build, checked with a build that reports each as advisory XT2009 (#323) |
| `adopt-protocol/ci_patch_b67.py` | `adopt-protocol/ci_patch_b67.out`, `adopt-protocol/ci-patch/corpus-6|7/` | the proposals of `revisions.py` applied to a copy of the LaTeX source and built: what the exit status of `latexmk -Werror` and the log report beside the check of the pending proposal |
| `adopt-protocol/prevalence_all.py` | `adopt-protocol/prevalence_all.out` | all seven batches, by LaTeX's own files: references whose word disagrees with the counter of their target (wrong words and wrong numbers), and the papers LaTeX warns about and builds |
| `adopt-protocol/partial_b67.py` | `adopt-protocol/partial_b67.out` | opting in by name: each paper annotated in part (only floats; only the names the paper refers to) and checked once |
| `adopt-protocol/probes/run.sh` | `adopt-protocol/probes/run-f34d31d.log`, `run-a4d3659.log` | every partial erasure of small probe documents, the test of the adoption property; `cases/` holds the documents behind each rule the specification states |
| `adopt-protocol/latex_side_b67.py` | `adopt-protocol/latex_side_b67.out` | the class of every converted declaration against LaTeX's .aux; what the check does with each problem LaTeX's log reports; LaTeX's log on the planted papers where `latexmk -Werror` already fails |
| `adopt-protocol/extra_b67.py` | `adopt-protocol/extra_b67.out` | names declared twice and never referred to; how references are written; unreadable bibliographies; the fields of the planted-defect sample |

## What each subfolder answers

| Path | What it holds |
|---|---|
| `manifest.csv` | one row per paper: arXiv identifier, field, licence, document class |
| `rejections.csv` | every candidate refused by the harvester, with the reason |
| `harvest.py`, `harvest*.log` | the harvester of the batch and its run |
| `A1-adopt/out-<build>/<id>.json` | the adoption protocol on one paper: what `xtex adopt` converted, and the check's diagnostics |
| `E1-specificity/out-<build>/files.csv` | rename and emit: one row per source file, emitted bytes against the original |
| `E2-annotation-cost/out-<build>/` | the earlier protocol, one record per paper |
| `E4-erasure/out-<build>/` | partial erasures of the annotations of every accepted paper, and the check's answer to each |
| `L1-latex-log/out/` | `latexmk` on each paper: the warnings of its log and the labels of its `.aux`, the arbiter of the check |
| `P1-planted/` | planted defects: the check, `latexmk -Werror` and a naive checker on each plant |
| `classification/`, `R2-classification/`, `R3-classification/` | what the two readers labelled: `items.jsonl` (what they were given), `READER-BRIEF.md` (their instructions), `reader-a.csv` and `reader-b.csv` (their labels and reasons), `key.csv` (which item came from which report), `settled.csv` where a split was settled |
| `corpus-200/X3-second-reading/`, `corpus-200/X7-same-sites/` | the same, for batch one |
| `*RESULTS.md`, `*PREDICTION.md` | the result of a run, and what was predicted before it ran |

The scripts of the adoption protocol are in `adopt-protocol/`; each result file names the script and the
build that produced it.

## The counts

`numbers/numbers.py` reads the result files of every batch and writes `numbers/numbers.json`, the file of
every count the paper prints. `numbers/README.md` says what it needs and how to run it.

## What is not here

The papers. Each manifest names them by arXiv identifier and licence, and the column `main_file` names
the root every run started from. arXiv serves the source of each at `https://arxiv.org/e-print/<id>`.

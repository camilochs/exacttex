# Batches six and seven: what is fixed before anything is measured

Written 2026-12-02, after the confirmation batch was read and scored (`../corpus-confirm/CONFIRM-RESULTS.md`)
and the compiler was changed in answer to it, and before any paper of these two batches is downloaded.

## Why they exist, and what is withdrawn

The registration of the confirmation batch said that no batch would follow it. That sentence is
withdrawn, for this reason. The confirmation batch showed 18 false-positive records in 6 of 200 papers,
from six causes the 800 earlier papers had not shown. It was the third never-read batch in a row to
show new causes after the causes of the batch before it had been fixed. The answer this time was not
six more fixes: three rules of the check were changed (compiler issues #265, #267, #268; decision
record 0022 of the compiler's repository), and the protocol that annotates a paper was replaced by the
compiler's own converter. A check with different rules is a different object, and it has no measurement
on papers it was not written against. These two batches are that measurement.

The final batch and the confirmation batch stay as they are and are reported as registered.

## What changed, and why the old numbers do not carry over

| | Batches four and five | Batches six and seven |
|---|---|---|
| Who annotates a paper | A script of the experiment: every convertible command, then a loop that reverts what the check refuses | `xtex adopt --in-place`, the compiler's converter; nothing is reverted or repaired |
| An undeclared name | An error | An error only when the name is written nowhere else in the sources; otherwise an advisory |
| A prefix against the class | An error | An advisory |
| An annotation where the compiler does not read | An advisory; the loop reverted it and it was counted as its own class | An error; the converter is expected to write none |
| What the readers label | Every error | Every error, and every advisory that names one identifier or key |

## What is frozen

| Item | Value |
|---|---|
| Compiler | camilochs/exacttex, commit `f34d31db1c4af94b0c380aafd4c1aea7f9f02622`, main after pull request #272 |
| Binary | `../corpus-200/bin/xtex-f34d31d`, built from `git archive` of that commit; SHA-256 `e520b4f1cfaec338c2ec07c4650967d749520f974f899d81822e8c30fe684f6e` |
| Harvester, batch six | `../corpus-6/harvest.py`; SHA-256 `2938460bfa675213f17a09b119031e5cde9053958f5930f442cd1d2af2e05a0d`. The confirmation batch's with two constants changed: the confirmation batch's papers are refused too, and the source tag |
| Harvester, batch seven | `../corpus-7/harvest.py`; SHA-256 `9af6c0414cd5ba55f7e2abcd99d4663d1629a4298046996dea2727e1e26f71d6`. The same, refusing batch six's papers as well |
| Weeks | The public draw of the final batch (`../corpus-final/draw.out`, in the compiler's repository since 2026-12-02T16:24Z). Batches four and five used its first two weeks, 12-24 and 04-30. Batch six takes the third, 07-23, and the ones after it only if it is short of two hundred (`../corpus-6/harvest-all.sh`, SHA-256 `ca5c58f888b5c4236d518c6cbdfdac2ae5704026dc28406fa66bd5a8c66ea281`). Batch seven starts at the week after the last one batch six opened (`../corpus-7/harvest-all.sh`, SHA-256 `7436b3b224512b919fa9a8c33b91805112ae966512c2499c1bcfa88cf85bb0b8`) |
| Transport runner | `E1-specificity/run.py` in each batch; SHA-256 `f10893bb2479dcf9343b8d16b369426a6a5c50f0a7aeeaa4da8d045e1957c1ac`, the same bytes as round 1's |
| Adoption runner | `run.py`; SHA-256 `74248d397cb3db5b51b5c1c57bb63ae7e3deb7aa7613af4db39fc0e7e8e18bd1` |
| Packet builder | `packet.py`; SHA-256 `42c4639442219c8d8f2d5612e4dd981e9f183b38a706b9daa76a1e745fd61746` |
| Readers' brief | `classification/READER-BRIEF.md` in each batch; SHA-256 `ed7e698a49025b4fd60f302fb147982ea9ebcbfa3079f1c8e80931769873632e`, the frozen brief of the earlier batches |
| Scoring | `score_batch.py`; SHA-256 `bffa425f3bdd07d5a10834a5d646773913cdbb216b2be4f654b7b17eb4273645` |
| The run | `run-batch.sh`; SHA-256 `a12bbc9719d2e2b4a60b560bdfd64506fb5acf821189dc8e280afef37103b2af` |

## What this build does on the papers already read

On the 1,000 papers of the five earlier batches, under the protocol of this registration
(`score.py out-f34d31d`, labels of the readers who read each batch):

- 3,639 of 3,639 files renamed and not annotated: no diagnostic, emitted byte for byte.
- 2,213 of 2,213 files converted by `xtex adopt`.
- 137 distinct errors: 136 labelled a defect by both readers, 0 labelled not a defect, 1 no reader has seen.
- Of the 143 defects the readers found, the check stops 136; the other 7 are prefix reports, advisories now.

The rules were written after reading those papers. The figures say the rules do what they were written
for there, and nothing about other papers.

## The run

Each batch once, in order, batch six first:

1. `harvest-all.sh` until two hundred papers are accepted. No other tool reads a paper before step 2.
2. `run-batch.sh <batch>`: transport of the files renamed and not annotated; then `xtex adopt --in-place`
   on each paper and `xtex check` once on the result, and, where the check passes, `xtex build` with
   every emitted file compared with the original. It refuses to run unless the binary, the runners, the
   harvester, the brief and the batch are the ones above, and it refuses to run twice.
3. Every distinct error, and every advisory that names one identifier or key (XT2004, XT2005, XT2006,
   XT2007), goes to two independent readers under the frozen brief. An item says which check fired on
   which name; it does not say whether the compiler stopped the build for it. Neither reader sees the
   other's labels, the compiler's code or the predictions. The readers are the two of the earlier
   batches.

Nothing is changed in the compiler between the two batches, whatever the sixth shows.

## From labels to classes

- An error both readers call "defect": a defect of the published paper.
- An error both call "not a defect": a false positive of the compiler. There is no class for the
  annotating script and none for the harness: the annotations are the compiler's own.
- An error whose code the brief has no check for (XT1022, XT1008 or any other): a false positive of the
  compiler, with no reading. The converter wrote something the check refuses.
- An advisory both call "defect": a defect the build is not stopped for.
- An advisory both call "not a defect": an advisory on a document that is right.
- A disagreement is a split, settled by reading the source, and reported with both labels and the line
  that settles it. An item either reader marks "cannot tell" is listed and counted in no class.

## What is reported

Per batch and pooled over the two: transport; files converted and emitted files identical; papers
refused; errors and advisories by class, as records, distinct names and papers; the share of distinct
errors that are defects, with its Wilson 95% interval; the readers' agreement; each false positive of
the compiler with its cause; each defect found among the advisories.

Two further analyses use the same papers after the run above. Their runners are fixed in an amendment
to this file, written before `run-batch.sh` is started on batch six: LaTeX's own log on each paper
(undefined references and citations, labels defined twice) as an arbiter that owes nothing to the
readers; and planted defects, for the comparison with other tools.

## Prediction

Three predictions of this kind have failed in a row, each because a never-read batch held constructs
the earlier papers did not. The rule for undeclared names removes the largest source of those, and the
other sources remain: a label LaTeX defines once that the check reads twice, an object whose kind the
check takes wrong, a bibliography it reads short.

- Transport: every file byte-identical and clean, or at most one per batch that is not.
- Conversion: every paper converted; at most two per batch on which `xtex adopt` fails or the check
  cannot run.
- False positives of the compiler: 0 to 2 papers per batch. I expect at least one of the two batches
  to show a cause the 1,000 earlier papers did not; no false positive in either batch would surprise me.
  No error with a code outside the brief.
- Defects of the published papers stopped: 18 to 40 distinct errors per batch, in 12 to 25 papers.
- Defects among the advisories: 0 to 4 per batch, most of them prefix reports.

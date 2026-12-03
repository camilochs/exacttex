# Amendment 3 to the registration of the final exam: how a record gets its class

Written 2026-12-02 while the batch was being downloaded, before the run and before any tool but the
harvester had read a paper of it. `PREREG.md` names four classes and says two readers label every
record; it does not say how the labels and the classes meet. This fixes it, with the rules rounds 2
and 3 used (`../corpus-round3/R3-classification/score.py`), before there is anything to classify.

## What the readers receive

One item for every distinct (paper, code, name) the compiler reported as an error at any turn of the
ramp: the records of its loop and the errors left in its last check (`classification/packet.py`). An
item holds the paper, the check that fired, the name and the source lines where the name occurs. Each
reader labels it "defect" or "not a defect" under the frozen brief, without the other's labels, the
compiler's code or the predictions.

## From labels to classes

1. **A defect of the published paper**: both readers say "defect".
2. **An annotation the ramp wrote where none is read**: both say "not a defect", the code is XT1003,
   and the ramp's own list of reverted leaks for that paper holds `@id(<name>)`.
3. **A fault of the harness**: the code is XT1009 (an import path that does not resolve) and the
   readers do not both say "defect". The ramp writes every `@import`; the published source has none.
4. **A false positive of the compiler**: every other record both readers call "not a defect".
5. **Split**: the readers disagree. Each such record is settled by reading the source, and the number
   of splits and how each was settled are reported.

The figure reported as the result is the number of records, distinct identifiers and papers of class
4. A record a rule above cannot place is reported as unplaced, with its text.

## A supplement on the earlier rounds

`classification-supplement/` holds the 15 errors of rounds 1 to 3 under the frozen build that the two
readers of each round had not labelled: records the frozen build reports and the round's own build did
not, errors left in the ramp's last check that no record held, and the eight import records of round 3. The same two readers label them in the same sitting, so
that the frozen build's counts on rounds 1 to 3 rest on readers' labels throughout.

## The readers

Two language models of different sizes, each run once with no access to this folder's registration,
predictions or scripts. Their names and versions are written in the results file.

# Amendment 2 to the registration of the final exam: a description corrected

Written 2026-12-02 while the batch was being downloaded and before any tool but the harvester had read
a paper of it. Nothing in the procedure changes.

`PREREG.md` says "three improvement rounds, two hundred never-seen arXiv papers each". That is wrong
for the first. `../corpus-200` is the set the compiler was developed on: it was harvested on 2026-09-01
and 2026-09-11, and the compiler had run on it before the rounds of 2026-12-02
(`../corpus-heldout/PREREG.md` calls it "the development set"). Only `../corpus-heldout` and
`../corpus-round3` were unread when their round ran. The series of compiler false-positive records
(21, 290, 1) is therefore: the development set, the first never-read batch, the second.

The final batch is unaffected: it excludes every paper of all three sets.

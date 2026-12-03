# Amendment 1 to the registration of the confirmation batch: a paired run of the earlier build

Written 2026-12-02 while the batch was being downloaded, before the registered run and before any tool
but the harvester had read a paper of it. `PREREG.md` is left as it was.

The registered run reads the batch once with the compiler that holds the three fixes (b9f1d75). By
itself that run cannot say what the fixes changed: a batch with no false positive might have had none
under the earlier compiler either. So, after the registered run and without touching its output:

1. The compiler of the final batch (e1a71cf, binary `../corpus-200/bin/xtex-e1a71cf`) is run on the same
   two hundred papers with the same runners, into `E1-specificity/out-e1a71cf` and
   `E2-annotation-cost/out-e1a71cf`.
2. Every distinct error of that run which the registered run does not have goes to the same two readers
   under the same brief, in a second packet (`classification-e1a71cf/`).
3. The paper reports the two builds side by side on this batch, by the rules of
   `../corpus-final/AMENDMENT-3.md`: what each raises, and which of the earlier build's false positives
   belong to the three causes.

The registered result of this batch is still the run of b9f1d75 alone. This comparison is reported as
a comparison. Its outcome is not predicted beyond this: every false positive of e1a71cf on this batch
that the three fixes address is absent under b9f1d75, and b9f1d75 raises no error e1a71cf does not,
except in a paper where a fix lets the scanner read further than before.

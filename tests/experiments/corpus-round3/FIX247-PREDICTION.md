# Prediction before measuring issue #247 (the build runs the check)

Written 2026-12-02, before the run. Reference: build 1cb3b57 on rounds 1 to 3.

1. E1, files not annotated: 2,170 of 2,170 clean and byte-identical, as before.
2. E2, first-pass error records: 129, 188 and 157, the same identifiers (they come from `xtex check`).
3. E2, first pass: of the papers where the check exits 1 (30, 31, 35), the build writes the root file in
   none. On 1cb3b57 it writes it in 20, 22 and 26.
4. E2, final state: three papers keep an error the ramp cannot revert (2212.14779, 1608.00905,
   2006.01958); their build is refused and their files are reported as not emitted. Every other paper:
   the same identity verdicts as on 1cb3b57.

A difference from any of these is looked at before the change is merged.

## Outcome (build a7090fc, 2026-12-02)

1. Held: 647, 836 and 687 files clean and byte-identical.
2. Held: 129, 188 and 157 records, the same identifiers.
3. Held: the build writes the root file in 0 of the 30, 31 and 35 papers the check refuses (20, 22 and
   26 on 1cb3b57). Where the check passes it writes it as before (170, 169, 165 papers).
4. Partly held. The three papers predicted lose their emission. Two more of round 3 do, which the
   prediction missed: 1611.02007 and 1611.03313, the two whose import path the harness got wrong
   (XT1009). On 1cb3b57 their build exited 1 after writing part of the output; now it writes nothing.
   No other paper changes: ramp statistics and reverted leaks are equal in all 600.

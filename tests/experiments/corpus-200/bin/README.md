# Pinned compiler binary

`xtex-9731d47` is `xtex-cli` built from commit `9731d47` of the compiler's repository, from a
`git archive` of that commit rather than from the working tree, release profile, macOS arm64,
2026-09-11. Every runner in this campaign defaults to it (override with `XTEX=...`).

Why from an archive and not the tree: the tree is where the compiler is being worked on, and a
measurement whose input can change while it runs measures nothing. The first campaign learned this
the hard way (`../corpus/bin/README.md`).

The first campaign's numbers come from `d0e0caa` (the pass that found the defects) and `78798be`
(the fix commit). This one starts where the compiler is today, and the inherited fifty papers make
the two comparable.

`xtex-7ed9eb1` (added 2026-12-02 for the experiments X1, X2, X4): `xtex-cli` from a `git archive` of commit `7ed9eb1` (main on 2026-12-02), release profile, macOS arm64.

`xtex-62689dc` (added 2026-12-02): `xtex-cli` from a `git archive` of commit `62689dc` (branch `213-lstlisting-caption-label`, PR for issue #213), release profile, macOS arm64.
`xtex-2d99318` (2026-12-02): `git archive` of `2d99318`, branch `215-bibitem-space-harvarditem` (issue #215), from main without #214.
`xtex-d803ae5` (2026-12-02): `git archive` of `d803ae5`, branch `217-sweave-verbatim-environments` (issue #217), from main alone.
`xtex-a3909eb` (2026-12-02): `git archive` of `a3909eb`, branch `219-construct-in-argument-advisory` (issue #219), from main alone.
`xtex-72dc93c` (2026-12-02): `git archive` of `72dc93c`, branch `221-after-end-document` (issue #221), from main alone.
`xtex-int-c618771` (2026-12-02): `git archive` of local commit `c618771`, main (7ed9eb1) with the branches of PRs #214, #216, #218, #220 and #222 merged. Local only, never pushed: it measures the five together before they land.
`xtex-f9a19cf` (2026-12-02): `git archive` of `f9a19cf`, main after PRs #214, #216, #218, #220 and #222 landed.
`xtex-ebf7238` (2026-12-02): `git archive` of `ebf7238`, branch `223-key-in-the-shipped-bbl` (issue #223), from main f9a19cf.
`xtex-2f83168` (2026-12-02): `git archive` of `2f83168`, head of branch `223-key-in-the-shipped-bbl` (PR for #223), from main f9a19cf.
`xtex-c69bd22` (2026-12-02): `git archive` of `c69bd22`, main after PR #224 landed (all six fixes of 2026-12-02). The build of the measurements of that day.
`xtex-1b88262` (2026-12-02): `git archive` of `1b88262`, branch for issue #225, from main c69bd22.
`xtex-bd8922c` (2026-12-02): `git archive` of `bd8922c`, branch for issue #227, from main 5222a4a.
`xtex-35d111d` (2026-12-02): `git archive` of `35d111d`, branch for issue #228, from main 5222a4a.
`xtex-5ad128a` (2026-12-02): `git archive` of `5ad128a`, branch for issue #227 with main 7b9f9c4 merged in.
`xtex-6358fb9` (2026-12-02): `git archive` of `6358fb9`, branch for issue #231, from main ce9d859.
`xtex-25a047b` (2026-12-02): `git archive` of `25a047b`, main after PRs #226, #229, #230 and #232. The build frozen for improvement round 2.
`xtex-a36403a` (2026-12-02): `git archive` of `a36403a`, branch for issue #233 (found in round 2), from main 25a047b.
`xtex-4504b6e` (2026-12-02): `git archive` of `4504b6e`, branch for issue #235 (found in round 2), from main 323628e.
`xtex-47209bd` (2026-12-02): `git archive` of `47209bd`, branch for issue #237 (found in round 2), from main 9c65041.
`xtex-96d3431` (2026-12-02): `git archive` of `96d3431`, branch for issue #238 (found in round 2), on main 4a44480.
`xtex-eb76dcb` (2026-12-02): `git archive` of `eb76dcb`, branch for issue #241 (round 2), from main b3b2724.
`xtex-ee47b70` (2026-12-02): `git archive` of `ee47b70`, branch for issue #242 (round 2), from main b3b2724.
`xtex-7ca9a5e` (2026-12-02): `git archive` of `7ca9a5e`, main after the sixteen fixes of rounds 1 and 2 (PRs #214 to #244). The build frozen for improvement round 3.
`xtex-c30b3f4` (2026-12-02): `git archive` of `c30b3f4`, branch for issue #245 (the one false positive of round 3), from main 7ca9a5e.
`xtex-1cb3b57` (2026-12-02): `git archive` of `1cb3b57`, head of the branch for issue #245 after narrowing the rule to keys of a .bib database.
`xtex-a7090fc` (2026-12-02): `git archive` of `a7090fc`, branch for issue #247 (build and compile run the check first), from main 2b02d73.
`xtex-cf187bd` (2026-12-02): `git archive` of `cf187bd`, branch for issue #249 (revisions checked in the final view), from main 76ca564.
`xtex-33d7d64` (2026-12-02): `git archive` of `33d7d64`, branch for issue #250 (typed-block fields), from main 1b7d83a.
`xtex-428f482` (2026-12-02): `git archive` of `428f482`, main after PR #252. THE FROZEN BUILD of the final exam: no change to the compiler after this commit enters a reported number.
`xtex-58dc50f` (2026-12-02): `git archive` of `58dc50f`, branch for issue #255 (the .bbl as the bibliography where the .bib is absent), from main 198e434.
`xtex-073c910` (2026-12-02): `git archive` of `073c910`, second commit of the branch for issue #255.
`xtex-e1a71cf` (2026-12-02): `git archive` of `e1a71cf`, main after PR #257. THE FROZEN BUILD of the final exam (it replaces 428f482, see corpus-final/AMENDMENT-1.md).
`xtex-3d10b83` (2026-12-02): `git archive` of `3d10b83`, branch for issue #261 (percent sign in a URL), from main 361648b. After the final exam; not the frozen build.
`xtex-97fe6c7` (2026-12-02): `git archive` of `97fe6c7`, second commit of the branch after the final exam (issue #262, xr). Not the frozen build.
`xtex-b9f1d75` (2026-12-02): `git archive` of `b9f1d75`, third commit of the branch after the final exam (issue #263, discarding macros). Not the frozen build of the final exam.
`xtex-3c0e4ce` (2026-12-02): `git archive` of `3c0e4ce`, branch for the redesign after the confirmation batch (issues #265 to #270), from main e9bed77. Not a frozen build.
`xtex-3f8e61f` (2026-12-02): `git archive` of `3f8e61f`, the same branch with the conditional's branches searched (#265) and the whole-word i (#271). Not a frozen build.
`xtex-f34d31d` (2026-12-02): `git archive` of `f34d31d`, main after PR #272 (the redesign after the confirmation batch). THE FROZEN BUILD of the two batches that follow the confirmation batch. Crate sources equal 3f8e61f.
`xtex-135b00f` (2026-12-03): `git archive` of `135b00f`, main after PR #302 (a decision that adds an error is refused). After the frozen build; used for the first run of the decisions test.
`xtex-a4d3659` (2026-12-03): `git archive` of `a4d3659`, main after PR #306 (the class of a name inside a typed block's field reads its environments, issue #279). After the frozen build; used for the erasure probes of the formal section and the second run of the decisions test.
`xtex-8e2751b` (2026-12-03): `git archive` of `8e2751b`, main after PRs #312 and #314 (a decision keeps the whole record of the change in the history; a note's record leaves with the change it is about). After the frozen build; the build the paper's Section 3.4 describes.
`xtex-6d30f7c` (2026-12-03): built from a clean checkout of main at `6d30f7c`, after PR #324 (an annotated reference that an unavailable label inventory leaves unchecked is advisory XT2009). After the frozen build; used by `adopt-protocol/unchecked_b67.py`.
`xtex-4ec2dc7` (2026-12-09): `git archive` of `4ec2dc7`, main after PR #330 (issue #329): a verdict of the verification record that is older than the window is reported as an advisory and no longer stops `xtex check --verified`. Used by `../E6-external-verification/expiry/`.

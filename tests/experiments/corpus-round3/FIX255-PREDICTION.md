# Prediction before measuring issue #255 (the .bbl is the bibliography where the .bib is absent)

Written 2026-12-02, before the run. Reference: build 428f482 on rounds 1 to 3, and X6's plants.

1. Files not annotated: 2,170 of 2,170 clean and byte-identical (they hold no `@cite`).
2. X6, citation key in no bibliography, the seventy plants in the papers latexmk builds: from 36 to 65
   or more refused. The 31 in bundles with a `.bbl` and no `.bib` become refusals; three others stay.
3. First-pass records on rounds 1 to 3: every record of 428f482 stays. New `XT1005` records appear in
   bundles that ship only the `.bbl`: between 0 and 15 across the 600 papers. Each is read in its
   source. A key the `.bbl` holds and the reader of `.bbl` files missed is a defect of this change and
   is fixed before the compiler is frozen; a key the `.bbl` does not hold is a defect of the paper.

## Outcome of the first build (58dc50f), and what it changed in the fix

1. Held: 2,170 of 2,170 files clean and byte-identical.
2. Held: 67 of the 70 planted keys refused (36 on c69bd22). The three left are bundles whose list is
   pasted into the document in ACM's layout, the key on the line after a `%`.
3. Held in number, and it found a defect of the change as the prediction allowed: four new `XT1005`
   records in 600 papers. Two are defects of the papers (`CapDun07` in 1603.01770 and `hauert2007via`
   in 1909.03070: cited, and in no `.bbl` entry). Two are false: `abowd-new` (1809.02201) and `pmc_oas`
   (2303.14957) are in the `.bbl`, under a label that holds a `]` inside braces, which the reader took
   for the end of the label. Bibliographies the checker can read: 116, 126 and 130 of 200 before; 184,
   186 and 185 after.

The reader of labels is fixed, a list pasted into the document is read whole as a `.bbl` is, and a
document with no declaration the scanner reads uses the shipped `.bbl` too. Prediction for the second
build: the two false records go; the two defects stay; the three planted keys are refused; any other
new record is read in its source before the compiler is frozen.

## Outcome of the second build (073c910)

Held. 2,170 of 2,170 files clean and byte-identical. Against 428f482 the first-pass records gain two
and lose none: `CapDun07` (1603.01770) and `hauert2007via` (1909.03070), both cited and in no entry of
the shipped `.bbl`. The two false records of the first build are gone. Planted keys refused: 69 of 70
in the papers latexmk builds (76 of 77 in all eighty); the one left is a revtex list in the document.
Bibliographies the checker can read: 192, 194 and 188 of 200 (116, 126 and 130 on 428f482).

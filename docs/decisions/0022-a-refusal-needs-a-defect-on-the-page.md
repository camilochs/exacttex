# 0022 · A build is refused for a defect the page would show

**Status:** accepted, 2026-12-02. Decided by the maintainer after five batches of two hundred arXiv
papers were annotated mechanically and two readers labelled every error (issues #265, #267, #268).

---

## The gap this closes

Three rules of the check did not match what a reader of the PDF sees.

`XT1003`, a reference to a name declared nowhere, fired on 433 distinct names in the five batches. The
two readers called 7 of them defects. Of the other 426, 425 had the name written somewhere else in the
paper, declared by something the check does not read: an alias of `\label`, the first argument of
`\floatconts`, `label={…}` on `\lstinputlisting`, `legend to name=` of pgfplots, a label in each branch
of a conditional. Every batch brought shapes the earlier ones had not shown. None of the 7 defects had
its name written anywhere else.

`XT1004` refused `@ref(fig:model)` on a table. The page LaTeX prints is the same with either prefix.

An annotation written inside a command's argument was typeset as text with exit 0, and a typed block
dropped the fields that followed bytes it could not read, also with exit 0.

## The rules

1. **`XT1003` only when the name is written nowhere else.** If the name occurs anywhere in the
   sources apart from the references to it, something may declare it there, and the report is advisory
   `XT2004` with the place. The search covers text, the arguments of commands, mathematics and both
   branches of a conditional. It leaves out comments, verbatim regions, internal code between
   `\makeatletter` and `\makeatother`, the text after `\end{document}`, what `\iffalse` switches off,
   the calls of macros that discard their arguments and the environments the document switches off.
2. **A prefix against the class is advisory `XT2007`.** The word before a reference prints, and a wrong
   one stays error `XT1020`.
3. **Two annotations the compiler does not read are errors.** `XT1022` for a construct inside a data
   argument of a command in running text (`\subfloat[A @id(fig:a)]{…}`), `XT1008` for bytes that cannot
   begin a field of a typed block. Elsewhere such a construct is still copied as text with no
   diagnostic: in mathematics, in a conditional, and in internal code between `\makeatletter` and
   `\makeatother`. A construct inside a text-bearing argument such as `\caption{…}` is read as usual.

## What this costs

A reference to a name that was never declared is an advisory when the same letters occur elsewhere in
the paper, as an ordinary word or in a passage that is never typeset. None of the 7 defects of the five
batches was of that kind.

A table named `fig:x` no longer stops the build. The readers had called 7 such names defects; they are
now advisories.

## What was measured

Each paper annotated with `xtex adopt --in-place`, then `xtex check` once, build `3f8e61f`. The labels
are the ones the two readers gave when they read each batch.

| | Five batches, 1,000 papers |
|---|---|
| Files converted | 2,213 of 2,213 |
| Distinct errors | 137 |
| Labelled a defect by both readers | 136 |
| Labelled not a defect | 0 |
| Not read by the readers | 1 |
| Defects the readers found that the check stops | 136 of 143; the other 7 are the prefix advisories |

The rules were written after reading these batches, so this table is in sample. It says the rules do
what they were written to do on the papers that prompted them, and nothing about papers no one has read.

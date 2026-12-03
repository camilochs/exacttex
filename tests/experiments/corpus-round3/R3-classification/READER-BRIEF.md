You are an independent reader checking reports about LaTeX source files of published arXiv papers. Each report says a check fired on one name in one paper. Your job: decide, from the paper's source, whether the document really has the problem the check names.

Input: `items.jsonl` in this folder — JSON lines, each with: item (number), paper, check, name, source_dir, and occurrences (source lines where the name appears, with two lines of context). The occurrences are a convenience and may be incomplete (capped at 6); the full sources are in `../papers/<paper>/` and you should open or grep them whenever the occurrences do not settle the question (which file is the main document, whether a file is \input/\include'd, whether a line is commented out, which environment a \label sits in, which .bib the document loads, what lies after \end{document}).

Rules:
- Read only `items.jsonl`, this brief, and the paper sources under `../papers/`. Do NOT open any other folder or file of the experiments (no E*, no X*, no key.csv, no other reader's file). Do not modify anything under papers/.
- Judge each item independently on the evidence. There is no expected proportion of any verdict.

Verdicts — exactly one per item:
- "defect": the document as compiled by LaTeX has the problem:
  - declared twice: the same \label name is defined more than once in text LaTeX actually compiles (not commented out, not in a file the main document never includes, not in a branch never typeset, not after \end{document}).
  - declared nowhere: a reference LaTeX compiles names a label that nothing LaTeX compiles defines, so the PDF prints "??".
  - key in no bibliography: a cited key that no bibliography the document actually uses defines (a .bib it loads, a \bibitem or \harvarditem in the document or in the .bbl it ships), so the PDF prints "[?]".
  - prefix against class: the label's prefix (text before its first colon: fig, tab, sec/subsec/ch, eq, alg, app) names a kind of object (figure, table, section, equation, algorithm, appendix) and the object the \label is attached to is of a different kind.
  - prose word against class: the word written immediately before the reference (Figure, Fig., Table, Tab., Section, Sec., Equation, Eq., Algorithm, Alg., Appendix, and plurals) names a different kind of object than the one the label is attached to, so the PDF prints e.g. "Figure 3" pointing at a table.
- "not a defect": on this point the document is right and the report is wrong (for example: the label exists, inside a macro argument or another region; the duplicate is commented out or in a file never included; the key is defined in a bibliography the document uses; the "name" is a macro parameter such as #1; the prefix is a naming convention that does not contradict the object; a section inside an appendix labelled sec: or app:).
- "cannot tell": the sources do not settle it; say what is missing.

Output: write `reader-<your letter>.csv` in this folder with header `item,verdict,reason` and one row per item, reason one short sentence citing the file and line that decided it. Quote CSV fields properly. Verify the row count equals the number of items before you finish. Reply with the count of each verdict, computed from the CSV you wrote.

# Checking

What the compiler is willing to call an error, and what it refuses to.

The rule underneath everything here is one line: **a diagnostic is a claim, and a claim needs evidence.** A
check that cannot substantiate itself stays quiet. That is not politeness — a checker that guesses trains its
author to ignore it, and an ignored checker has no value at all.

This document is the contract the checker, the CLI, the LSP and the test suites all read. The binding rules
it obeys are in [`PHILOSOPHY.md`](../PHILOSOPHY.md) §5 and §6 and in [`AGENTS.md`](../AGENTS.md) §4; they are
referenced here rather than restated.

---

## 1 · Only explicit constructs are checked

`@ref`, `@cite`, `@id` and the typed blocks carry the guarantee. The author wrote them, so the compiler
knows what they mean and may fail on them. `@ref` stands here for every reference command written with `@`
— `@cref`, `@Cref`, `@autoref`, `@pageref` — and `@cite` for every citation command, per
[`grammar.md`](grammar.md) §4; each is checked identically.

Plain LaTeX does not. A `\cite{x}` in transported bytes may come from a macro body, an inactive branch of a
conditional, or a package that redefines it. The compiler has no way to tell, so it says nothing.

Concretely: `@cite(invented2026)` is checked. `\cite{invented2026}` on the line below it is not.

A construct inside a proposed change is checked as the final view carries it: one in the body of a `@del`,
in the old half of a `@sub` or in a `@note` is in no built document, and declares and demands nothing
([`revisions.md`](revisions.md) §2). `xtex check --original` checks the original view instead, every
proposal rejected, and reports each error at the line of the source it came from ([`revisions.md`](revisions.md)
§3).

The same holds for a construct inside an environment the document switches off. `\excludeversion{LONG}`
of the `version` package and `\excludecomment{LONG}` of `comment` make LaTeX skip everything between
`\begin{LONG}` and `\end{LONG}`, so a construct there declares and demands nothing. A name the sources also
switch on, with `\includeversion` or `\includecomment`, is read as content: which of the two wins depends
on the order TeX meets them in, and the check does not follow it.

This is what makes renaming a `.tex` to `.xtex` and changing nothing check clean, for a file that writes no
reserved sequence in live text ([`grammar.md`](grammar.md) §3). It follows by construction, not from care
taken case by case.

---

## 2 · Classes and the unknown type

A name has one of six classes:

```
Figure  Table  Section  Appendix  Algorithm  Equation
```

A diagnostic's `entity` field also says `citation` for a key and `length` for a field value; those are not
classes of names.

Everything else — every unknown control sequence, every environment the compiler does not model, every
region it quarantined — has the unknown type `?`, printed `unknown-open`. The unknown type is borrowed from
gradual typing (Siek and Taha, 2006).

Comparison is **consistency**, not equality:

```
A ~ B   if and only if A == B, or both are Section or Appendix
? ~ T   for every T
T ~ ?   for every T
```

Section and Appendix are one family. An appendix is what LaTeX makes of the same `\section` command after
the `\appendix` switch, so `sec:` on an appendix, `app:` on a section after the switch, and the words
"Section" or "Appendix" before either are all consistent; Figure, Table, Equation and Algorithm against the
family stay errors. Reading the two as distinct rejected 14 correct references in 3 corpus papers the day
after reading them as one had rejected 98.

The second and third lines are the whole checking policy in two symbols. `?` is consistent with every
class, so a name of the unknown type is never compared by kind. `?` does not mean *invalid*. It means *the
compiler has no grounds*.

`xtex inventory [--json] <root.xtex>` lists what a project declares — every identifier with its class, the
number of references that demand it, and the file, line and column it was declared at — through the same
core function the WebAssembly module calls, so a count of classes taken from the released binary is the
count the browser holds for the same project. Listing is not checking: the command reports and exits zero.

### How a reference states what it wants

A comparison needs two sides. The declaration supplies one: `\figure(fig:main)` is a `Figure` by its
keyword, and an `@id` takes the class of the construct it attached to — an unstarred sectioning command from
`\part` to `\subsubsection`, written with its title alone, gives `Section`, or `Appendix` after the
`\appendix` switch; `\paragraph`, a starred heading or a short title, as `\section[Short]{Long}`, gives `?`;
an `@id` anywhere inside a `figure`, `table` or `algorithm`
environment (starred or not, nested `subfigure`, `minipage` and `tabular` included) gives that float's
class, and so do the floats packages add — `sidewaysfigure`, `sidewaystable`, `wrapfigure`, `wraptable`
and `longtable`; an `@id` directly after a `\captionof{figure}{…}` or `\captionof{table}{…}` with no short
caption gives the kind named in the first argument; an `@id` inside a display-math body gives `Equation`;
anything unmodelled gives `?`.
Between an `@id` and the float that gives it a class, only an environment known to leave the float's
counter in charge may stand: `subfigure` and `subtable`, starred or not, `minipage`, `center`, `centering`,
`flushleft`, `flushright`, `adjustwidth`, `adjustbox`, `threeparttable`, `tabular`, `tabular*`, `tabularx`,
`tabulary`, and the size environments `small`, `footnotesize`, `scriptsize` and `tiny`. Under any other environment the name is `?`:
`floatrow` sets a table beside a figure inside one `figure`, and a package's own float inside a `figure`
carries its own number. `algorithm2e` and `algorithm2e*` are floats of class `Algorithm`.
A typed block is the float it lowers to: an `@id` in one of its fields gives the block's class, and a
`\label` written there declares its name as it would inside `\caption{…}`. The environments inside a field
are read as they are inside that float: a float environment in a table's `body` gives its own class (an
`algorithm` there makes the name an `Algorithm`, which is how the LaTeX the block lowers to numbers it),
the environments listed above pass the block's class through, and any other environment gives `?`.
[`grammar.md`](grammar.md) §4 has the switch, the two body rules and the caption written by hand.

The reference supplies the other, and **it does so through the prefix before the first `:`**.
`@ref(fig:main)` demands a `Figure`; pointing it at a `\table(fig:main)` is advisory `XT2007`.

```toml
# the default map, replaced entirely by xtex.toml, never merged into
[prefixes]
figure    = ["fig"]
table     = ["tab"]
section   = ["sec", "subsec", "ch"]
appendix  = ["app"]
algorithm = ["alg"]
equation  = ["eq"]
```

Those are the prefixes the published convention names — the LaTeX2e reference manual and the Wikibooks
LaTeX book, which agree. LaTeX has no specification for label names; this is the documented common practice,
transcribed rather than invented or inferred from a sample.

The map is replaceable because real documents add spellings the documentation does not name. One measured
corpus uses six of them (`appendix`, `ssec`, `subsubsec`, `cap`, `algo`, `def`) across 55 labels, and a
fixed map would have called every one a type error.

Three ways the demand is absent, and all are silence rather than error:

- **An unmapped prefix demands nothing.** `def:sixtuple` is not in the map, so the reference is `?`. Adding a
  prefix is how a class opts into checking; never adding one is a valid permanent state.
- **No prefix demands nothing.** The 30 unprefixed labels keep working.
- **A compound prefix of two classes demands nothing.** `app:tab:answers` is a table in the appendix: when the
  first two segments are both mapped prefixes and name different classes, the name says where the object is and
  what it is, and the first segment alone is not a demand. `sec:intro:first` still demands a section, because
  `intro` is not a prefix.

Full record, including the two rejected alternatives:
[`decisions/0003`](decisions/0003-the-prefix-is-the-demand.md).

### The word before the reference is a second demand

`Figure~@ref(tab:main)` says two things about `tab:main`: the prefix says table, the sentence says figure.
The sentence is read too, under the same both-sides-known rule: when the word immediately before a
reference construct is one of a fixed vocabulary (`Figure`, `Fig.`, `Tables`, `Sec.`, … — the list is in
[`grammar.md`](grammar.md) §4) and the target's declared class is known and differs, that is `XT1020`, at
the word. Nothing fires for a lower-case word, a word not immediately before, a `\label` target, or an
`@id` on unmodelled LaTeX. The reasoning, and what would reverse it:
[`decisions/0019`](decisions/0019-prose-is-a-checked-side.md).

A document may redefine the word LaTeX prints for a float: `\renewcommand{\figurename}{Supplemental Table}`.
The author's word for that class is then one the vocabulary does not hold, so the word before a reference to
a target of that class is not compared. A redefinition to one of the vocabulary's own words (`Fig.`) changes
nothing, and the other classes are checked as before.

---

## 3 · When the compiler may fail

A **hard error** sets a non-zero exit code. The list is closed: if a condition is not on it, it is not a hard
error.

| Code | Condition | Class involved |
|---|---|---|
| `XT1001` | Two `@id` constructs declare the same identifier in one document root, or an `@id` declares an identifier that a source `\label` the inventory read also declares | any |
| `XT1002` | An identifier is empty or contains bytes an identifier may not | any |
| `XT1003` | `@ref(x)` where no `@id` and no `\label` the check reads declares `x`, and `x` is written nowhere else in the sources (§8); where it is written elsewhere the report is advisory `XT2004` | any |
| `XT1022` | A construct written inside a command's argument, where constructs are not read: `\subfigure[A @id(fig:a)]{…}`. The bytes would reach the PDF as text, so the document is refused and the message names the command | always |
| `XT1023` | A construct written anywhere else constructs are not read ([`grammar.md`](grammar.md) §8): inside a conditional, inside mathematics, between `\makeatletter` and `\makeatother`, or after the place where recognition stopped for the rest of the file. The bytes would reach the PDF as text, so the document is refused and the message names what hides the construct. Also every construct in a `.tex` file the check reaches through `\input` or `\include` and no `@import` names: `xtex build` copies that file without lowering it. Not reported: a comment, verbatim material, a `\csname` name, the text after `\end{document}`, the raw escape, a definition's body and `\texttt`, which print nothing or print the bytes on purpose; and an `@` directly after a letter, a digit, `@` or `\`, which is part of a word or a control sequence | always |
| `XT1005` | `@cite(k)` where `k` is absent from a bibliography read completely | `Citation` |
| `XT1006` | A `\figure` block whose image file does not resolve | `Figure` |
| `XT1007` | A length with an unsupported unit, a `trim` that is not four lengths, or a percentage outside 0–100 | `Length` |
| `XT1008` | A block field that is malformed, or bytes that cannot begin a field where one is expected. No field is required | `Figure`, `Table` |
| `XT1009` | An `@import` path that does not resolve | any |
| `XT1010` | Two sidecar records share one revision identifier | any |
| `XT1011` | A sidecar record's `kind` disagrees with its construct | any |
| `XT1012` | A sidecar record whose revision construct no longer exists | any |
| `XT1013` | A sidecar that cannot be read, or that names a different document | any |
| `XT1014` | An explicit inline construct (`@id`, a reference or citation command, `@import`) whose closing `)` is not found before line end | any |
| `XT1018` | Under `--verified` only: a recorded verdict of `mismatch`, or a `partial` whose difference is high severity, on an entry that an `@cite(k)` demands — and only when the record was reached through an identifier the entry declares (a DOI), never through a text search, and while the verdict is inside the freshness window | `Citation` |
| `XT1020` | An entity-kind word immediately before a reference construct names class A, and the target's known class is B, A ≠ B | both known |
| `XT1021` | A revision construct (`@add`, `@del`, `@sub`, `@note`) that closed its `(` and opened no body, or a `@sub` whose body has no `->` at the top level, or more than one; the message says which | any |

`XT1010`–`XT1013`, and `XT1001` for a change whose identifier is that of an `@id` or of another change, are
raised by `xtex build` and `xtex revise`, not by `xtex check`; `xtex revise` does not raise `XT1013`.

`XT1022` and `XT1023` do not check what the construct says. Its identifier is not resolved, and it declares
and demands nothing. What they report is that ExactTeX syntax stands where the compiler does not read it, so
the page would show it. A construct in a conditional is reported whichever branch TeX takes, since the
compiler does not evaluate the condition; the message says that it prints if that branch is typeset.

Two properties hold across the whole table and are tested as properties, not as examples:

1. **Every row requires an explicit construct, or ExactTeX's own sidecar.** There is no row that ordinary
   LaTeX can reach. `XT1010`–`XT1013` are about a `.xtexrev` file, which ExactTeX writes and owns; a renamed
   `.tex` has none, so they cannot fire on one. See [`revisions.md`](revisions.md) §5.
2. **Every row requires both sides known.** `XT1020`, and the advisory `XT2007`, cannot fire when either side is `?`,
   and `XT1005` cannot fire when the bibliography is `Unavailable`. Uncertainty on either side means
   silence.

`XT1018` is the only row that depends on a file outside the document, and it is the one row with a double
opt-in. Every one of these conditions must hold:

- the record exists and the author passed `--verified` (without the flag the check is byte-for-byte what it
  always was);
- the entry is demanded by an explicit `@cite(k)`, never by a plain `\cite{k}`;
- the recorded verdict is `mismatch` — the source answers with a different work — or `partial` with a
  high-severity difference, which today means the author list;
- the record was reached through an identifier the entry declares (a DOI), not through a search by title;
- the verdict is inside the freshness window: 30 days counted from the day the source answered, or the
  length `--verify-max-age` gives. Past it the verdict is still reported, as an advisory, because what a
  source said then does not stop the check now.

Everything else the record can say is advisory and cannot change the exit code: a dead address, an address
that answered from elsewhere, an entry the verifier could not settle, a verdict older than the window
whatever it says, an entry edited since it was verified, and a `partial` whose differences are all medium
(year, pages, venue). The same is true of a `mismatch` on an entry no `@cite` demands.

This is the checking policy applied to the world outside the document, and it is deliberate: a `.tex` file
renamed to `.xtex` can never fail because of the network, and the hard error is reserved for the case
verification exists to catch — an entry that names a work the source does not have. It is also
`xtex check --verified` that fails, never `xtex build`: the build runs the check without the record, so no
finding of the record stops the PDF.

### Exit codes

| Code | Meaning |
|---|---|
| `0` | No hard errors. Advisories may have been printed. |
| `1` | At least one hard error from the table above. |
| `2` | Fatal: I/O failure, invalid annotation encoding, resource limit, broken internal invariant. |

`xtex build` and `xtex compile` run this check before they write, without `--verified`, and exit with the
same codes. `xtex build --original` runs it on the original view, the one it writes, as `xtex check
--original` does ([`revisions.md`](revisions.md) §3). On `1` or `2` no file is written:

```
$ xtex build paper.xtex
error[XT1003]: identifier `sec:nowhere` is not declared
  --> paper.xtex:3:18
  entity: section
  name: sec:nowhere
  span: offset 58, length 11
  blame: xtex-construct
error: paper.xtex does not pass the check (1 error above); nothing was written
```

A name the author wants built as it stands goes back to LaTeX: `\ref{sec:nowhere}` is not checked, and the
file is emitted byte for byte.

`xtex revise` runs this check twice, on the source as it is and on the source a decision would leave, and
writes nothing when the second holds an error, by code and name, that the first does not. It then exits `1`,
prints the new errors and a last line naming the decision
([`revisions.md`](revisions.md) §4).

Exit `2` is never reachable from unknown LaTeX. Unknown LaTeX downgrades confidence and is preserved; see
[`grammar.md`](grammar.md) §8.

---

## 4 · Advisory

An advisory names something the compiler noticed but cannot substantiate. It is **never** able to change the
exit code, and it is marked `severity: advisory` in both output forms.

Whether it is printed by default depends on who asked for the check.

| | Printed | Because |
|---|---|---|
| An explicit construct asked for a check we could not perform | **by default** | staying quiet reports the document as checked when it was not |
| We merely observed something in plain LaTeX | behind `--strict-tex` | nobody asked, and the observation may be about text TeX never reads |

A check ends in one of three states: rejected, when an annotated name raises an error; accepted and
verified, when the label inventory and the bibliography were read in full and no reference drew an
advisory; accepted but not verified, when an advisory names what the check could not settle (`XT2001`,
`XT2004`, `XT2006`, `XT2009`).

The class of things that are advisory and not errors:

| Code | Condition | Printed |
|---|---|---|
| `XT2001` | The document contains `@cite`, and the bibliography is `Unavailable` (see §7) — the advisory is about the file, never about a key | by default |
| `XT2002` | An `@word(…)` in prose that no construct claims and that reads like a command — `@eqref(eq:x)`, `@citeyear(k)`. The bytes are transported, so they reach the PDF as literal text with exit 0; the advisory names the reference or citation commands that are checked. A construct inside a command's argument is not this advisory: it is error `XT1022` | by default |
| `XT2003` | A `@cite` key that no declared `.bib` holds and the `.bbl` beside the root defines. LaTeX reads the `.bbl`, so the citation prints; the `.bib` no longer regenerates it, and the next BibTeX run drops it. The advisory names the file. A key in neither is `XT1005` | by default |
| `XT2004` | A `@ref` to a name that no `@id` and no `\label` the check reads declares, when the name is written somewhere else in the sources: as the argument of another command (`\Label{x}`, `\floatconts{x}`), as an option (`label={x}`, `legend to name=x`), in a macro body, or as a `\label` in the body of a listing that can escape to LaTeX. Something the check does not read may declare it there, and an inventory that may be incomplete calls no name absent. The advisory names the place. A name written nowhere else, apart from other references to it, stays `XT1003` | by default |
| `XT2005` | A `@cite` key that equals a key of a `.bib` database except for letter case, in a document that declares it with `\bibliography{…}` and has no `\addbibresource`. BibTeX matches keys without regard to case, so the citation prints; Biber would not match them. The advisory names both spellings. With `\addbibresource` the report is `XT1005` | by default |
| `XT2006` | A `@ref` to a name no `\label` declares, in a document that imports the labels of another with `\externaldocument{file}` (`xr`, `xr-hyper`) or `\zexternaldocument{file}` (`zref-xr`), when `file.aux` is not among the files. The name may be declared there, and the check cannot tell. With the `.aux` present its `\newlabel` names are declared and nothing is reported | by default |
| `XT2007` | `@ref(x)` whose prefix demands class A on a target of known class B, A ≠ B: `@ref(fig:main)` on a table. The page LaTeX prints is the same with either prefix, so the report is advisory; the word before the reference prints, and a wrong one is `XT1020`. Until #267 this was hard error `XT1004` | both known |
| `XT2008` | Recognition stops before the end of a file: a `\catcode` assignment, a group that never closes, or a region whose end is not found, such as a conditional with no `\fi`. The advisory is at the place and names the cause. No construct after it is read, and no `\label` after it is in the inventory, so a check a construct asked for runs on part of the file. Printed when the project holds at least one construct; without one, it is the `--strict-tex` row below | by default |
| `XT2009` | A `@ref` to a name that no `@id` declares, when the label inventory is unavailable (§8): recognition stopped before the end of a file (`XT2008`), the `label` option of a listing could not be read, or a file named by `\input` or `\include` could not be opened or has a computed name. A `\label` the inventory could not read may declare the name, so it is called neither absent nor present; the advisory names the cause, so that every annotated reference is either checked or reported as unchecked | by default |
| `XT1015` | Under `--verified`: the record itself cannot be read, so nothing in it is replayed | by default |
| `XT1016` | Under `--verified`: the claim was edited after it was verified, so the recorded verdict no longer speaks for it | by default |
| `XT1017` | Under `--verified`: the verdict is older than the window, or carries a date that cannot be read. What the verdict says is reported after it as it would be inside the window, except that it cannot be a hard error | by default |
| `XT1018` | Under `--verified`: the verdicts of the hard-error row, where no `@cite` demands the entry, where the differences are all medium — a year, a page range, a venue — or where the row was found by search (`crossref-query`): a row the verifier guessed at may be another work, and the message says so. A verdict of the hard-error row that is older than the window, or whose date cannot be read, is here too, with `XT1017` on the same entry saying which | by default |
| `XT1019` | Under `--verified`: the verifier could not settle the entry, an address did not answer, or an address answered from somewhere else | by default |
| — | An unresolved `\ref` or `\cite` written in plain LaTeX | `--strict-tex` |
| — | A `\label` in an opaque region that appears to collide with an `@id` | `--strict-tex` |
| — | A region that entered quarantine early, in a project that holds no construct, which is a coverage signal rather than a defect | `--strict-tex` |

Codes are assigned in two ranges: `XT2nnn` is always an advisory, and `XT1nnn` is a hard error **except in
the record family**, `XT1015`–`XT1019`, where the severity is stated per row above and only `XT1018` can
reach the exit code. A row without a code is not implemented yet.

`XT2002` is printed by default rather than behind `--strict-tex` for one reason: the shape it reports is
ExactTeX's own entry-token shape, not plain LaTeX. Measured on 2026-09-01 with
`grep -rhoE '(^|[^\\A-Za-z0-9@])@[A-Za-z]+\(' --include='*.tex' <corpus>` over the 548 `.tex` files in the
maintainer's workspace: every hit was `@ref(`, `@cite(` or `@id(` in an ExactTeX example, and none was prose.
One author's files, so it is an existence claim about the shape's rarity and not a measurement of LaTeX;
the command runs on any corpus. It stays an advisory because a rule that cannot see inside a
package cannot prove the word is not a command that package defines, and §1 admits no hard
error from bytes the author did not write as a construct. What it never does is fire on an address, a control
symbol, a tabular column specification, or an `@word` with no `(` — [`grammar.md`](grammar.md) §4 lists the
shapes, and `checking/05` pins them.

**Never scan inside an opaque region and treat what you find as checkable.** Such a scan matches inside a
`\newcommand` body, inside verbatim text, and inside an inactive `\if` branch. This was a design error caught
in review, and it is the reason the rule is written as a prohibition rather than a preference.

---

## 5 · Coverage

`xtex check` reports what fraction of the document it checked.

```
coverage = 1 − (bytes in opaque nodes ÷ bytes in all nodes)
```

Byte-weighted, over the parsed document, computed by `Document::coverage`. An empty document is `1.0` by
convention: there is nothing unchecked in it.

**Coverage is a drop signal, not a threshold.** No number is a passing grade, and the compiler never fails on
one. What is worth acting on is a *fall*: a file that was 60% checked yesterday and is 30% today gained a
construct the parser cannot model, or entered quarantine early. Comparing a project against a fixed target
would only measure how much LaTeX that project happens to contain.

The one place an absolute figure means something: a fully annotated file that still reports low coverage is
reporting a parser gap, and that is what [issue #36](https://github.com/camilochs/exacttex/issues/36) is.

This is the analogue of TypeScript's `any` and `noImplicitAny`, and it is the signal for supervising a draft
an agent wrote.

---

## 6 · Erasure

`erase(d)` is `d` with every ExactTeX construct replaced by the LaTeX it stands for and every opaque node
copied byte for byte.

Erasure emits **no** assertion, wrapper environment, or support package. This is binding
([`AGENTS.md`](../AGENTS.md) §4) and it is what makes property B testable at all: annotated and erased builds
are compared by rendering both and diffing the rasters. If emission injected anything, the two builds would
differ by construction and the property would be untestable rather than merely violated.

**The adoption property.** Removing annotations from a document the check accepts, each replaced by the
LaTeX it stands for, keeps it accepted. It rests on two premises about the scanner: every erased name is
still in scope as a plain label or an open name, and erasing one annotation changes nothing read at another.
The converse fails: annotating a name can add an error. Probe documents test it
(`tests/experiments/adopt-protocol/probes/run.sh`), and so does every paper the check accepts after
conversion, in the seven batches of `tests/experiments/`: none of 27,038 erasures in 1,229 papers was
refused (`E4-erasure/` of each batch; the counts are in
[`numbers.json`](../tests/experiments/numbers/numbers.json)).

Practical consequence for anyone extending the emitter: a typed block lowers to the LaTeX its fields
describe, plus `\centering` and nothing more. A block that "helpfully" adds a `\FloatBarrier`, or loads a
package its body needs, has broken the contract even when the PDF happens to look right.

`\centering` is the one exception and it is not an oversight in this list. It is part of what `\figure` and
`\table` *mean* here — the construct is a centred float, and an author who does not want one writes the
environment in LaTeX. The reasoning, and the rule that a second exception needs its own decision record, are
in [`decisions/0001`](decisions/0001-typed-emission-and-no-injection.md).

---

## 7 · Citations

A `@cite` key is reported absent only when the bibliography behind it was read **completely**.

The bibliography is one of two things and never anything in between:

| State | Meaning |
|---|---|
| `Complete` | Every declared resource was found and every entry's boundary located. |
| `Unavailable` | Something failed. No key may be called missing. |

There is deliberately no partial state. A key set assembled from two of three `.bib` files looks complete
and is not: every key from the third file becomes a false "undefined citation" pointing at a line the author
wrote correctly. One unreadable file therefore silences citation checking for the whole document, and the
diagnostic that survives is about the file, not about the citation.

`Unavailable` carries why:

- **`NoneDeclared`** — the document declares no bibliography.
- **`ComputedPath`** — a declaration whose path is built by a macro rather than written literally. It cannot
  be resolved without running TeX, which the compiler does not do.
- **`Unreadable`** — a declared resource was not found.
- **`UnparsableEntry`** — a resource was read and does not parse. Four shapes are detected, and they are the
  four that BibTeX itself rejects: a field value whose `{` never closes, an entry whose delimiter never
  closes, two fields with no comma between them, and a quoted value whose `"` never closes.

When the document contains at least one `@cite`, an `Unavailable` bibliography is reported as advisory
`XT2001` without being asked for. The construct requested a check; printing `coverage` and exiting `0`
without saying the check never ran would answer a question the compiler did not look at. The advisory names
the file and the reason, never a key, and the exit code stays `0` — `\bibliography{refs}` is plain LaTeX, and
§3 admits no hard error from it. A document with no `@cite` stays silent whatever state its bibliography is
in, which is the §11 invariant.

Keys are compared exactly, as Biber compares them. BibTeX ignores letter case in keys, so in a document
with no `\addbibresource` a key that differs only in case from a key of a `.bib` database resolves, and the
report is advisory `XT2005`, not an error. An entry written by hand in the document (`\bibitem{key}`) is matched
by LaTeX itself, exactly, and a citation that differs from it in case stays `XT1005`.

While the `.bib` is there to read, a `.bbl` is not part of the key set: it is what BibTeX wrote on its last
run, and a key in it says the citation prints today and nothing about the `.bib`. It decides one thing only. When a key is missing from a
`Complete` bibliography and the `.bbl` named after the root defines it — `\bibitem` from BibTeX, `\entry`
from Biber — the report is advisory `XT2003` and the exit code stays `0`, because the document builds with
that citation resolved. Published sources often ship this way: a `.bbl` made from a fuller `.bib` than the
one in the bundle (corpus campaign: five such citations in four of two hundred papers).

When a declared `.bib` is not there to read and the `.bbl` named after the root holds entries, the `.bbl` is
the bibliography: LaTeX builds that document from it and from nothing else, so a key cited and absent from it
prints "[?]" and is `XT1005`. Its keys are matched exactly, as LaTeX matches them. This is how most sources
are uploaded to arXiv, the `.bbl` without the `.bib`; reported as unavailable, such a bundle had none of its
citations checked (34 of 70 planted keys missed, all of them in bundles of this kind). The same holds when
the document declares no bibliography where the scanner reads, a `\addbibresource` inside a conditional for
example, and the `.bbl` is there. A bundle with neither file is still unavailable, `XT2001`.

Entries written in the document are read from the regions the scanner bounds. When recognition stopped
before the end of a file (a group that never closes, for one), the entries read before that point are a
subset, so the bibliography is unavailable and no key is called missing, `XT2001`: the same rule the label
inventory follows. A document whose keys all come from `.bib` files is not affected.

A `thebibliography` pasted into the document is read the way a `.bbl` is, whole: a label may hold a `]`
inside braces, and the key may stand on the line after a `%`, as ACM's style writes both.

### Where bibliographies are declared

Three forms, all found:

```latex
\bibliography{refs,extra}        % comma-separated, extension implied
\addbibresource{refs.bib}        % one path, extension written
\begin{thebibliography}{9}
  \bibitem{knuth1984} ...        % entries inside the document itself
  \bibitem[Knu84]{knuth1984b} ...
  \bibitem {knuth1986} ...       % a space before the key, which TeX skips
  \harvarditem[Knuth]{Knuth}{1997}{knuth1997} ...   % the harvard form natbib reads; the key is last
\end{thebibliography}
```

The third is not an edge case. Across 224 `.tex` files in the author's workspace, 14 files carry 501
`\bibitem` entries inline, against 39 `\bibliography{...}` declarations. A reader that handled only the
external form would report every key in those 14 files as missing.

Three details from the same sweep decide how the reader is written.

1. 18 of the 501 entries use the optional-label form `\bibitem[Knu84]{key}`, so skipping the label is
   required rather than defensive.
2. A further 10 occurrences of the word are `\verb+\bibitem+` inside prose about BibTeX, in 4 files that
   declare no bibliography at all. They are excluded before the reader runs, by the same `\verb` rule that
   governs every other construct — which is why the reader never sees them and those 4 files stay silent.
3. `\addbibresource` appears zero times. It is supported because `biblatex` documents use it, and that is a
   claim about the wider world, not about this corpus.

Declarations inside comments, verbatim, and math declare nothing — the scanner marks those regions excluded
before any of this runs.

### Why the key reader is written here

Issue #12 named the `biblatex` crate. It was measured against the hand-written key reader on 37 real `.bib`
files from the author's own projects:

| Outcome | Files |
|---|---|
| Identical key sets | 36 |
| `biblatex` failed to parse the file at all | 1 |

The one failure is `irace-package.bib`, shipped inside a widely used R package. It opens with an
`@preamble` that concatenates brace-delimited groups with `#`; the crate expects a quotation mark there and
stops. BibTeX accepts the file. Under the rule in §7, a parse failure is `Unavailable`, so adopting the
crate would silence citation checking for that document entirely — trading a dependency for lost coverage on
a file that works.

The key reader locates entry keys and nothing else. It does not read fields, resolve `@string` macros, or
interpret a value, because none of that is needed to answer the only question asked: does this key exist.
`@string`, `@comment` and `@preamble` declare no citation key and are skipped.

Validating the file is a separate job from reading its keys, and separating them is what makes it cheap. The
reader must be lenient and must never fail, because a failure silences citation checking for the whole
document. The validator is strict, and because a failure only reaches the author as an advisory it can
afford to be. Detecting a broken file does not require understanding a correct one, so no BibTeX parser is
involved and no dependency was added.

`@comment` is the one entry type BibTeX does not read: it skips to the next `@` and resumes there. So an
unbalanced brace inside a comment is not an error, and an entry a writer commented out by wrapping it is
still a database entry that resolves when cited. `@preamble` and `@string` are read, and BibTeX does reject
an unbalanced brace in either. Reproduce all of it with
[`tests/experiments/bib-validator`](../tests/experiments/bib-validator/), whose ground truth is BibTeX 0.99e
rather than a reading of the grammar.

Reproduce it with [`tests/experiments/bib-parser`](../tests/experiments/bib-parser/). The evidence above is
a single run over one author's corpus, and it is what the decision rests on. A corpus where the crate parses
everything and the hand reader disagrees anywhere would reverse it.

---

## 8 · References

An `@ref` — or `@cref`, `@Cref`, `@autoref`, `@pageref` — whose identifier neither an `@id` nor a
completely inventoried source `\label` declares is `XT1003`. A `@cref` list is checked one identifier at a
time. The symbol scope is the document root — its root file plus everything reached through `@import`.
The label inventory additionally follows literal `\include` and `\input` paths in readable content, matching
the assembly the author already wrote without changing emission. If any such file cannot be resolved, read or
parsed through the end, the whole inventory is unavailable: no name is called absent, and each `@ref` to a name
no `@id` declares is advisory `XT2009`, which names the cause.

A macro the document defines with at least one parameter and a body that uses none throws its arguments
away: `\newcommand{\hide}[1]{}` is how an author switches a passage off. LaTeX never sees a `\label` inside
`\hide{…}`, and the inventory does not hold it: it is no second declaration of a name the live passage
declares, and a reference to a name declared only there is `XT1003`.

A document may import the labels of another: `\externaldocument[prefix]{file}` of `xr` and `xr-hyper`, and
`\zexternaldocument` of `zref-xr`, read `file.aux`. The check reads it too. A name that file declares with
`\newlabel`, the prefix in front, is declared with the unknown type, and it takes no part in the check for a
second declaration. When the `.aux` is not among the files, no name can be called absent and `XT1003` becomes
advisory `XT2006`.

**`XT1003` is an error only when the name is written nowhere else.** Published LaTeX declares labels in more
ways than any list can hold: an alias of `\label`, a class's float macro that takes the name as an argument,
`label={x}` on `\lstinputlisting`, `legend to name=x` of pgfplots. So the check asks a question it can answer:
is the name written anywhere in the sources, apart from the references to it? The search covers text, the
arguments of commands, mathematics and both branches of a conditional, since TeX typesets one of them (what
`\iffalse` switches off does not count); it leaves out comments, verbatim regions, internal code between
`\makeatletter` and `\makeatother`, the text after `\end{document}`, the calls of macros that discard their
arguments, the environments the document switches off, and the arguments of reference and citation commands. If the name is there, the report is advisory
`XT2004`. If it is nowhere, the reference is to a typo or to a label that was deleted, and it is `XT1003`. Five
batches of two hundred arXiv papers stand behind the rule: of 426 undeclared-name reports that two readers
called no defect, 425 had the name written elsewhere, and of the 7 they called defects, none had. The
decision is recorded in [`decisions/0022`](decisions/0022-a-refusal-needs-a-defect-on-the-page.md).

A label can be declared by a command other than `\label`: an alias the author defined, a package's own
labelling command, a preamble macro. The inventory reads `\label` only, so it may be incomplete for a name
that the document passes to such a command, and a set that may be incomplete calls no name absent. When the
identifier of an unresolved `@ref` is the braced argument of a command that is neither a reference nor a
citation command (a name ending in `ref`, or containing `cite`), anywhere in the root's readable content, the
report is advisory `XT2004` and the exit code stays `0`. Improvement round 2 of the corpus campaign met this
in six of two hundred papers. The same advisory covers a `\label` written inside the body of a `lstlisting`,
`minted` or `Verbatim` environment: such a body can escape to LaTeX (`escapechar`, `escapeinside`), and whether
that `\label` runs depends on settings the compiler does not evaluate. A `\label` in a `verbatim` or `comment`
body declares nothing. The price is stated: an identifier that is truly undeclared and also happens to
be the argument of an unrelated command is an advisory where it could have been an error.

Two `@id` constructs declaring the same identifier in one root is `XT1001`, blamed on the later one. The
first declaration is not at fault for existing. An `@id` whose identifier a source `\label` also declares is `XT1001`
too, blamed on the `@id`: the annotation asked for the name to be unique, and LaTeX would resolve references
to one of the two with a warning. The `\label` is never itself the error, two plain `\label`s of one name are
not reported, and under an unavailable inventory nothing is.

`@cite` is excluded from this check even though it is also a reference: its keys come from a bibliography,
so it is answered by §7 instead. Answering it here would call an unread bibliography an absent key.

---

## 9 · Blame

Every diagnostic names which side of the compiler the offending bytes came from.

| Value | Meaning |
|---|---|
| `author-latex` | Bytes the author wrote as LaTeX and the compiler transported. |
| `xtex-construct` | Bytes the author wrote as ExactTeX syntax. |
| `xtex-generated` | Bytes the emitter produced from a construct. |
| `unresolved` | No map segment supports an answer. |

`unresolved` is a real value and it is used. Guessing is worse than admitting the map does not reach: a
compiler that blames the author for its own generated bytes gets abandoned after the second time.

Blame matters most for errors ExactTeX did not produce. When TeX fails, the source map converts its
`file:line` to an offset, finds the segment, and reports the origin — that is [issue
#14](https://github.com/camilochs/exacttex/issues/14) and it is why the map stores segments rather than
points.

---

## 10 · Diagnostics: two forms, one content

`xtex check` prints for a person. `xtex check --json` prints for a program. **Both carry the same
fields.** Neither form may hold something the other cannot express; a field added to one is added to both in
the same change.

The fields:

| Field | Meaning |
|---|---|
| `code` | `XT1001`…, stable across versions. |
| `severity` | `error` or `advisory`. |
| `blame` | One of the four values in §9. |
| `entity` | The class from §2, or `unknown-open`. |
| `name` | The identifier or key the diagnostic is about, when there is one. |
| `span` | File, byte offset, length, and the line/column derived from them. |
| `message` | One sentence, no trailing period, naming the thing rather than the rule. |
| `related` | Zero or more spans that explain the first, each with its own message. |

Beside the diagnostics, both forms carry two run-level facts: `coverage`, and `bibliography` — `complete`
with its entry count, or `unavailable` with the same reason §7 gives the advisory. A tool that wants to say
"your citations are actually being checked" reads it here instead of inferring it from the absence of
`XT2001`.

Human form:

```
error[XT1001]: identifier `fig:main` is already declared
  --> paper.xtex:88:14
   |
88 | \figure(fig:main) {
   |         ^^^^^^^^ declared again here
   |
  --> paper.xtex:41:9
   |
41 | @id(fig:main)
   |     -------- first declared here
   |
  blame: xtex-construct
```

JSON form, same diagnostic:

```json
{
  "code": "XT1001",
  "severity": "error",
  "blame": "xtex-construct",
  "entity": "figure",
  "name": "fig:main",
  "span": { "file": "paper.xtex", "offset": 2317, "length": 8, "line": 88, "column": 14 },
  "message": "identifier `fig:main` is already declared",
  "related": [
    {
      "span": { "file": "paper.xtex", "offset": 990, "length": 8, "line": 41, "column": 5 },
      "message": "first declared here"
    }
  ]
}
```

The LSP is a third rendering of the same record and adds nothing to it. If the LSP needs a field, it goes in
the table above first.

---

## 11 · What is never an error

- An unresolved `\ref` or `\cite` written in plain LaTeX.
- An unknown control sequence, environment, or package.
- Anything inside an excluded or quarantined region, except a construct that would reach the page there
  (`XT1023`, §3).
- Anything where one side of a comparison is `?`.
- A low coverage figure.
- A bibliography that could not be read — the advisory is about the file.

The invariant this protects is in [`AGENTS.md`](../AGENTS.md) §4: renaming a `.tex` to `.xtex` and changing
nothing must check clean, for a file that writes no reserved sequence in live text. It follows by construction from §1 and §3, not from care taken case by case.

The test that holds it is a property over the transport corpus, not a list of examples: for every file in
it, `check` on the renamed file must exit `0` and emit zero diagnostics of severity `error`.

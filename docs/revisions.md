# Revisions

A change model inside the file, rather than an editor feature bolted on beside it.

Word and Google Docs both track changes, and both keep them in a format no human reads and no version
control can diff. LaTeX has packages that mark changes in the source: `changes` and `trackchanges` record
attributed additions, deletions and replacements, with tools to accept or reject each, and `latexdiff` marks
the differences between two versions. None of them checks the document a proposal would leave, and none
keeps who decided.

Here the change is part of the document, and this document says what it means.

---

## 1 · Where a change lives

Split, and the split is the design:

| | Lives in | Why |
|---|---|---|
| The text of the change | the `.xtex` file | It is content. It belongs in the diff, in the commit, in the branch. |
| Who, when, and the conversation | `paper.xtexrev`, beside it | It changes many times per review and would bury the text's own diff. |

The consequence that matters: **losing the sidecar loses attribution, never text.** A `.xtex` whose
`.xtexrev` was deleted still renders every view correctly; it just cannot say who proposed what. The
reverse is not true and cannot happen, because the sidecar holds no content.

The second consequence is structural. The sidecar carries **no spans** — it is keyed by identifier alone. So
a sidecar cannot describe a change that crosses another one, and the non-overlap rule is not enforced but
inherited: brace nesting makes crossing intervals unrepresentable. The rule costs nothing to hold because
there is no way to write a violation.

---

## 2 · The four constructs

The grammar is in [`grammar.md`](grammar.md) §6. Their meanings:

| Construct | Means | In `--original` | In `--final` |
|---|---|---|---|
| `@add(c) {text}` | text proposed for insertion | nothing | `text` |
| `@del(c) {text}` | text proposed for removal | `text` | nothing |
| `@sub(c) {old -> new}` | one replaced by the other | `old` | `new` |
| `@note(c, on = c2) {text}` | a comment about `c2` | nothing | nothing |

`@note` never contributes bytes to any built document. It is a remark about another revision, and it exists
because a review is a conversation and the conversation should live where the change does.

Recognition is enabled inside revision content, so a proposed sentence may carry `@cite` and `@ref` and be
checked like any other prose. That follows the 33 measured revisions in the corpus containing `\ref`,
`\cite` or `\label`; treating the content as opaque would have made those dependencies invisible.

The check reads a revision as the final view carries it, every proposal taken as accepted. The body of an
`@add` and the new half of a `@sub` are read as the text around them is, their `\label` included. The body
of a `@del`, the old half of a `@sub` and a `@note` declare nothing and demand nothing:

| Document | `xtex check` |
|---|---|
| `@del(c1) {\section{Old}@id(sec:gone) text}` then `Section~@ref(sec:gone)` | XT1003: the final view has no `\label{sec:gone}` |
| `@sub(c1) {\section{Old}@id(sec:a) -> \section{New}@id(sec:a)}` then `Section~@ref(sec:a)` | passes: `sec:a` is declared once |
| `@del(c1) {\section{M}@id(sec:m)}` … `@add(c2) {\section{M}@id(sec:m)}` | passes: a section moved is declared once |
| `@del(c1) {see Section~@ref(sec:nowhere)}` | passes: the sentence is not in the final view |
| `@add(c1) {see Section~@ref(sec:nowhere)}` | XT1003 |

So a proposal that would break a reference says so while it is still pending, and one that moves or rewrites
a named passage does not raise a duplicate. `xtex check --original` reads the other side, the document with
every proposal rejected (§3).

---

## 3 · The three views

```
                       paper.xtex
                            |
        +-------------------+-------------------+
        |                   |                   |
   --original           --marked             --final
   before any        every change         every change
    change            visible              applied
```

- **`--original`** — the document as it stood before any revision. Every `@add` and `@note` contributes
  nothing, every `@del` contributes its text, every `@sub` contributes its left side.
- **`--final`** — the document with every revision applied. The mirror of the above.
- **`--marked`** — one document showing every change in colour, deletions struck through, for reading rather than
  submitting.

**Each view is one document.** There is no status, flag, or configuration that makes `--final` render two
ways. This is deliberate and it is why accepting is a source rewrite rather than a stored state: a stored
`accepted`/`pending` distinction would immediately raise "does `--final` include pending?", and either
answer gives the same file two final forms.

`--original` and `--final` are ordinary builds and property B holds for both. `--marked` is not — see §6.

### What each build checks

`xtex build` writes a view only when a check passes, and writes nothing when it reports an error
([`checking.md`](checking.md) §3). Which check depends on the view:

| View | The check it must pass | Same check by hand |
|---|---|---|
| `--final` (the default) | the source read as the final view, every proposal accepted | `xtex check` |
| `--original` | the original view itself: every file of the document read with every proposal rejected | `xtex check --original` |
| `--marked` | the same as `--final`; the original view is not checked for it | `xtex check` |

The original view is checked as a document of its own because the two views can disagree. A declaration that
only a pending `@add` supplies is in the final view and not in the original one:

```
$ xtex check paper.xtex          # passes
$ xtex build paper.xtex --original
error[XT1003]: identifier `sec:method` is not declared
  --> paper.xtex:5:17
  entity: section
  name: sec:method
  span: offset 125, length 10
  blame: xtex-construct
error: paper.xtex (original view) does not pass the check (1 error above); nothing was written
```

The mirror holds too: a declaration that a pending `@del` withdraws refuses `xtex build` and lets
`xtex build --original` write. An error of the original view is reported at the line and column of the source
the author edits, not of the view. Both documents are fixtures:
`tests/fixtures/revisions/09-a-declaration-only-a-pending-addition-supplies` and
`10-a-declaration-a-pending-deletion-withdraws`.

---

## 4 · Accepting and rejecting

```sh
xtex revise --accept change:qualified
xtex revise --reject change:qualified
xtex revise --accept-all
```

A decision on a change the document does not hold is `XT1002`, and the command exits 2:
`error: XT1002: revision 'nope' was not found`.

Accepting **rewrites the source**. The construct disappears and the text it argued for stays:

```latex
before:  The result is @add(change:qualified) {statistically significant} under both tests.
accept:  The result is statistically significant under both tests.
reject:  The result is under both tests.
```

That is what Word does when you accept, and it is the honest model: a change that has been accepted is no
longer a change, it is the document.

**Substitution is atomic.** `@sub(c) {old -> new}` becomes `new` or `old`, never both and never neither, and
never a file containing half of one. The whole file is written once, to a temporary path in the same
directory, then renamed over the original. A crash leaves the source untouched.

**Rejection is recorded, not discarded.** This is the one place the model beats Word. Rejecting appends the
removed text to the sidecar's history, so a review that threw away a paragraph can still produce it six
months later. The change's record moves to the history whole, so who proposed it, when and why stay there,
and the decision is written beside it (§5):

```toml
[[history]]
id         = "change:qualified"
kind       = "add"
author     = "reviewer-2"
at         = "2026-08-28T09:12:00Z"
message    = "The unqualified claim overstates the CI."
resolution = "rejected"
decided_by = "camilochs"
decided_at = "2026-08-29T11:04:00Z"
removed    = "statistically significant"
```

Word keeps the accepted text and loses the rejected text. Here both survive, one in the document and one in
the record.

**A note leaves with the change it is about.** Deciding a change, accepted or rejected, takes every
`@note(…, on = c)` on it out of the source, and each note, as written, goes into the change's `removed`. The
note's record moves to the history with the same decision, so no record is left without its construct for
the next `xtex build` to stop on (`XT1012`, §5). Deciding a note takes no other note with it.

### A decision that adds an error is refused

Each proposal is checked in the state it was proposed in, so a sequence of decisions can still go wrong.
Accepting `c2` below withdraws the name that `c1` refers to; rejecting `c1` afterwards keeps the reference
with nothing to declare it:

```latex
\section{Method}@del(c2) {@id(sec:method)}
Text.
@del(c1) {As Section~@ref(sec:method) shows, it works.}
```

So `xtex revise` checks what a decision would leave before it writes. It computes the source and the sidecar
after the decision, checks that source as `xtex check` does, and compares its errors with the errors of the
source as it is now, by code and name. When the state after holds an error the state before does not, it
writes nothing, neither the source nor the sidecar, and exits `1`:

```
$ xtex revise paper.xtex --accept c2
$ xtex revise paper.xtex --reject c1
error[XT1003]: identifier `sec:method` is not declared
  --> paper.xtex:5:17
  entity: section
  name: sec:method
  span: offset 80, length 10
  blame: xtex-construct
error: rejecting c1 would leave paper.xtex with 1 error it does not have now (above); nothing was written
```

Otherwise the decision is written as before. Three consequences:

- From a document the check accepts, every decision `xtex revise` writes leaves a document the check accepts.
- A document that already has errors can still be repaired: a decision that adds no error is written, even
  when errors remain.
- `--accept-all` is one decision, compared once. The state it leaves is the one `xtex check` reads, so on a
  document the check accepts it is written. The one exception is bytes that form a construct only once a
  revision is resolved: `Section~@add(c1) {@}ref(sec:x)` holds no reference while `c1` is pending, and one
  after it is accepted. That acceptance is refused like any other decision that adds an error.

There is no flag that writes a refused decision. The check runs with the revised file as its root, so a
decision in a file that another one imports is compared on that file alone. The command line is the
surface that refuses. The language server offers no decision, and `xtex_revise` in the WebAssembly module
answers with the state a decision leaves without checking it: a host composes it with `xtex_check_json`, as
it does for a build ([`checking.md`](checking.md) §3).

---

## 5 · The sidecar

`paper.xtexrev`, TOML, beside the `.xtex` it belongs to.

```toml
version = 1
document = "paper.xtex"

[[revision]]
id     = "change:qualified"
kind   = "add"
author = "reviewer-2"
at     = "2026-08-28T09:12:00Z"
message = "The unqualified claim overstates the CI."

[[revision]]
id     = "note:ci"
kind   = "note"
on     = "change:qualified"
author = "camilochs"
at     = "2026-08-28T14:30:00Z"
message = "Agreed. Rewriting with the interval."
```

| Field | Required | Meaning |
|---|---|---|
| `id` | yes | The identifier in the construct. Unique within the document root. |
| `kind` | yes | `add`, `del`, `sub` or `note`. Must match the construct. |
| `author` | yes | Free text. ExactTeX does not know what an account is. |
| `at` | yes | RFC 3339 timestamp. |
| `message` | no | Why. |
| `on` | notes only | The `id` this note is about. |

### The history

A decision (`--accept`, `--reject`, `--accept-all`) and `--prune` move a record from `[[revision]]` to
`[[history]]`. The history block keeps every field the record held, with the meaning it had, and adds four:

| Field | Meaning |
|---|---|
| `resolution` | `accepted` or `rejected`; `pruned` for a record that `--prune` moved. |
| `decided_by` | Who decided. Free text, like `author`. |
| `decided_at` | When, as an RFC 3339 timestamp. `at` stays the time of the proposal. |
| `removed` | The text the decision took out of the document: what a rejection threw away, what an accepted deletion removed, the half of a substitution that lost, and the notes that left with the change. Empty when it took nothing out, and for a note that left with its change, whose text is in the change's `removed`. |

Sidecars written before #311 hold the decision as `by` and `at`, and no proposer or message. They still
parse: the reader checks the `[[revision]]` records and skips the history.

### Identity is by `id`, and it is one-to-one

Three rules make the mapping deterministic, which is what the issue's exit criterion asks for:

1. A change whose identifier is that of an `@id` or of another change is `XT1001` in `xtex build` and
   `xtex revise`; `xtex check` does not compare change identifiers. So one identifier names at most one
   construct.
2. Two `[[revision]]` blocks with the same `id` is `XT1010`. So one identifier names at most one record.
3. `kind` in the record must match the construct's keyword, `XT1011`. A record that says `add` against a
   `@del` is a corrupted pairing rather than a rename.
4. The sidecar's `document` must name the file it sits beside, `XT1013`. One naming a different file is
   paired with the wrong source, and every record in it would be judged against constructs it was never
   about. The same code covers a sidecar that cannot be read at all.

`xtex build` raises `XT1010`–`XT1013`, `xtex revise` raises all but `XT1013`, and `xtex check` raises none
of them.

### Orphans, in the two directions that are not the same

**A record with no construct** — someone deleted the `@add` by hand and left the record. This is `XT1012`, a
hard error, and `xtex revise --prune` fixes it by moving the record to `history`.

**A construct with no record** — the change is in the document, its attribution is not. This is an
**advisory**, never an error. The document builds, every view is correct, and the only loss is that ExactTeX
cannot say who proposed it. That is exactly the cost §1 chose to accept, so failing on it would contradict
the design.

The asymmetry is the point. The file is authoritative for content; the sidecar is authoritative for
attribution. A missing sidecar is a smaller problem than a missing document, and the errors say so.

Note that `XT1012` is a hard error with no explicit construct behind it, which the invariant in
[`AGENTS.md`](../AGENTS.md) §4 otherwise forbids. The scope of that invariant is *ordinary LaTeX*: a
renamed `.tex` must check clean, and it does — a document with no `.xtexrev` has no records to orphan. A
`.xtexrev` is ExactTeX's own artefact, and an inconsistency inside it is ours to report.

---

## 6 · The marked view injects, and it is the only thing that does

`--marked` emits colour and strikethrough, so it emits commands no field asked for and loads the packages
that provide them. That is injection, forbidden everywhere else by
[`decisions/0001`](decisions/0001-typed-emission-and-no-injection.md).

It is permitted here, bounded by three conditions:

1. **`--marked` output is never the artefact of record.** It is written to a distinct filename and is not
   what a journal receives.
2. **Property B does not cover it.** The property says annotating must not change the rendered page. The
   entire purpose of this view is to change the rendered page, so applying the property to it would be a
   category error rather than a violation.
3. **The normal build is unaffected.** `xtex build` on the same source emits the same bytes whether or not
   `--marked` was ever run.

How the view colours a change, learned on a manuscript under review (#180, #181):

- **Nothing before `\begin{document}` wears a colour.** A preamble revision is emitted as its final
  text; a wrapped `\usepackage` made LaTeX insert `\begin{document}` in the preamble.
- **The document loads its packages first** (#336, #342). Two lines after `\documentclass` prepare a hook that
  runs before `\begin{document}` and adds only what is missing: `xcolor` where no colour package was loaded,
  `ulem` where the document has none. So no option can clash, wherever it was given, and an author's own `\sout`
  or `\xout` keeps its meaning: the strike is `\xtexsout`, a copy of the one in `ulem`. The hook also names `RED` and `BLUE`, for a class that sets its title in capitals,
  and rewrites colours for the PDF where `[dvips]{graphicx}` left them in PostScript.
- **`\xtexsout` and `\textcolor` only for inline halves**: short, without a paragraph break, a sectioning
  command, an item, a caption, `\verb`, an environment, or a long brace group (`\xtexsout{\new{…}}` sets the argument in one
  unbreakable box). Only a deletion is struck; the old half of a substitution is red without the strike,
  because the blue half beside it already says it was replaced, and a struck box breaks the line where
  the reader compares the two (#196). Anything else takes a block route: `\begingroup\color{red} … \endgroup` for a
  deleted half, with sectioning commands starred and `\label`/`@id` dropped so the deleted copy neither
  numbers nor defines, and with its `\caption` between `\xtexcount` and `\xtexuncount`, which give its number
  back; `\xtexon{blue} … \xtexoff` for an added half. That pair sets the colour with no group, because a kept
  `\label` after an added `\section`, `\caption` or `\item` has to find its number.
- **The strike stops at a footnote and boxes a citation** (#337). `\xtexsout` reads its argument word by word and
  holds neither. `@del(a) {see\footnote{n} it}` is emitted as
  `\textcolor{red}{\xtexsout{see}\footnote{\textcolor{red}{\xtexsout{n}}}\xtexsout{ it}}`. A `\cite` of one or two entries, a
  `\cref`, an `\autoref` or a `\qty` goes in an `\mbox`; a longer citation, which has to break its line, stands
  between two strikes, red. A note inside a group or a formula, `\emph{see\footnote{n}}`, leaves no place to
  stop: the whole deletion is red without the strike.
- **A citation that ends a half is closed with `{}`** (#343). `revtex4-1` with `citeautoscript` looks past a
  citation for the full stop, and a brace there stops the run.
- **Notes, figures and tables take the colour inside** (#344). LaTeX sets them apart, where the colour around them
  does not reach: `@add(a) {new\footnote{n}}` is emitted as `\textcolor{blue}{new\footnote{\color{blue}n}}`. So
  does a caption, which the package `caption` sets in the normal colour.
- **An environment left open stands between its colours** (#345). `@add(a) {as \begin{table}\caption{N}}` colours
  `as` and the caption, each on its own and with no group, so the text after the table keeps its colour, and a
  `\centering` or a `\label` in the kept text works as in the final document. `\begin{…}` inside `\verb` or a
  code listing opens nothing. Where both halves of a substitution open an environment, the kept text ends only
  one, and the marked view prints the new half alone.
- **Table rows are marked cell by cell** (#335). TeX does not find `&` or `\\` inside a group, so a colour
  around a whole row took the row out of its table. `@add(r) {c & 3 \\}` is emitted as
  `\textcolor{blue}{c} & \textcolor{blue}{3} \\`; a rule stays as written, and `\multicolumn` takes the colour
  inside its last argument. A cell of several lines (`\makecell{a\\b}`) is red without the strike.
- **A substitution in a table keeps the columns of the new text.** Old rows that end in `\\` stand above the new ones.
  Part of a row, `@sub(r) {c & 3 -> c & 4}`, is compared by cell: the new value goes beside the old one, and a
  cell that does not change has no colour. Where the cells themselves changed, `@sub(r) {5 & 6 ->
  \multicolumn{2}{c}{n/a}}`, the old text stands in the first new cell.
- `&`, a rule and `\multicolumn` say that a text is table rows. `\\` alone says it only where the innermost
  open environment of the same file is a table (`tabular`, `longtable`, `tabularx` and the like). In a file that
  a table reads in, or in a table environment the document defines, a row of one cell is marked as prose, and
  the marked view may not compile.

Recorded as [`decisions/0002`](decisions/0002-the-marked-view-may-inject.md), because decision 0001 says a
second exception to no-injection needs its own record.

---

## 7 · What this does not do

- **No merge.** Two people editing the same `.xtex` resolve it in git, like any other file. ExactTeX has no
  opinion about branches.
- **No identity.** `author` is a string. There is no account, no signature, no verification that the person
  named is the person who typed.
- **No UI.** The constructs and the sidecar exist so that a UI can be built on them. That is deliberate
  sequencing, not an omission: a change model designed around a particular editor's affordances stops being
  a document format.
- **No automatic identifiers.** `@add(c1)` is named by whoever writes it, like every other identifier.
  Generating them is a job for the tool that inserts revisions, not for the language.

## 8 · A revision in a file that is not a source

A `.bib` can carry the same constructs — a host that lets a reviewer propose a bibliography entry
writes an `@add` there, with `refs.xtexrev` beside it, as it would for `paper.xtex`. What differs is
who reads the file: not the scanner building a document, but the check collecting citation keys, the
claims inventory and BibTeX. Each of them reads the **final view** of the bytes, every construct
resolved as if accepted (`review::view_bytes`), because that is the view the sources are checked in: a
proposed citation and the proposed entry it cites are consistent together, and an entry proposed for
deletion has no key. Met raw, a construct made the bibliography unparsable, and an
unparsable bibliography silences every missing-key diagnostic — the failure that motivated this
(2026-09-06).

The wasm surface offers the same view of any file's bytes (`xtex_text_view`), so a host hands BibTeX
the view rather than the construct. The CLI does not rewrite a `.bib`: `xtex build` emits the
document's views, and a `.bib` with pending revisions is resolved with `xtex revise` before BibTeX
runs.

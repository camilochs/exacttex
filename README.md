<p align="center">
  <img src="docs/assets/exacttex-logo.svg" alt="ExactTeX" width="420">
</p>

<p align="center"><strong>Know whether your document is sound before you look at the PDF.</strong></p>

<p align="center">
  <a href="https://github.com/camilochs/exacttex/actions/workflows/rust.yml"><img src="https://github.com/camilochs/exacttex/actions/workflows/rust.yml/badge.svg" alt="CI"></a>
  <img src="https://img.shields.io/badge/license-MIT-5a23ee" alt="MIT">
  <img src="https://img.shields.io/badge/dependencies-0-082768" alt="zero dependencies">
  <a href="https://github.com/camilochs/exacttex/releases"><img src="https://img.shields.io/github/v/release/camilochs/exacttex?label=release&color=082768" alt="latest release"></a>
  <img src="https://img.shields.io/badge/rust-1.88%2B-5a23ee" alt="Rust 1.88 or newer">
  <a href="https://camilochs.github.io/exacttex/"><img src="https://github.com/camilochs/exacttex/actions/workflows/docs.yml/badge.svg" alt="docs"></a>
</p>

ExactTeX is LaTeX with optional, checked declarations. You name the objects you want checked; everything
else stays ordinary LaTeX and comes out unchanged. Rename a `.tex` file to `.xtex` and it still compiles,
unless it already writes one of the language's reserved sequences, such as `@ref(`. Annotate as much or as
little as you want. What you annotate is checked.


The article I had in mind when creating ExactTeX contains many elements (figures, tables, algorithms, etc.). If you write `\ref{tab:runtime}` in a table (`\label{tab:runtime_1}`), the compiler will flag an error before the PDF prints the incorrect word and no one notices, since the reference `tab:runtime` does not exist. That’s what I expected, but LaTeX doesn’t work that way. Instead, it would display the PDF with a silent `??` symbol, along with cryptic log messages. That’s exactly what I wanted to fix.

You can try ExactTeX in the browser at [Vitela](https://vitela.artificialfallibility.com/), an editor built on
the compiler's WebAssembly build. The checks run locally in the page.

<p align="center">
  <img src="docs/assets/vitela-undeclared.png" alt="Vitela: a misspelled reference, underlined as you type, with the compiler's answer on hover" width="760">
</p>

---

## What it does

**Errors in your own words.** ExactTeX does not typeset. `xtex compile` hands the emitted LaTeX to the engine
you name (`tectonic` by default), reads the `.log` it leaves, and maps each warning back through the source
map to the entity that encloses it. When a table is too wide, TeX says:

```
Overfull \hbox (99.82014pt too wide) in paragraph at lines 7--10
```

ExactTeX says:

```
warning[TEX]: table `tab:wide` overflows its line by 99.82014pt
  TeX said: Overfull \hbox (99.82014pt too wide) in paragraph at lines 7--10
  emitted at build/wide.tex:7
  corresponds to wide.xtex:3:1
```

Same fact, with the name you gave the table. That is what the annotations are for: they give the tooling
names to use.

**Revisions inside the file.** Word keeps tracked changes inside the `.docx`, so other tools can propose
edits you accept or reject. LaTeX has packages that mark changes in the source, such as `changes`, but
nothing checks the document a proposal would leave.
ExactTeX puts the change model in the file format. A proposed change is text in the document:

```latex
The gain is @sub(change:gain) {dramatic -> consistent} across both corpora.
```

The file still builds. `xtex build paper.xtex --marked` prints the change for reading, old text in red
and new text in blue:

```latex
The gain is \textcolor{red}{dramatic}\textcolor{blue}{consistent} across both corpora.
```

`--original` and `--final` build the document without the change and with it. Accepting is a rewrite of the
source, and a change that has been accepted is no longer a change:

```sh
xtex revise paper.xtex --accept change:gain
```

```latex
The gain is consistent across both corpora.
```

A sidecar file, `paper.xtexrev`, records who proposed each change and when. Rejecting keeps the removed text
there, so a paragraph thrown away in review can still be produced six months later. A coauthor, a reviewer
or a coding agent can propose; only the author accepts. The model is in [docs/revisions.md](docs/revisions.md).

**Plain LaTeX out.** Your journal receives a `.tex` file. This block:

```latex
\figure(fig:runtime) {
  src     = "figures/runtime.pdf"
  width   = 80%
  caption = {Runtime architecture for \emph{multi-agent} systems}
}
```

is emitted by `xtex build` as:

```latex
\begin{figure}
  \centering
  \includegraphics[width=0.80\linewidth]{figures/runtime.pdf}
  \caption{Runtime architecture for \emph{multi-agent} systems}
  \label{fig:runtime}
\end{figure}
```

and `@ref(fig:runtime)` becomes `\ref{fig:runtime}`. Everything you did not annotate is carried around the
compiler untouched, so the emitted file is yours to keep if you stop using ExactTeX tomorrow.

---

## Try it

There are no prebuilt binaries yet. With a [Rust toolchain](https://rustup.rs) (1.88 or newer), one
command builds and installs the compiler; it has no dependencies to fetch:

```sh
cargo install --git https://github.com/camilochs/exacttex xtex-cli
```

Then, on the example in this repository:

```sh
git clone https://github.com/camilochs/exacttex
cd exacttex
xtex check examples/hello.xtex
```

```
coverage: 11.8%
bibliography: unavailable — the document declares no bibliography
```

The file is ordinary LaTeX with one section annotated. `coverage` is the share of the document under
check. Now misspell the reference: change `@ref(sec:results)` to `@ref(sec:resutls)` and check again.

```
error[XT1003]: identifier `sec:resutls` is not declared — did you mean `sec:results`?
  --> examples/hello.xtex:6:30
  entity: section
  name: sec:resutls
  span: offset 106, length 11
  --> examples/hello.xtex:4:22: `sec:results` is declared here
  blame: xtex-construct
```

Plain LaTeX would have typeset a `??` and said nothing.

Renaming is a command, and it follows every reference across the project:

```sh
xtex rename paper.xtex sec:results sec:findings
```

```
paper.xtex: 1 renamed
```

**In your editor.** The same checks run as you type through a language server:

```sh
cargo install --git https://github.com/camilochs/exacttex xtex-lsp
```

`xtex-lsp` speaks LSP over stdin and stdout and takes no arguments. Point your editor's "custom language
server" setting at it for `.xtex` files. It answers diagnostics on every keystroke, hover, completion, go to
definition and rename. The protocol it speaks, message by message, is in [docs/lsp.md](docs/lsp.md).

---

## What it looks like

```latex
\documentclass[11pt]{article}
\usepackage{amsmath}

\begin{document}
\section{Introduction}@id(sec:intro)

We argue the opposite in Section~@ref(sec:model), and
@cite(knuth1984) showed that cost grows with $n$.

The architecture is shown in Figure~@ref(fig:runtime).

\figure(fig:runtime) {
  src     = "figures/runtime.pdf"
  width   = 80%
  caption = {Runtime architecture for \emph{multi-agent} systems}
}

@import("sections/model.xtex")

Ordinary LaTeX keeps working: \emph{emphasis}, $E = mc^2$, \citep{blum2020}.
\end{document}
```

There are two levels of annotation. `@id(x)` attaches to any LaTeX construct and gives you checked
references and `xtex rename`; theorems and algorithms work without ExactTeX knowing what they are. A typed
block such as `\figure(x)` also gives the compiler fields to check: the image exists, a length has a valid
unit, and every field is well formed.

---

## Checked names and the unknown type

Most of a document is LaTeX the compiler does not model. That is the normal state, and the language is
built for it.

Every name has one of six classes, or the unknown type `?` (printed `unknown-open`):

| Class | Where it comes from |
|---|---|
| `Figure`, `Table` | `@id` inside a `figure` or `table` float or after a `\captionof`, or a typed block: `\figure(fig:x)`, `\table(tab:x)` |
| `Section`, `Appendix`, `Algorithm`, `Equation` | `@id` attached to the LaTeX construct |
| `?` | a plain `\label`, and an `@id` anywhere else |

`xtex inventory paper.xtex` prints this table for your document: one line per identifier, with its class,
how many references use it, and where it was declared.

The unknown type comes from gradual typing (Siek and Taha, 2006). It is consistent with every class, so a
name declared by a plain `\label` is checked only for existence.

Comparison is consistency rather than equality. The whole checking policy is two lines:

```
A ~ B   if and only if A == B, or both are Section or Appendix   <- this can fail
? ~ T   for every T                                         <- this never fails
```

`?` is consistent with every class, so a name declared in plain LaTeX is never compared by kind. `?` means
the compiler has no grounds to judge, and nothing more.

Two consequences follow.

Renaming a `.tex` to `.xtex` and changing nothing checks clean unless the file writes a reserved sequence in
live text. Removing annotations from a document the check accepts keeps it accepted. That is the adoption
property, after the gradual guarantee (Siek, Vitousek, Cimini and Boyland, SNAPL 2015), and it is why the
on-ramp works.

You choose how much to annotate, and the compiler reports how much you chose. `xtex check` prints coverage,
the fraction of the document it checked. It is the analogue of `any` and `noImplicitAny`. The trend
matters more than the number: a file that went from 60% to 30% gained something the parser cannot model.

One check that no other tool I ran performs: `Figure~@ref(tab:main)` on a table. The sentence says figure
and the declaration says table. LaTeX compiles it and prints the wrong word; ExactTeX rejects it (XT1020).
The prefix is compared too: `@ref(fig:main)` pointing at a `\table(fig:main)` draws the advisory XT2007,
since the printed page is the same. See [`docs/checking.md`](docs/checking.md) and
[`docs/decisions/0019`](docs/decisions/0019-prose-is-a-checked-side.md).

---

## How it is built

![ExactTeX architecture](docs/assets/architecture.svg)

One core with no dependencies. Three thin surfaces (terminal, editor, browser) call it, and a parity suite
in CI keeps their output byte-identical. Unannotated bytes never enter the pipeline; they are carried
around it. The full description is in [docs/architecture.md](docs/architecture.md).

External verification (bibliography entries, URLs, DOIs and repositories checked against live sources) is a
separate step. It writes a dated record, and the compiler replays that record offline, so a compile never
touches the network. See [docs/verification.md](docs/verification.md).

---

## How early this is

The compiler is still young. And yes, I built it with agents; without them, it would have taken months. The design, however, is mine.

---

## Documentation

<https://camilochs.github.io/exacttex/> has the language specification, what the compiler calls an error,
the change model, the WebAssembly and LSP surfaces, and every accepted decision with its evidence. The same
pages live in [`docs/`](docs/), one Markdown file each.

Two documents bind anyone changing the code: [`PHILOSOPHY.md`](PHILOSOPHY.md) (what may be claimed) and
[`AGENTS.md`](AGENTS.md) (invariants and workflow).

---

## License

MIT. See [`LICENSE`](LICENSE).

An [AF Labs](https://labs.artificialfallibility.com/) project.

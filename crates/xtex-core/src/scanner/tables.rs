//! Every classification table the scanner consults, in one place.
//!
//! Each table is transcribed from a source named beside it, and this file
//! is where `grammar.md` §8's lists are checked against the code — the
//! defects the external corpus found lived in that seam, not in the loop.

use super::EntryToken;
use crate::signatures::Argument;

/// How many adjacent groups an unknown command may claim before the parser
/// stops rather than guess that the next one is prose.
///
/// `docs/grammar.md` §8 fixes this at sixteen and says what would change it: a
/// real command absent from the databases with more arguments, or a documented
/// collision after a shorter run.
pub(crate) const MAX_UNKNOWN_COMMAND_GROUPS: usize = 16;

/// Environments whose bodies are copied rather than read.
///
/// Seeded from what a shallow LaTeX parser that handles real papers already
/// skips — `TexSoup`'s list, which names three this project had missed:
/// `Verbatim` from `fancyvrb`, `verbatimtab`, and `listing`. Extended per
/// project by `xtex.toml`.
///
/// `comment` is the environment of the `comment` package (v3.8, Victor
/// Eijkhout, CTAN, read 2026-09-02): "All text between `\comment` ...
/// `\endcomment` or `\begin{comment}` ... `\end{comment}` is discarded."
/// Nothing in it is typeset, so nothing in it is a construct; read as prose
/// it declared labels and cited keys from a commented-out draft (corpus
/// E2, arXiv 2601.02404, 33 constructs in one 690-line comment).
///
/// `Sinput`, `Soutput` and `Scode` are where Sweave puts R code and its
/// output. `Sweave.sty` (R sources, `share/texmf/tex/latex/Sweave.sty`, read
/// 2026-12-02) defines the three with `\DefineVerbatimEnvironment{…}{Verbatim}`.
/// Read as prose, a `$` of R code opened inline math and hid the `\label`
/// between two blocks (arXiv 1803.08424, #217).
pub const DEFAULT_VERBATIM_ENVIRONMENTS: &[&str] = &[
    "verbatim",
    "verbatim*",
    "Verbatim",
    "verbatimtab",
    "listing",
    "lstlisting",
    "minted",
    "comment",
    "Sinput",
    "Soutput",
    "Scode",
];

/// Environments whose bodies are display math.
///
/// Transcribed from amsmath 2.17z (`amsmath.dtx`, 2025-07-09): its top-level
/// display definitions are equation, gather, align, alignat, xalignat,
/// xxalignat, flalign, and multline, with starred definitions where listed
/// here. `aligned`, `gathered`, `split`, and `cases` are inner structures, so
/// an occurrence of one cannot close the outer display region.
///
/// The kernel's own displays are transcribed from `ltmath.dtx` (2026-06-01
/// v1.2p): `eqnarray` and `eqnarray*` open with `\dollardollar@begin`, and
/// `displaymath` is `\[`. `math` is `\(` — inline, and not listed here.
/// Read as prose, an `eqnarray` body offered its closing `\label` to
/// recognition (corpus E2, arXiv 2301.00068).
pub(crate) const DISPLAY_MATH_ENVIRONMENTS: &[(&str, &[Argument])] = &[
    ("align", &[]),
    ("align*", &[]),
    ("alignat", &[Argument::Mandatory]),
    ("alignat*", &[Argument::Mandatory]),
    ("displaymath", &[]),
    ("eqnarray", &[]),
    ("eqnarray*", &[]),
    ("equation", &[]),
    ("equation*", &[]),
    ("flalign", &[]),
    ("flalign*", &[]),
    ("gather", &[]),
    ("gather*", &[]),
    ("multline", &[]),
    ("multline*", &[]),
    ("xalignat", &[Argument::Mandatory]),
    ("xalignat*", &[Argument::Mandatory]),
    ("xxalignat", &[Argument::Mandatory]),
];

/// Every fixed `@`-keyword, longest first so that `@import` is tried before
/// `@id`. Citation and reference commands are not here: their keyword is
/// the LaTeX command's own name, read from [`DEFAULT_CITE_COMMANDS`] and
/// [`DEFAULT_REF_COMMANDS`].
pub(crate) const AT_TOKENS: &[EntryToken] = &[
    EntryToken::Import,
    EntryToken::Note,
    EntryToken::Add,
    EntryToken::Del,
    EntryToken::Sub,
    EntryToken::Cite,
    EntryToken::Id,
];

/// The citation commands a construct may name, longest first.
///
/// A citation construct is a LaTeX citation command written with `@`, so this
/// is a list of real command names rather than a vocabulary of our own. The
/// kernel provides `cite`; `natbib` provides `citep` and `citet`; `biblatex`
/// provides `textcite` and `parencite`. `docs/grammar.md` §4.
///
/// All five map to one [`EntryToken::Cite`]. Which command was written is in
/// the construct's own bytes, and the emitter reads it there — a variant per
/// command would put the same information in two places.
pub const DEFAULT_CITE_COMMANDS: &[&str] = &["parencite", "textcite", "citep", "citet", "cite"];

/// The reference commands a construct may name, longest first.
///
/// The same rule as citations: a reference construct is a LaTeX reference
/// command written with `@`, checked exactly as `@ref` is. The kernel
/// provides `ref` and `pageref`; `hyperref` provides `autoref`; `cleveref`
/// provides `cref` and `Cref`. All five map to one [`EntryToken::Ref`], and
/// the emitter reads the command from the construct's own bytes.
///
/// `cref` and `Cref` accept a comma-separated list; the other three take
/// one identifier, and `\autoref{a,b}` is an undefined reference in LaTeX
/// itself — compiled to check, not recalled. `docs/grammar.md` §4.
pub const DEFAULT_REF_COMMANDS: &[&str] = &["pageref", "autoref", "Cref", "cref", "ref"];

/// The reference commands whose argument may name several identifiers.
pub const LIST_REF_COMMANDS: &[&str] = &["Cref", "cref"];

/// Whether `@word(` — a shape no construct claims — is close enough to one to
/// be worth telling the author about.
///
/// The bytes are transported either way; the advisory exists because
/// `@eqref(eq:x)` in prose reaches the PDF as literal text with exit 0,
/// which is worse than an unsupported command. The families are the
/// reference and citation vocabularies, the construct keywords in any
/// letter case, and any command the signature table knows. A word outside
/// them — `@home(` in a sentence — is left alone: an advisory that fires on
/// prose trains its reader to ignore it.
pub(crate) fn looks_like_a_construct_word(word: &[u8]) -> bool {
    let lower: Vec<u8> = word.to_ascii_lowercase();
    lower.ends_with(b"ref")
        || lower.windows(4).any(|window| window == b"cite")
        || matches!(
            lower.as_slice(),
            b"id" | b"import" | b"add" | b"del" | b"sub" | b"note"
        )
        || crate::signatures::is_known(word)
}

/// Commands whose argument is a *definition* rather than content.
///
/// The distinction §8 is actually about. A `\label` inside `\caption{…}` is a
/// real declaration — that argument is typeset. The same `\label` inside a
/// `\newcommand` body is not: nothing there has happened yet, and it may never
/// happen.
pub const DEFINITION_COMMANDS: &[&str] = &[
    "newcommand",
    "renewcommand",
    "providecommand",
    "newenvironment",
    "renewenvironment",
    "def",
    "edef",
    "gdef",
    "xdef",
    "csname",
];

/// The offset just past a command at `at` and every argument it claims.
///
/// For a command with a known signature, the arguments are exactly the ones the
/// signature selects. For one with no signature, §8 allows a run of adjacent
/// balanced groups to be treated as its arguments, bounded at sixteen — beyond
/// that the parser stops rather than assume the seventeenth group is prose.
/// Bytes that never begin a single-token mandatory argument.
///
/// A mandatory argument may be one token — `\\newcommand\\foo{}` is real LaTeX.
/// But these bytes open some *other* xparse argument form, so meeting one where
/// a mandatory argument was expected means the signature does not describe this
/// call. See `docs/grammar.md` §8.
pub(crate) const ARGUMENT_OPENERS: &[u8] = b"[<(*";

/// Known commands whose final mandatory argument is prose.
///
/// A caption is a sentence; treating it as data made `@ref(fig:x)` inside
/// one emit literally into the PDF with exit 0 — Phase 0a's gap 3, decided
/// as issue #83. Each entry is transcribed against its signature in the
/// table above; a command absent from the signature table cannot be listed.
///
/// `title`, `author`, `date` and `thanks` joined the list on 2026-08-31,
/// each with its signature transcribed first. A title page is prose: a
/// proposed deletion of an author's name showed in the margin, resolved
/// against the source, and then emitted its own construct into the PDF —
/// recognition and emission disagreed because this list was the only thing
/// deciding, and they were not on it.
///
/// `abstract` joined on 2026-11-20 (issue #207): Springer's sn-jnl class
/// takes the abstract as `\\abstract{...}`, and a proposal inside it was
/// invisible, so Accept answered XT1002 on a real paper.
///
/// `item` is not here because its prose lives in its *optional* argument;
/// see [`TEXT_OPTIONAL_COMMANDS`].
pub(crate) const TEXT_MANDATORY_COMMANDS: &[&[u8]] = &[
    b"abstract",
    b"author",
    b"caption",
    b"chapter",
    b"date",
    b"emph",
    b"footnote",
    b"footnotetext",
    b"mbox",
    b"paragraph",
    b"part",
    b"section",
    b"subparagraph",
    b"subsection",
    b"subsubsection",
    b"textbf",
    b"textit",
    b"thanks",
    b"title",
    b"underline",
];
// `\texttt` is deliberately absent, against the issue's first list: it is
// the code font, and `\texttt{@ref(x)}` is how prose *shows* the literal
// token — fixture revisions/04 exists to hold exactly that. Converting it
// would corrupt any document that documents ExactTeX.

/// Known commands whose optional argument is prose.
pub(crate) const TEXT_OPTIONAL_COMMANDS: &[&[u8]] = &[b"item"];

/// The conditionals of TeX and of the engines built on it, each named by the
/// letters after `\if`: `""` is `\if` itself, `"x"` is `\ifx`.
///
/// Transcribed from `l3names.dtx` of the LaTeX Project (released 2026-01-19,
/// TeX Live 2026, `source/latex/l3kernel/l3names.dtx`), which gives every
/// primitive of every engine a name of its own: TeX's at its lines 242–258,
/// e-TeX's at 485–487, pdfTeX's at 620–622 and 676, XeTeX's `\ifprimitive`
/// at 800, LuaTeX's at 867 and 969–970, pTeX's at 1187–1196. LaTeX's own
/// conditionals are made with `\newif` and all carry an `@` (`latex.ltx` of
/// 2025-11-01, read for this list: 42 `\newif\if…`, none without one), so the letters stop
/// at the `@` and `\if@twocolumn` reads as `\if`, which opens a region and
/// is closed by the same `\fi`.
///
/// Before #288 every `\if…` opened a region but `\ifthenelse` and `\iff`,
/// and etoolbox's `\iftoggle{…}{…}{…}`, which has no `\fi`, sent the rest
/// of the file to quarantine.
const PRIMITIVE_CONDITIONALS: &[&str] = &[
    // TeX
    "",
    "case",
    "cat",
    "dim",
    "eof",
    "false",
    "hbox",
    "hmode",
    "inner",
    "mmode",
    "num",
    "odd",
    "true",
    "vbox",
    "vmode",
    "void",
    "x",
    // e-TeX
    "csname",
    "defined",
    "fontchar",
    // pdfTeX
    "pdfabsdim",
    "pdfabsnum",
    "pdfprimitive",
    "incsname",
    // XeTeX and LuaTeX
    "primitive",
    "condition",
    "absdim",
    "absnum",
    // pTeX
    "dbox",
    "ddir",
    "jfont",
    "mbox",
    "mdir",
    "tbox",
    "tfont",
    "tdir",
    "ybox",
    "ydir",
];

/// Whether `\if<name>` opens a conditional: a primitive, or a name the
/// file declares with `\newif` (`declared`, from
/// [`super::regions::declared_conditionals`]). Any other `\if…` control word
/// is an ordinary command, read by the signature table like any other.
///
/// The name is everything after `\if`, and the comparison is against the
/// complete name, so `\iffalse` is not `\iff`. One rule, called from the
/// opening site, the nested-count site and the `\else` search, so they
/// cannot drift apart.
pub(crate) fn opens_a_conditional(name: &[u8], declared: &[Vec<u8>]) -> bool {
    PRIMITIVE_CONDITIONALS
        .iter()
        .any(|primitive| primitive.as_bytes() == name)
        || declared.iter().any(|known| known == name)
}

/// Whether `bytes` begins with the `\fi` that closes a conditional: the
/// whole control word, the next byte not a letter.
///
/// A prefix test closed the region at `\fill`, `\figurename` or `\fixme`,
/// and the rest of the branch was read as prose (#271; 37 of the thousand
/// papers of the corpus campaign hold such a word inside a conditional).
pub(crate) fn closes_a_conditional(bytes: &[u8]) -> bool {
    bytes
        .strip_prefix(b"\\fi")
        .is_some_and(|rest| !rest.first().is_some_and(u8::is_ascii_alphabetic))
}

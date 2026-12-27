//! The ExactTeX compiler core.
//!
//! ExactTeX is a one-directional superset of LaTeX: every valid `.tex` file is
//! valid input, and LaTeX remains the artifact of record. This crate holds the
//! part of the compiler that must run unchanged on a native binary and inside a
//! browser, so it contains no filesystem paths, no current directory, and no
//! process spawning. Everything from the host arrives through [`io`].
//!
//! # The invariant this crate exists to keep
//!
//! For input containing no ExactTeX constructs, emission returns the input bytes
//! exactly:
//!
//! ```text
//! emit(parse(u)) == u
//! ```
//!
//! Byte equality, not textual equivalence. Line endings, encodings, comments and
//! whitespace are preserved, because the tree indexes an immutable buffer and
//! emission copies the indexed slice rather than reconstructing text. See
//! `PHILOSOPHY.md` §5 and `AGENTS.md` §4.
//!
//! # Status
//!
//! [`parse`] recognises the inline constructs and the raw escape, and honours
//! the regions in which an entry token is ordinary text — comments, math,
//! verbatim, and the raw escape itself. Everything else is opaque and
//! transported. Command arguments are still missing from that list, so a
//! construct inside one is recognised when it should not be; that gap closes
//! with the signature database.
//!
//! ```
//! use xtex_core::{emit, parse, source::Sources};
//!
//! let mut sources = Sources::new();
//! let id = sources.add("main.tex", b"\\section{Hi}\r\n".as_slice());
//!
//! let document = parse(&sources, id);
//! let mut out = Vec::new();
//! emit(&sources, &document, &mut out).unwrap();
//!
//! assert_eq!(out, b"\\section{Hi}\r\n");
//! ```

pub mod adopt;
pub mod bibliography;
pub mod blame;
pub mod blocks;
pub mod check;
pub mod claims;
pub mod diagnostics;
pub mod document;
pub mod editor;
pub mod io;
pub mod json;
pub mod labels;
pub mod project;
pub mod rename;
pub mod review;
pub mod scanner;
pub mod signatures;
pub mod source;
pub mod sourcemap;
mod strike;
pub mod symbols;
mod table_rows;
pub mod texlog;
pub mod verification;

use std::error::Error;
use std::fmt;

use blocks::{BlockKind, Value, parse_block};
use document::{Document, Node, ParseConfidence};
use io::{IoError, OutputSink, SourceLoader};
use scanner::{EntryToken, Piece};
use source::{SourceId, Sources};
use table_rows::Part;

/// A node referred to a source range that is not there.
///
/// This is a broken internal invariant rather than a condition callers can act
/// on, so it is reported with the location that makes it reproducible instead
/// of aborting the build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmitError {
    /// Source the node claimed to come from.
    pub source: SourceId,
    /// First byte offset the node claimed to cover.
    pub start: usize,
    /// One past the last byte offset the node claimed to cover.
    pub end: usize,
}

impl fmt::Display for EmitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "node spans {}..{} of {}, which is not present",
            self.start, self.end, self.source
        )
    }
}

impl Error for EmitError {}

/// Builds a document from a source.
///
/// Nothing is recognised yet, so the result is one opaque node covering the
/// whole source. As the parser learns to bound constructs that region narrows;
/// what stays opaque is transported unchanged, which is why unfamiliar LaTeX is
/// never an error.
#[must_use]
pub fn parse(sources: &Sources, id: SourceId) -> Document {
    let mut document = Document::new(id);
    let Some(source) = sources.get(id) else {
        return document;
    };

    let mut covered_until = 0usize;
    for piece in scanner::scan(source.bytes()) {
        let piece_span = match piece {
            Piece::Text(span)
            | Piece::Excluded(span)
            | Piece::Arguments(span)
            | Piece::Quarantined(span)
            | Piece::Construct { span, .. }
            | Piece::Malformed { span, .. } => span,
        };
        if piece_span.start() < covered_until {
            continue;
        }
        covered_until = piece_span.end();
        let node = match piece {
            // Prose the parser modelled nothing in, and a region §8 excludes,
            // are both transported. They differ for a consumer searching the
            // source, not for the emitter.
            Piece::Text(span) | Piece::Excluded(span) | Piece::Arguments(span) => Node::Opaque {
                source: id,
                span,
                // Balanced rather than to-end-of-file: the region has a known
                // end, it is simply not modelled. Nothing has given up.
                confidence: ParseConfidence::OpaqueBalanced,
            },
            // A region whose boundary was never located. Everything after it
            // is unrecognisable rather than merely unrecognised, and saying so
            // is what lets `xtex confidence` report where a file goes dark.
            Piece::Quarantined(span) => Node::Opaque {
                source: id,
                span,
                confidence: ParseConfidence::OpaqueToEof,
            },
            Piece::Construct {
                kind,
                span,
                children,
            } => Node::Construct {
                source: id,
                span,
                kind,
                children: children
                    .into_iter()
                    .map(|piece| node_from_piece(piece, id))
                    .collect(),
            },
            Piece::Malformed { kind, span } => Node::Malformed {
                source: id,
                span,
                kind,
            },
        };
        document.push(node);
    }
    document
}

fn node_from_piece(piece: Piece, source: SourceId) -> Node {
    match piece {
        Piece::Text(span) | Piece::Excluded(span) | Piece::Arguments(span) => Node::Opaque {
            source,
            span,
            confidence: ParseConfidence::OpaqueBalanced,
        },
        Piece::Quarantined(span) => Node::Opaque {
            source,
            span,
            confidence: ParseConfidence::OpaqueToEof,
        },
        Piece::Construct {
            kind,
            span,
            children,
        } => Node::Construct {
            source,
            span,
            kind,
            children: children
                .into_iter()
                .map(|piece| node_from_piece(piece, source))
                .collect(),
        },
        Piece::Malformed { kind, span } => Node::Malformed { source, span, kind },
    }
}

/// Writes a document as LaTeX in emission order.
///
/// Opaque and malformed nodes are copied from their source spans. Recognised
/// constructs lower to their specified LaTeX form; braced field content is
/// still copied from its source span rather than decoded or reconstructed.
///
/// # Errors
///
/// Returns [`EmitError`] if a node spans a range its source does not contain,
/// which means the document and the arena disagree.
pub fn emit(sources: &Sources, document: &Document, out: &mut Vec<u8>) -> Result<(), EmitError> {
    emit_view(sources, document, RevisionView::Final, out)
}

/// A document view of the revisions carried in its source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RevisionView {
    /// The document before every proposed change.
    Original,
    /// The document with every proposed change applied.
    Final,
    /// A review copy in which additions and deletions are visible.
    Marked,
}

/// Writes one revision view as LaTeX.
///
/// # Errors
///
/// Returns [`EmitError`] if a node refers outside its immutable source.
pub fn emit_view(
    sources: &Sources,
    document: &Document,
    view: RevisionView,
    out: &mut Vec<u8>,
) -> Result<(), EmitError> {
    if view == RevisionView::Marked {
        let mut body = Vec::new();
        emit_nodes(sources, document, view, &mut body)?;
        // Only a document with a preamble receives the marked packages. A
        // fragment — an imported file emitted with itself as the root, the
        // documented host pattern — must not: injecting at byte 0 lands
        // \usepackage inside the parent's body, where LaTeX refuses it.
        // The root document's own injection covers its children.
        let Some(insertion) = documentclass_end(&body) else {
            out.extend_from_slice(&body);
            return Ok(());
        };
        out.extend_from_slice(&body[..insertion]);
        out.extend_from_slice(MARKED_PACKAGES);
        out.extend_from_slice(&body[insertion..]);
        return Ok(());
    }
    emit_nodes(sources, document, view, out)
}

fn emit_nodes(
    sources: &Sources,
    document: &Document,
    view: RevisionView,
    out: &mut Vec<u8>,
) -> Result<(), EmitError> {
    // Where each source's body begins: a construct before it is in the
    // preamble, and the marked view must not colour it there (#180). One
    // scan per source, remembered across the run of nodes it contributes.
    let mut body_starts: Option<(source::SourceId, Option<usize>)> = None;
    for node in document.iter() {
        let span = node.span();
        let bytes = sources
            .get(node.source())
            .and_then(|source| source.slice(span))
            .ok_or(EmitError {
                source: node.source(),
                start: span.start(),
                end: span.end(),
            })?;
        match node {
            Node::Construct { kind, .. } => {
                let base = sources
                    .get(node.source())
                    .map_or(&[][..], |source| directory_of(source.name().as_bytes()));
                let body_start = match body_starts {
                    Some((id, start)) if id == node.source() => start,
                    _ => {
                        let start = sources
                            .get(node.source())
                            .and_then(|source| begin_document_at(source.bytes()));
                        body_starts = Some((node.source(), start));
                        start
                    }
                };
                let place = if body_start.is_some_and(|start| span.start() < start) {
                    Place::Preamble
                } else if view == RevisionView::Marked && is_revision(*kind) {
                    let source = sources.get(node.source()).map_or(&[][..], |s| s.bytes());
                    Place::Body.after(&source[..span.start()])
                } else {
                    Place::Body
                };
                emit_construct(*kind, bytes, base, view, place, out);
            }
            Node::Opaque { .. } | Node::Malformed { .. } => out.extend_from_slice(bytes),
        }
    }
    Ok(())
}

/// What the marked view loads. It waits until the document has loaded its own
/// packages, and adds only what is missing, so no option can clash and no name
/// that the author defined changes its meaning (#336, #342). Its own names begin
/// with `xtex`: `\xtexsout` is the `\sout` of `ulem`, whatever the author calls
/// so, and `\xtextextcolor` can stand in a title that is expanded before any
/// colour package is read.
///
/// Two lines, as many as before: the lines of an error are counted from here.
const MARKED_PACKAGES: &[u8] = concat!(
    r"\makeatletter\protected\def\xtextextcolor{\textcolor}\protected\def\xtexcolor{\color}",
    // The old caption of a figure takes no number; the package `caption` keeps a state of its own.
    r"\protected\def\xtexcount{\gdef\xtex@n{}\let\xtex@step\stepcounter\let\xtex@cap\caption",
    r"\ifdefined\c@caption@flags\edef\xtex@f{\the\c@caption@flags}\fi",
    r"\ifdefined\xtex@row\let\caption\xtex@row\fi\def\stepcounter##1{\ifx\xtex@n\@empty\ifdefined\@captype",
    r"\edef\xtex@t{##1}\edef\xtex@s{sub\@captype}\ifx\xtex@t\@captype\global\let\xtex@n\xtex@t\fi",
    r"\ifx\xtex@t\xtex@s\global\let\xtex@n\xtex@t\fi\fi\fi\xtex@step{##1}}}",
    r"\protected\def\xtexuncount{\let\stepcounter\xtex@step\let\caption\xtex@cap",
    r"\ifdefined\c@caption@flags\global\c@caption@flags\xtex@f\relax\fi",
    r"\ifx\xtex@n\@empty\else\addtocounter\xtex@n\m@ne\fi}",
    // A colour with no group around it: it may end in another cell of the same table.
    r"\def\xtex@l{{-1}{}{}{}{}}\protected\def\xtexon#1{\let\xtex@t\current@color\let\xtex@after\aftergroup",
    r"\expandafter\let\expandafter\xtex@d\csname\string\color@.\endcsname",
    r"\let\aftergroup\@gobble\color{#1}\let\aftergroup\xtex@after",
    r"\edef\xtex@l{{\the\currentgrouplevel}{\xtex@t}{\current@color}{\unexpanded\expandafter{\xtex@d}}{\unexpanded\expandafter{\xtex@l}}}\ignorespaces}",
    r"\protected\def\xtexoff{\expandafter\xtex@off\xtex@l\ignorespaces}",
    r"\def\xtex@off#1#2#3#4#5{\ifnum#1=\currentgrouplevel\edef\xtex@t{\current@color}\def\xtex@s{#3}",
    r"\def\xtex@l{#5}\def\current@color{#2}\@namedef{\string\color@.}{#4}\ifx\xtex@t\xtex@s\reset@color",
    r"\else\aftergroup\reset@color\set@color\fi\else\reset@color\fi}",
    r"\def\xtex@marks{",
    // A colour package, with the output driver that the figures already use.
    r"\@ifpackageloaded{xcolor}{}{\@ifpackageloaded{color}{}{\@ifundefined{Gin@driver}{}",
    r"{\def\xtex@c##1.def{##1}\edef\xtex@c{\expandafter\xtex@c\Gin@driver}\PassOptionsToPackage\xtex@c{xcolor}}",
    r"\RequirePackage{xcolor}}}",
    // `[dvips]{graphicx}` leaves colours written for dvips, which pdfTeX drops.
    r"\def\xtex@c{dvips.def}\ifx\Gin@driver\xtex@c\@ifundefined{pdfcolorstack}{}{\ifnum\pdfoutput>\z@",
    r"\def\xtex@rgb##1 ##2 ##3 ##4\@nil{##1 ##2 ##3 rg ##1 ##2 ##3 RG}",
    r"\def\xtex@gray##1 ##2\@nil{##1 g ##1 G}",
    r"\def\xtex@cmyk##1 ##2 ##3 ##4 ##5\@nil{##1 ##2 ##3 ##4 k ##1 ##2 ##3 ##4 K}",
    r"\def\xtex@spec##1 ##2\@nil{\@ifundefined{xtex@##1}{\ifcat a\@car##1a\@nil 0 g 0 G\else##1 ##2\fi}{\csname xtex@##1\endcsname##2 \@nil}}",
    r"\def\set@color{\edef\xtex@c{\current@color}\pdfcolorstack\z@ push{\expandafter\xtex@spec\xtex@c\space\@nil}\aftergroup\reset@color}",
    r"\def\reset@color{\pdfcolorstack\z@ pop\relax}\fi}\fi",
    // A class that sets a title in capitals asks for the colour `RED`.
    r"\@for\xtex@c:=red,blue\do{",
    r"\uppercase\expandafter{\expandafter\def\expandafter\xtex@C\expandafter{\xtex@c}}",
    r"\@ifundefined{\string\color@\xtex@C}{\expandafter\let\csname\string\color@\xtex@C\expandafter\endcsname",
    r"\csname\string\color@\xtex@c\endcsname}{}}",
    // `floatrow` takes one caption for each float, so the old one is a line of text.
    r"\@ifpackageloaded{floatrow}{\def\xtex@row{\@ifstar{\xtex@@row[]}{\@dblarg\xtex@@row}}\long\def\xtex@@row[##1]##2{\par##2\par}}{}",
    // `ulem` writes over its seven commands; the author's are put back.
    r"\@ifpackageloaded{ulem}{\let\xtexsout\sout}{",
    r"\@for\xtex@c:=uline,uuline,uwave,sout,xout,dotuline,dashuline\do{",
    r"\expandafter\let\csname xtex@\xtex@c\expandafter\endcsname\csname\xtex@c\endcsname}",
    r"\RequirePackage[normalem]{ulem}\let\xtexsout\sout",
    r"\@for\xtex@c:=uline,uuline,uwave,sout,xout,dotuline,dashuline\do{\@ifundefined{xtex@\xtex@c}{}{",
    r"\expandafter\let\csname\xtex@c\expandafter\endcsname\csname xtex@\xtex@c\endcsname}}}",
    // The outline of a PDF holds plain text.
    r"\@ifundefined{pdfstringdefDisableCommands}{}{\pdfstringdefDisableCommands{",
    r"\def\xtextextcolor##1##2{##2}\def\xtexcolor##1{}\def\xtexsout##1{##1}\def\xtexcount{}\def\xtexuncount{}\def\xtexon##1{}\def\xtexoff{}}}}",
    "\n",
    r"\@ifundefined{AddToHook}{\AtBeginDocument}{\AddToHook{begindocument/before}}{\xtex@marks}\makeatother",
    "\n"
)
.as_bytes();

/// The directory part of a source name, with its trailing `/`, or nothing
/// for a name at the root.
///
/// Source names are root-relative — `sections/intro.xtex` — and an
/// `@import` inside that file resolves relative to it. TeX resolves the
/// emitted `\input` from the root's directory instead, so the emitter has
/// to put the directory back: `@import("nested.xtex")` in `sections/intro`
/// emits `\input{sections/nested.tex}`. Emitting the path as written
/// produced an `\input` that LaTeX could not find (corpus E2).
fn directory_of(name: &[u8]) -> &[u8] {
    name.iter()
        .rposition(|byte| *byte == b'/')
        .map_or(&[][..], |slash| &name[..=slash])
}

/// Where `\begin{document}` starts, or None for a fragment without one.
fn begin_document_at(bytes: &[u8]) -> Option<usize> {
    scanner::command_in_force(bytes, b"\\begin{document}")
}

fn documentclass_end(bytes: &[u8]) -> Option<usize> {
    let start = scanner::command_in_force(bytes, b"\\documentclass")?;
    let mut at = start + b"\\documentclass".len();
    while bytes.get(at).is_some_and(u8::is_ascii_whitespace) {
        at += 1;
    }
    if bytes.get(at) == Some(&b'[') {
        let mut depth = 1u32;
        at += 1;
        while at < bytes.len() && depth > 0 {
            match bytes[at] {
                b'[' => depth += 1,
                b']' => depth -= 1,
                _ => {}
            }
            at += 1;
        }
        while bytes.get(at).is_some_and(u8::is_ascii_whitespace) {
            at += 1;
        }
    }
    let end = scanner::balanced_end(bytes, at)?;
    Some(
        if bytes.get(end) == Some(&b'\r') && bytes.get(end + 1) == Some(&b'\n') {
            end + 2
        } else if bytes.get(end) == Some(&b'\n') {
            end + 1
        } else {
            end
        },
    )
}

fn emit_construct(
    kind: EntryToken,
    bytes: &[u8],
    base: &[u8],
    view: RevisionView,
    place: Place,
    out: &mut Vec<u8>,
) {
    match kind {
        EntryToken::Id => emit_inline(bytes, b"\\label{", out),
        // A reference or citation construct is the LaTeX command it names,
        // written with `@`; the command is read from the construct's own
        // bytes. A command that takes a list gets its keys separated by bare
        // commas; a single-identifier command gets its payload as written.
        EntryToken::Ref | EntryToken::Cite => {
            let command = scanner::at_command(bytes);
            let open = bytes.iter().position(|byte| *byte == b'(').unwrap_or(1);
            out.push(b'\\');
            out.extend_from_slice(command);
            out.push(b'{');
            let payload = &bytes[open + 1..bytes.len() - 1];
            if kind == EntryToken::Cite || scanner::names_a_list(bytes) {
                emit_keys(payload, out);
            } else {
                out.extend_from_slice(payload);
            }
            out.push(b'}');
        }
        EntryToken::Import => emit_import(bytes, base, view, out),
        EntryToken::Add | EntryToken::Del | EntryToken::Sub | EntryToken::Note => {
            emit_revision(kind, bytes, base, view, place, out);
        }
        EntryToken::Raw => {
            let open = bytes.iter().position(|byte| *byte == b'{').unwrap_or(0);
            out.extend_from_slice(&bytes[open + 1..bytes.len() - 1]);
        }
        EntryToken::Figure | EntryToken::Table => emit_block(kind, bytes, base, view, out),
    }
}

fn is_revision(kind: EntryToken) -> bool {
    matches!(
        kind,
        EntryToken::Add | EntryToken::Del | EntryToken::Sub | EntryToken::Note
    )
}

fn emit_revision(
    kind: EntryToken,
    bytes: &[u8],
    base: &[u8],
    view: RevisionView,
    place: Place,
    out: &mut Vec<u8>,
) {
    let Some(open) = bytes.iter().position(|byte| *byte == b'{') else {
        return;
    };
    let end = bytes.len().saturating_sub(1);
    let (left, right) = if kind == EntryToken::Sub {
        let separator = scanner::substitution_separator(bytes, open + 1, end).unwrap_or(end);
        (
            trim_end(&bytes[open + 1..separator]),
            trim_start(&bytes[(separator + 2).min(end)..end]),
        )
    } else {
        (&bytes[open + 1..end], &[][..])
    };
    // A titling command is the exception to the preamble rule below: its
    // argument is not typeset where it stands, it is typeset later by
    // \maketitle. So the marking goes INSIDE the argument, where it reaches
    // the page as body material, and the preamble's own text flow is never
    // wrapped — which is what #180 forbade. Both halves must be the same
    // command and nothing else; anything less regular takes the rule (#195).
    if view == RevisionView::Marked
        && place == Place::Preamble
        && kind == EntryToken::Sub
        && let Some((name, was)) = sole_titling_command(left)
        && let Some((other, now)) = sole_titling_command(right)
        && name == other
    {
        let mut title = Vec::new();
        emit_deleted(was, base, false, &mut title);
        title.push(b' ');
        emit_added(now, base, &mut title);
        out.extend_from_slice(name);
        out.push(b'{');
        out.extend_from_slice(&before_the_packages(&title));
        out.push(b'}');
        return;
    }
    // Nothing else before \begin{document} wears a colour: a wrapped \usepackage
    // made LaTeX insert \begin{document} in the preamble and typeset the
    // rest of it as text (#180). A preamble revision shows in the marked
    // view as its final text; the editor's margin is where it is read.
    let view = if view == RevisionView::Marked && place == Place::Preamble {
        RevisionView::Final
    } else {
        view
    };
    match (kind, view) {
        (EntryToken::Add, RevisionView::Final)
        | (EntryToken::Del | EntryToken::Sub, RevisionView::Original) => {
            emit_content(left, base, view, place, out);
        }
        (EntryToken::Sub, RevisionView::Final) => emit_content(right, base, view, place, out),
        (EntryToken::Add, RevisionView::Marked) => emit_half(left, base, Mark::Added, place, out),
        (EntryToken::Del, RevisionView::Marked) => emit_half(left, base, Mark::Struck, place, out),
        (EntryToken::Sub, RevisionView::Marked) => emit_substituted(left, right, base, place, out),
        _ => {}
    }
}

/// `title` with the names that hold their place where no colour package has
/// been read yet: `authblk` and `memoir` expand a title where it stands.
fn before_the_packages(title: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(title.len());
    let mut at = 0usize;
    while at < title.len() {
        if let Some((b"textcolor" | b"color", _)) = scanner::control_word_at(title, at) {
            out.extend_from_slice(b"\\xtex");
            at += 1;
        }
        out.push(title[at]);
        at += 1;
    }
    out
}

/// Where a construct stands, for the marked view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    /// Before `\begin{document}`.
    Preamble,
    /// In a table's body, outside any environment inside it.
    Table,
    Body,
}

impl Place {
    /// The place of a construct that `before` leads to, inside a text that
    /// itself stands at `self`.
    fn after(self, before: &[u8]) -> Self {
        match table_rows::in_table(before) {
            _ if self == Self::Preamble => self,
            Some(true) => Self::Table,
            Some(false) => Self::Body,
            None => self,
        }
    }
}

/// How the marked view shows a half.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    Added,
    /// The text of a deletion.
    Struck,
    /// The old text of a substitution.
    Replaced,
}

impl Mark {
    fn emit(self, bytes: &[u8], base: &[u8], out: &mut Vec<u8>) {
        match self {
            Self::Added => emit_added(bytes, base, out),
            Self::Struck => emit_deleted(bytes, base, true, out),
            Self::Replaced => emit_deleted(bytes, base, false, out),
        }
    }
}

/// A half in the marked view. Table rows are marked cell by cell, because a
/// group around a row hides its `&` and `\\` from the table (#335).
///
/// A half may open an environment and leave its end to the kept text, or end
/// one that it did not open. The text on each side takes its own colour and the
/// `\begin` or `\end` stands between (#345).
fn emit_half(bytes: &[u8], base: &[u8], mark: Mark, place: Place, out: &mut Vec<u8>) {
    let alone = lone_environments(bytes);
    if alone.is_empty() {
        match table_rows::rows(bytes, place == Place::Table) {
            Some(parts) => emit_parts(bytes, &parts, base, mark, out),
            None => mark.emit(bytes, base, out),
        }
        return;
    }
    let mut at = 0usize;
    let mut code = false;
    for (range, begins) in alone {
        let holds_code = scanner::is_verbatim_environment(environment_name(&bytes[range.clone()]));
        // Text that a `\end{verbatim}` ends is code, and so is the text after
        // its `\begin`: a colour there would be printed.
        if code || (holds_code && !begins) {
            out.extend_from_slice(&bytes[at..range.start]);
        } else {
            emit_side(
                &bytes[at..range.start],
                base,
                mark,
                place.after(&bytes[..at]),
                out,
            );
        }
        out.extend_from_slice(&bytes[range.clone()]);
        code = holds_code && begins;
        at = range.end;
    }
    if code {
        out.extend_from_slice(&bytes[at..]);
    } else {
        emit_side(&bytes[at..], base, mark, place.after(&bytes[..at]), out);
    }
}

/// The text on one side of a lone `\begin` or `\end`. It has no group, because
/// what it declares, a `\centering` or the number that a `\label` names, holds
/// for the kept text too: the colour is set, and the one before it set again.
fn emit_side(bytes: &[u8], base: &[u8], mark: Mark, place: Place, out: &mut Vec<u8>) {
    if place == Place::Table
        && let Some(parts) = table_rows::rows(bytes, true)
    {
        emit_parts(bytes, &parts, base, mark, out);
        return;
    }
    let first = blank_and_comments_end(bytes);
    out.extend_from_slice(&bytes[..first]);
    let bytes = &bytes[first..];
    if bytes.is_empty() {
        return;
    }
    match mark {
        Mark::Struck if !structural(bytes) => mark.emit(bytes, base, out),
        Mark::Added => emit_ungrouped(bytes, bytes, base, b"blue", out),
        Mark::Struck | Mark::Replaced => {
            emit_ungrouped(&uncounted(&quiet_deleted(bytes)), bytes, base, b"red", out);
        }
    }
}

/// `bytes` between a colour and the one before it, with no group: the number
/// that a `\section` or a `\caption` sets, and a kept `\label` names, has to
/// outlive the half (#345). `half` is the text that `bytes` come from.
fn emit_ungrouped(bytes: &[u8], half: &[u8], base: &[u8], colour: &[u8], out: &mut Vec<u8>) {
    let mut text = Vec::new();
    emit_content(bytes, base, RevisionView::Marked, Place::Body, &mut text);
    let text = after_its_space(&text, out);
    out.extend_from_slice(&[b"\\xtexon{", colour, b"}"].concat());
    out.extend_from_slice(&strike::coloured_apart(text, colour));
    strike::close_citation(out);
    out.extend_from_slice(
        if drops_the_next_space(half) || trim_end(half).ends_with(b"\\\\") {
            b"\\xtexoff "
        } else {
            b"\\xtexoff{}"
        },
    );
}

/// Offset of the first byte that is neither a space nor part of a comment.
fn blank_and_comments_end(bytes: &[u8]) -> usize {
    (0..bytes.len())
        .find(|&at| {
            !bytes[at].is_ascii_whitespace()
                && bytes[at] != b'%'
                && !table_rows::commented(bytes, at)
        })
        .unwrap_or(bytes.len())
}

/// The name in `\begin{name}…` or `\end{name}`.
fn environment_name(bytes: &[u8]) -> &[u8] {
    let open = bytes.iter().position(|byte| *byte == b'{').unwrap_or(0) + 1;
    let close = bytes.iter().position(|byte| *byte == b'}');
    bytes.get(open..close.unwrap_or(open)).unwrap_or_default()
}

/// Every `\begin{…}` with its arguments, and every `\end{…}`, whose other half
/// is not in `bytes`, with whether it is a `\begin`.
fn lone_environments(bytes: &[u8]) -> Vec<(std::ops::Range<usize>, bool)> {
    let mut open: Vec<(std::ops::Range<usize>, bool)> = Vec::new();
    let mut alone = Vec::new();
    let mut at = 0usize;
    while at < bytes.len() {
        if let Some(end) = scanner::verbatim_command_end(bytes, at) {
            at = end;
            continue;
        }
        if table_rows::commented(bytes, at) {
            at += 1;
            continue;
        }
        let found = match scanner::control_word_at(bytes, at) {
            Some((name @ (b"begin" | b"end"), after)) => {
                scanner::balanced_end(bytes, after).map(|end| (name == b"begin", end))
            }
            _ => None,
        };
        let Some((begins, end)) = found else {
            at += 1;
            continue;
        };
        if begins {
            let name = environment_name(&bytes[at..end]);
            if scanner::is_verbatim_environment(name) {
                // Its body is code, to its own `\end`.
                let close = [b"\\end{", name, b"}"].concat();
                let Some(body) = bytes[end..].windows(close.len()).position(|w| w == close) else {
                    alone.push((at..strike::begin_end(bytes, end, name), true));
                    break;
                };
                at = end + body + close.len();
                continue;
            }
            let start = at;
            at = strike::begin_end(bytes, end, name);
            open.push((start..at, true));
        } else {
            if open.pop().is_none() {
                alone.push((at..end, false));
            }
            at = end;
        }
    }
    alone.append(&mut open);
    alone.sort_by_key(|(range, _)| range.start);
    alone
}

fn emit_parts(bytes: &[u8], parts: &[Part], base: &[u8], mark: Mark, out: &mut Vec<u8>) {
    for part in parts {
        let text = &bytes[part.range()];
        match part {
            Part::Cell(_) => emit_cell(&[(text, mark)], text, base, out),
            Part::Nested(..) | Part::Blank(_) => {
                emit_content(text, base, RevisionView::Marked, Place::Table, out);
            }
            Part::Separator(_) | Part::Rule(_) => out.extend_from_slice(text),
        }
    }
}

/// One cell that shows `texts`, each with its mark, in the columns of `shape`.
/// What a cell prints is the argument of its `\multicolumn`, if it has one, and
/// what follows it.
fn emit_cell(texts: &[(&[u8], Mark)], shape: &[u8], base: &[u8], out: &mut Vec<u8>) {
    let mut inside = Vec::new();
    let mut after = Vec::new();
    for (text, mark) in texts {
        // `\sout` gives `\\` a meaning of its own, and `\makecell` inside it
        // stops the run. A cell of several lines is red without the strike.
        let mark = if *mark == Mark::Struck && contains(text, b"\\\\") {
            Mark::Replaced
        } else {
            *mark
        };
        // The deleted copy of a row defines nothing, as any deleted structure.
        let text = if mark == Mark::Added {
            text.to_vec()
        } else {
            quiet_deleted(text)
        };
        let printed = table_rows::spanning(&text).unwrap_or(0..text.len());
        if mark != Mark::Added && !inside.is_empty() {
            inside.push(b' '); // two old cells in one are still two values
        }
        mark.emit(&text[printed.clone()], base, &mut inside);
        let rest = trim_start(text.get(printed.end + 1..).unwrap_or_default());
        if !rest.is_empty() {
            mark.emit(rest, base, &mut after);
        }
    }
    // A colour at the start of a `p` cell comes before its paragraph, and would
    // take a line of its own.
    if inside.starts_with(b"\\begingroup") || inside.starts_with(b"\\xtexon") {
        inside.splice(..0, *b"\\leavevmode");
    }
    if let Some(printed) = table_rows::spanning(shape) {
        out.extend_from_slice(&shape[..printed.start]);
        out.extend_from_slice(&inside);
        out.push(b'}');
    } else {
        out.extend_from_slice(&inside);
    }
    out.extend_from_slice(&after);
}

/// A substitution in the marked view: the old half, then the new one. Whole
/// rows stand above the new ones. Part of a row, `a & 1 -> a & 2`, is compared
/// cell by cell; when its cells changed too, the table takes the new ones and
/// the old text stands in the first.
fn emit_substituted(old: &[u8], new: &[u8], base: &[u8], place: Place, out: &mut Vec<u8>) {
    // Both halves open an environment that the kept text ends once, or end one
    // that it opens: LaTeX can read only one of them.
    let count = |half: &[u8], mark: &[u8]| half.windows(mark.len()).filter(|w| *w == mark).count();
    let order = |half: &[u8]| count(half, b"\\begin{").cmp(&count(half, b"\\end{"));
    if order(old).is_ne() && order(old) == order(new) {
        emit_half(new, base, Mark::Added, place, out);
        return;
    }
    let in_table = place == Place::Table;
    if let Some(cells) = table_rows::paired_cells(old, new, in_table) {
        for (was, now, separator) in cells {
            if was == now {
                emit_content(was, base, RevisionView::Marked, Place::Table, out);
            } else {
                emit_cell(&[(was, Mark::Replaced), (now, Mark::Added)], now, base, out);
            }
            if !separator.is_empty() {
                out.extend_from_slice(&[b" ", separator, b" "].concat());
            }
        }
        return;
    }
    let holds_rows = [old, new].map(|half| table_rows::rows(half, in_table).is_some());
    let (true, Some(was), Some(now)) = (
        holds_rows.contains(&true) && !old.is_empty() && !new.is_empty(),
        table_rows::parts(old),
        table_rows::parts(new),
    ) else {
        emit_half(old, base, Mark::Replaced, place, out);
        emit_half(new, base, Mark::Added, place, out);
        return;
    };
    if table_rows::ends_a_row(old, &was) {
        emit_parts(old, &was, base, Mark::Replaced, out);
        out.push(b'\n');
        emit_parts(new, &now, base, Mark::Added, out);
        return;
    }
    let mut texts: Vec<_> = table_rows::cell_texts(old, &was)
        .into_iter()
        .map(|text| (text, Mark::Replaced))
        .collect();
    // The first new cell, or the empty one before a new half that has none.
    let first = now.iter().position(|part| matches!(part, Part::Cell(_)));
    let (before, shape, after) = match first {
        Some(at) => (&now[..at], &new[now[at].range()], &now[at + 1..]),
        None => (&now[..0], &new[..0], &now[..]),
    };
    if first.is_some() {
        texts.push((shape, Mark::Added));
    }
    emit_parts(new, before, base, Mark::Added, out);
    emit_cell(&texts, shape, base, out);
    emit_parts(new, after, base, Mark::Added, out);
}

/// An added half in the marked view: blue. Inline material takes
/// `\textcolor`; material with structure — a paragraph break, a sectioning
/// command, an item, an environment — takes a group with `\color`, which
/// survives `\par` where `\textcolor` does not (#181).
fn emit_added(bytes: &[u8], base: &[u8], out: &mut Vec<u8>) {
    if structural(bytes) {
        emit_ungrouped(bytes, bytes, base, b"blue", out);
    } else {
        emit_inline_half(bytes, base, b"blue", out);
    }
}

/// `bytes` in `\textcolor`.
fn emit_inline_half(bytes: &[u8], base: &[u8], colour: &[u8], out: &mut Vec<u8>) {
    let mut text = Vec::new();
    emit_content(bytes, base, RevisionView::Marked, Place::Body, &mut text);
    out.extend_from_slice(&[b"\\textcolor{", colour, b"}{"].concat());
    out.extend_from_slice(&strike::coloured_apart(&text, colour));
    strike::close_citation(out);
    out.push(b'}');
}

/// `text` without the space it opens with, which goes to `out`: `\color` drops
/// the space after it.
fn after_its_space<'a>(text: &'a [u8], out: &mut Vec<u8>) -> &'a [u8] {
    let rest = trim_start(text);
    out.extend_from_slice(&text[..text.len() - rest.len()]);
    rest
}

/// The preamble commands whose argument `\maketitle` typesets later, and so
/// the only ones whose revision can be shown on the page (#195).
const TYPESET_BY_MAKETITLE: [&[u8]; 3] = [b"\\title", b"\\author", b"\\date"];

/// One titling command and nothing else: its name and its argument. `None`
/// when the half carries anything besides that single command, so an
/// irregular preamble revision keeps the plain no-colour treatment.
fn sole_titling_command(bytes: &[u8]) -> Option<(&'static [u8], &[u8])> {
    let half = trim_start(trim_end(bytes));
    let name = TYPESET_BY_MAKETITLE
        .into_iter()
        .find(|name| half.starts_with(name))?;
    let rest = &half[name.len()..];
    if !rest.starts_with(b"{") || !rest.ends_with(b"}") || rest.len() < 2 {
        return None;
    }
    let argument = &rest[1..rest.len() - 1];
    let mut depth = 0i32;
    for byte in argument {
        match byte {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth < 0 {
                    return None; // the group closes early: not one argument
                }
            }
            _ => {}
        }
    }
    (depth == 0).then_some((name, argument))
}

/// A deleted half in the marked view: red, and struck through when `struck`
/// and it can be. A deletion is struck: the text goes, and the strike says
/// so. The old half of a substitution is not: the blue half beside it
/// already says "replaced by", and `\sout` sets its argument in one
/// unbreakable box, which breaks the line where the reader compares the
/// two (#196). `\sout` lives in restricted horizontal mode, so material
/// with structure takes the block route instead: a red group, sectioning
/// commands starred and labels dropped, so the deleted copy neither
/// numbers nor defines what the kept text defines (#181).
///
/// What `\sout` cannot read is [`strike::struck`]'s to arrange; where it says
/// that no strike is possible, the text takes the block route too (#337).
fn emit_deleted(bytes: &[u8], base: &[u8], struck: bool, out: &mut Vec<u8>) {
    let mut text = Vec::new();
    if struck && !structural(bytes) {
        emit_content(bytes, base, RevisionView::Marked, Place::Body, &mut text);
    }
    let strike = strike::struck(&text);
    if structural(bytes) || (struck && strike.is_none()) {
        let mut text = Vec::new();
        let quiet = uncounted(&quiet_deleted(bytes));
        emit_content(&quiet, base, RevisionView::Marked, Place::Body, &mut text);
        let text = after_its_space(&text, out);
        out.extend_from_slice(b"\\begingroup\\color{red}");
        out.extend_from_slice(&strike::coloured_apart(text, b"red"));
        strike::close_citation(out);
        // The braces keep the space after the half, which a command's name
        // eats, except where LaTeX itself drops it.
        out.extend_from_slice(if drops_the_next_space(bytes) {
            b"\\endgroup"
        } else {
            b"\\endgroup{}"
        });
    } else if let (true, Some(strike)) = (struck, strike) {
        out.extend_from_slice(b"\\textcolor{red}{");
        out.extend_from_slice(&strike);
        out.push(b'}');
    } else {
        emit_inline_half(bytes, base, b"red", out);
    }
}

/// Whether LaTeX prints no space after this half: it ends in an environment, a
/// displayed formula, or a command that prints nothing.
fn drops_the_next_space(bytes: &[u8]) -> bool {
    let mut half = trim_end(bytes);
    while let Some(comment) = (0..half.len())
        .rev()
        .take_while(|&at| half[at] != b'\n')
        .filter(|&at| half[at] == b'%' && !scanner::is_escaped(half, at))
        .last()
    {
        half = trim_end(&half[..comment]);
    }
    let last = half.iter().rposition(|byte| *byte == b'\\').unwrap_or(0);
    // These stand in the line as a word does, and the space after them prints.
    let in_line = [
        &b"\\end{tabular"[..],
        b"\\end{minipage}",
        b"\\end{tikzpicture}",
        b"\\end{picture}",
    ];
    if in_line.iter().any(|end| half[last..].starts_with(end)) {
        return false;
    }
    half.ends_with(b"\\]")
        || half.ends_with(b"$$")
        || (half.ends_with(b"}")
            && [&b"\\end{"[..], b"\\label{", b"\\index{"]
                .iter()
                .any(|command| half[last..].starts_with(command)))
}

/// A half `\\sout` would set in one unbreakable box: long, or carrying a
/// long brace group — a paragraph wrapped in the author's own macro,
/// `\\sout{\\new{…}}`, ran 8000pt past the margin (#181). Such a half takes
/// the block route, red without the strike.
fn unbreakable(bytes: &[u8]) -> bool {
    if bytes.len() > 300 {
        return true;
    }
    let mut depth = 0usize;
    let mut opened_at = 0usize;
    for (at, byte) in bytes.iter().enumerate() {
        match byte {
            b'{' => {
                if depth == 0 {
                    opened_at = at;
                }
                depth += 1;
            }
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 && at - opened_at > 80 {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

/// Material `\sout` and `\textcolor` cannot hold: a paragraph break, `\par`,
/// a sectioning command, an item, `\verb`, a caption, or an environment (a tabular inside
/// `\sout` does compile, but the block route is safe for it as well).
fn structural(bytes: &[u8]) -> bool {
    const MARKS: [&[u8]; 11] = [
        b"\n\n",
        b"\r\n\r\n",
        b"\\par",
        b"\\chapter",
        b"\\section",
        b"\\subsection",
        b"\\subsubsection",
        b"\\paragraph",
        b"\\item",
        b"\\verb",
        b"\\caption",
    ];
    unbreakable(bytes)
        || MARKS.iter().any(|mark| contains(bytes, mark))
        || contains(bytes, b"\\begin{")
}

fn contains(bytes: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && bytes.windows(needle.len()).any(|window| window == needle)
}

/// The deleted copy of structured text, made quiet: sectioning commands
/// starred (no number, no table-of-contents line) and every `\label{…}` and
/// `@id(…)` removed, since the kept text is the one that defines them.
fn quiet_deleted(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0usize;
    while at < bytes.len() {
        let rest = &bytes[at..];
        let starred = [
            &b"\\chapter{"[..],
            b"\\section{",
            b"\\subsection{",
            b"\\subsubsection{",
            b"\\paragraph{",
            b"\\subparagraph{",
        ]
        .into_iter()
        .find(|command| rest.starts_with(command));
        if let Some(command) = starred {
            out.extend_from_slice(&command[..command.len() - 1]);
            out.extend_from_slice(b"*{");
            at += command.len();
            continue;
        }
        let skip = if rest.starts_with(b"\\label{") {
            rest.iter()
                .position(|byte| *byte == b'}')
                .map(|close| close + 1)
        } else if rest.starts_with(b"@id(") {
            rest.iter()
                .position(|byte| *byte == b')')
                .map(|close| close + 1)
        } else {
            None
        };
        if let Some(width) = skip {
            at += width;
            continue;
        }
        out.push(bytes[at]);
        at += 1;
    }
    out
}

/// Deleted text whose captions give back the number they take, for the caption
/// that takes their place (#345).
fn uncounted(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0usize;
    while at < bytes.len() {
        let caption = match scanner::control_word_at(bytes, at) {
            Some((b"caption" | b"captionof" | b"captionabove" | b"captionbelow", after))
                if matches!(bytes.get(after), Some(b'{' | b'[' | b'*')) =>
            {
                Some(strike::arguments_end(bytes, after, false))
            }
            _ => None,
        };
        // That of a `longtable` is a row, `\caption{…}\\`.
        if let Some(end) = caption.filter(|end| !trim_start(&bytes[*end..]).starts_with(b"\\\\")) {
            out.extend_from_slice(b"\\xtexcount");
            out.extend_from_slice(&bytes[at..end]);
            out.extend_from_slice(b"\\xtexuncount{}");
            at = end;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    out
}

fn trim_start(mut bytes: &[u8]) -> &[u8] {
    while bytes.first().is_some_and(u8::is_ascii_whitespace) {
        bytes = &bytes[1..];
    }
    bytes
}

fn trim_end(mut bytes: &[u8]) -> &[u8] {
    while bytes.last().is_some_and(u8::is_ascii_whitespace) {
        bytes = &bytes[..bytes.len() - 1];
    }
    bytes
}

fn emit_content(bytes: &[u8], base: &[u8], view: RevisionView, place: Place, out: &mut Vec<u8>) {
    let mut covered_until = 0usize;
    for piece in scanner::scan(bytes) {
        let piece_span = match piece {
            Piece::Text(span)
            | Piece::Excluded(span)
            | Piece::Arguments(span)
            | Piece::Quarantined(span)
            | Piece::Construct { span, .. }
            | Piece::Malformed { span, .. } => span,
        };
        if piece_span.start() < covered_until {
            continue;
        }
        covered_until = piece_span.end();
        let fragment = &bytes[piece_span.start()..piece_span.end()];
        match piece {
            Piece::Construct { kind, .. } => {
                let place = if view == RevisionView::Marked && is_revision(kind) {
                    place.after(&bytes[..piece_span.start()])
                } else {
                    place
                };
                emit_construct(kind, fragment, base, view, place, out);
            }
            // A quarantined region is transported like any other opaque one.
            // Giving up on recognising it never changes a byte of it.
            Piece::Text(_)
            | Piece::Excluded(_)
            | Piece::Arguments(_)
            | Piece::Quarantined(_)
            | Piece::Malformed { .. } => {
                out.extend_from_slice(fragment);
            }
        }
    }
}

fn emit_inline(bytes: &[u8], prefix: &[u8], out: &mut Vec<u8>) {
    let open = bytes.iter().position(|byte| *byte == b'(').unwrap_or(0);
    out.extend_from_slice(prefix);
    out.extend_from_slice(&bytes[open + 1..bytes.len() - 1]);
    out.push(b'}');
}

fn emit_keys(keys: &[u8], out: &mut Vec<u8>) {
    let mut first = true;
    for key in keys.split(|byte| *byte == b',') {
        if !first {
            out.push(b',');
        }
        let start = key
            .iter()
            .position(|byte| !byte.is_ascii_whitespace())
            .unwrap_or(key.len());
        let end = key
            .iter()
            .rposition(|byte| !byte.is_ascii_whitespace())
            .map_or(start, |i| i + 1);
        out.extend_from_slice(&key[start..end]);
        first = false;
    }
}

fn emit_import(bytes: &[u8], base: &[u8], view: RevisionView, out: &mut Vec<u8>) {
    let first_quote = bytes.iter().position(|byte| *byte == b'"').unwrap_or(0);
    let last_quote = bytes
        .iter()
        .rposition(|byte| *byte == b'"')
        .unwrap_or(first_quote);
    out.extend_from_slice(b"\\input{");
    out.extend_from_slice(base);
    let path = &bytes[first_quote + 1..last_quote];
    let stem = path.strip_suffix(b".xtex").unwrap_or(path);
    out.extend_from_slice(stem);
    if view == RevisionView::Marked {
        out.extend_from_slice(b".marked.tex}");
    } else {
        out.extend_from_slice(b".tex}");
    }
}

fn emit_block(token: EntryToken, bytes: &[u8], base: &[u8], view: RevisionView, out: &mut Vec<u8>) {
    let (kind, entry_len, environment) = match token {
        EntryToken::Figure => (BlockKind::Figure, b"\\figure(".len(), b"figure".as_slice()),
        EntryToken::Table => (BlockKind::Table, b"\\table(".len(), b"table".as_slice()),
        _ => return,
    };
    let Ok(block) = parse_block(bytes, kind, 0, entry_len) else {
        out.extend_from_slice(bytes);
        return;
    };
    let field = |name: &[u8]| {
        block
            .fields
            .iter()
            .find(|field| bytes.get(field.key.start()..field.key.end()) == Some(name))
    };

    out.extend_from_slice(b"\\begin{");
    out.extend_from_slice(environment);
    out.push(b'}');
    // Verbatim inside the brackets: no reordering, no deduplication. The
    // compiler does not improve author intent. `decisions/0006`.
    if let Some(placement) = field(b"placement") {
        out.push(b'[');
        copy_value(bytes, placement.value, false, out);
        out.push(b']');
    }
    out.push(b'\n');
    if kind == BlockKind::Table || field(b"src").is_some() {
        out.extend_from_slice(b"  \\centering\n");
    }
    if let Some(src) = field(b"src") {
        out.extend_from_slice(b"  \\includegraphics");
        // Options in the order the fields were written, because graphicx
        // applies them in order — `angle` before `width` rotates and then
        // fits, the reverse fits and then rotates — and reordering would
        // change the picture. A percentage becomes a fraction of a reference
        // fixed by the field, never one the author selects. `\\linewidth` is
        // the only width correct both inside a single-column float and
        // inside a spanning one; for height TeX offers no adaptive reference
        // at all. `decisions/0004`.
        let mut options: Vec<u8> = Vec::new();
        for field in &block.fields {
            let name = &bytes[field.key.start()..field.key.end()];
            let reference: &[u8] = match name {
                b"width" => b"\\linewidth",
                b"height" => b"\\textheight",
                b"scale" | b"angle" | b"trim" | b"clip" => b"",
                _ => continue,
            };
            if !options.is_empty() {
                options.push(b',');
            }
            options.extend_from_slice(name);
            options.push(b'=');
            if matches!(field.value, Value::Percentage(_)) {
                emit_percentage(bytes, field.value.span(), &mut options);
                options.extend_from_slice(reference);
            } else {
                copy_value(bytes, field.value, false, &mut options);
            }
        }
        if !options.is_empty() {
            out.push(b'[');
            out.extend_from_slice(&options);
            out.push(b']');
        }
        out.push(b'{');
        copy_value(bytes, src.value, false, out);
        out.extend_from_slice(b"}\n");
    }
    if let Some(caption) = field(b"caption") {
        out.extend_from_slice(b"  \\caption{");
        emit_braced_content(bytes, caption.value, base, view, out);
        out.extend_from_slice(b"}\n");
    }
    if let Some(body) = field(b"body") {
        emit_braced_content(bytes, body.value, base, view, out);
        out.push(b'\n');
    }
    if let Some(trailing) = field(b"trailing") {
        emit_braced_content(bytes, trailing.value, base, view, out);
        out.push(b'\n');
    }
    out.extend_from_slice(b"  \\label{");
    out.extend_from_slice(&bytes[block.id.start()..block.id.end()]);
    out.extend_from_slice(b"}\n\\end{");
    out.extend_from_slice(environment);
    out.push(b'}');
}

fn emit_braced_content(
    bytes: &[u8],
    value: Value,
    base: &[u8],
    view: RevisionView,
    out: &mut Vec<u8>,
) {
    let span = value.span();
    emit_content(
        &bytes[span.start() + 1..span.end() - 1],
        base,
        view,
        Place::Body,
        out,
    );
}

fn emit_percentage(bytes: &[u8], span: source::Span, out: &mut Vec<u8>) {
    let number = &bytes[span.start()..span.end() - 1];
    let dot = number
        .iter()
        .position(|byte| *byte == b'.')
        .unwrap_or(number.len());
    let mut digits = number.to_vec();
    if dot < digits.len() {
        digits.remove(dot);
    }
    while digits.first() == Some(&b'0') && digits.len() > 1 {
        digits.remove(0);
    }
    let fractional = if dot == number.len() {
        0
    } else {
        number.len() - dot - 1
    };
    let decimal = digits.len().saturating_sub(fractional + 2);
    if decimal == 0 {
        out.extend_from_slice(b"0.");
        for _ in digits.len()..fractional + 2 {
            out.push(b'0');
        }
        out.extend_from_slice(&digits);
    } else {
        out.extend_from_slice(&digits[..decimal]);
        if decimal < digits.len() {
            out.push(b'.');
            out.extend_from_slice(&digits[decimal..]);
        }
    }
}

fn copy_value(bytes: &[u8], value: Value, strip_delimiters: bool, out: &mut Vec<u8>) {
    let span = value.span();
    let mut start = span.start();
    let mut end = span.end();
    if strip_delimiters || matches!(value, Value::Str(_)) {
        start += 1;
        end -= 1;
    }
    out.extend_from_slice(&bytes[start..end]);
}

/// What went wrong running the pipeline over one source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildError {
    /// The host could not supply or accept bytes.
    Io(IoError),
    /// The document and the source arena disagreed.
    Emit(EmitError),
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::Emit(e) => write!(f, "{e}"),
        }
    }
}

impl Error for BuildError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            Self::Emit(e) => Some(e),
        }
    }
}

impl From<IoError> for BuildError {
    fn from(error: IoError) -> Self {
        Self::Io(error)
    }
}

impl From<EmitError> for BuildError {
    fn from(error: EmitError) -> Self {
        Self::Emit(error)
    }
}

/// Loads `name`, parses it, and emits one LaTeX file.
///
/// For input carrying no ExactTeX construct the bytes written are the bytes
/// read. Project traversal and output-name mapping belong to the host front end.
///
/// # Errors
///
/// Returns [`BuildError`] when the host refuses the read or the write, or when
/// the parsed document disagrees with the arena it was parsed from.
pub fn transport(
    name: &str,
    loader: &impl SourceLoader,
    sink: &mut impl OutputSink,
) -> Result<(), BuildError> {
    let mut sources = Sources::new();
    let id = loader.load(name, None, &mut sources)?;
    let document = parse(&sources, id);

    let mut out = Vec::new();
    emit(&sources, &document, &mut out)?;

    let emitted_name = sources
        .get(id)
        .map_or_else(|| name.to_owned(), |source| source.name().to_owned());
    sink.write(&emitted_name, &out)?;
    Ok(())
}

#[cfg(test)]
mod tests {

    #[test]
    fn a_fragment_marked_view_gains_no_preamble() {
        let mut sources = source::Sources::new();
        let id = sources.add(
            "part.xtex",
            b"gain is @sub(c) {dramatic -> consistent} here".to_vec(),
        );
        let document = parse(&sources, id);
        let mut out = Vec::new();
        emit_view(&sources, &document, RevisionView::Marked, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(
            !text.contains("usepackage"),
            "a fragment must not receive the marked preamble: {text}"
        );
        assert!(text.contains("dramatic"), "{text}");
    }

    /// A revision before \begin{document} wears no colour in the marked
    /// view: `\textcolor{blue}{\usepackage{longtable}}` in the preamble made
    /// LaTeX insert \begin{document} there and typeset the rest as text
    /// (#180). The change shows as its final text; the body keeps its colour.
    #[test]
    fn a_preamble_revision_in_the_marked_view_wears_no_colour() {
        let mut sources = source::Sources::new();
        let id = sources.add(
            "paper.xtex",
            b"\\documentclass{article}\n\\usepackage{booktabs}\n@add(c) {\\usepackage{longtable}}\n\\begin{document}\nx @add(e) {y}\n\\end{document}\n".to_vec(),
        );
        let document = parse(&sources, id);
        let mut out = Vec::new();
        emit_view(&sources, &document, RevisionView::Marked, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        let body = text.find("\\begin{document}").unwrap();
        let preamble = &text[..body];
        assert!(
            !preamble.contains("\\textcolor{blue}") && !preamble.contains("\\color{blue}"),
            "{preamble}"
        );
        assert!(preamble.contains("\\usepackage{longtable}"), "{preamble}");
        assert!(text[body..].contains("\\textcolor{blue}{y}"), "{text}");
    }

    /// A titling command is the exception: \maketitle typesets its argument
    /// later, so the marking goes inside the argument and reaches the page
    /// without the preamble's own text flow ever being wrapped (#195). The
    /// old title was dropped silently, and a reviewer could not see that the
    /// title had changed at all.
    #[test]
    fn a_title_revision_is_marked_inside_its_argument() {
        let mut sources = source::Sources::new();
        let id = sources.add(
            "paper.xtex",
            b"\\documentclass{article}\n@sub(d) {\\title{Old} -> \\title{New}}\n\\begin{document}\n\\maketitle\n\\end{document}\n".to_vec(),
        );
        let document = parse(&sources, id);
        let mut out = Vec::new();
        emit_view(&sources, &document, RevisionView::Marked, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        let body = text.find("\\begin{document}").unwrap();
        let preamble = &text[..body];
        // Both halves reach the page, and the wrapping stays inside the braces:
        // nothing in the preamble's own flow is coloured.
        assert!(
            preamble.contains("Old") && preamble.contains("New"),
            "{preamble}"
        );
        assert!(
            preamble.contains("\\title{\\xtextextcolor{red}{Old} "),
            "the marking must open inside the argument, red without a strike: {preamble}"
        );
        assert!(
            preamble.contains("\\xtextextcolor{blue}{New}}"),
            "the added half closes the argument: {preamble}"
        );
    }

    /// A preamble revision that is not one titling command and nothing else
    /// keeps the plain treatment: final text, no colour.
    #[test]
    fn an_irregular_preamble_revision_keeps_the_plain_treatment() {
        let mut sources = source::Sources::new();
        let id = sources.add(
            "paper.xtex",
            b"\\documentclass{article}\n@sub(d) {\\title{Old}\\date{x} -> \\title{New}\\date{y}}\n\\begin{document}\n\\end{document}\n".to_vec(),
        );
        let document = parse(&sources, id);
        let mut out = Vec::new();
        emit_view(&sources, &document, RevisionView::Marked, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        let preamble = &text[..text.find("\\begin{document}").unwrap()];
        assert!(!preamble.contains("\\textcolor{red}"), "{preamble}");
        assert!(!preamble.contains("\\textcolor{blue}"), "{preamble}");
        assert!(
            preamble.contains("\\title{New}") && !preamble.contains("Old"),
            "{preamble}"
        );
    }

    /// A deleted half with structure cannot go through \sout (restricted
    /// horizontal mode): it takes a red group, sections starred, labels and
    /// ids dropped, so the deleted copy neither numbers nor defines (#181).
    #[test]
    fn a_structural_deletion_in_the_marked_view_takes_the_block_route() {
        let mut sources = source::Sources::new();
        let id = sources.add(
            "paper.xtex",
            b"\\documentclass{article}\n\\begin{document}\n@del(c) {\\subsection{Objectives}\\label{sec:obj}@id(sec:obj2)\n\nGone for good.}\n\\end{document}\n".to_vec(),
        );
        let document = parse(&sources, id);
        let mut out = Vec::new();
        emit_view(&sources, &document, RevisionView::Marked, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(!text.contains("\\xtexsout{"), "{text}");
        assert!(
            text.contains("\\begingroup\\color{red}\\subsection*{Objectives}"),
            "{text}"
        );
        assert!(!text.contains("label{"), "{text}");
        assert!(text.contains("Gone for good.\\endgroup"), "{text}");
    }

    /// An added half with a paragraph break stands between two switches, since
    /// \textcolor cannot cross \par; an inline one keeps \textcolor.
    #[test]
    fn a_structural_addition_in_the_marked_view_stands_between_switches() {
        let mut sources = source::Sources::new();
        let id = sources.add(
            "paper.xtex",
            b"\\documentclass{article}\n\\begin{document}\n@add(c) {First.\n\nSecond.} and @add(d) {inline}\n\\end{document}\n".to_vec(),
        );
        let document = parse(&sources, id);
        let mut out = Vec::new();
        emit_view(&sources, &document, RevisionView::Marked, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(
            text.contains("\\xtexon{blue}First.\n\nSecond.\\xtexoff{}"),
            "{text}"
        );
        assert!(text.contains("\\textcolor{blue}{inline}"), "{text}");
    }

    /// A deleted half wrapped in a macro argument cannot be struck: \sout
    /// sets the argument in one box. It goes red without the strike.
    #[test]
    fn a_long_braced_deletion_is_not_struck() {
        let mut sources = source::Sources::new();
        let long = "x".repeat(120);
        let source = format!(
            "\\documentclass{{article}}\n\\begin{{document}}\n@del(c) {{\\new{{{long}}}}} and @del(d) {{\\emph{{short}}}}\n\\end{{document}}\n"
        );
        let id = sources.add("paper.xtex", source.into_bytes());
        let document = parse(&sources, id);
        let mut out = Vec::new();
        emit_view(&sources, &document, RevisionView::Marked, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("\\begingroup\\color{red}\\new{"), "{text}");
        assert!(
            text.contains("\\textcolor{red}{\\xtexsout{\\emph{short}}}"),
            "{text}"
        );
    }

    /// A deletion is struck; the old half of a substitution is red without
    /// the strike, since the blue half beside it already says it was
    /// replaced (#196).
    #[test]
    fn a_substitution_old_half_is_red_without_the_strike() {
        let mut sources = source::Sources::new();
        let id = sources.add(
            "paper.xtex",
            b"\\documentclass{article}\n\\begin{document}\nRemoved: @del(a) {this goes away}. Replaced: @sub(b) {old wording -> new wording}.\n\\end{document}\n".to_vec(),
        );
        let document = parse(&sources, id);
        let mut out = Vec::new();
        emit_view(&sources, &document, RevisionView::Marked, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(
            text.contains("Removed: \\textcolor{red}{\\xtexsout{this goes away}}."),
            "{text}"
        );
        assert!(
            text.contains("Replaced: \\textcolor{red}{old wording}\\textcolor{blue}{new wording}."),
            "{text}"
        );
    }

    #[test]
    fn a_document_marked_view_gains_the_preamble_after_documentclass() {
        let mut sources = source::Sources::new();
        let id = sources.add(
            "paper.xtex",
            b"\\documentclass{article}\ngain is @sub(c) {a -> b} here".to_vec(),
        );
        let document = parse(&sources, id);
        let mut out = Vec::new();
        emit_view(&sources, &document, RevisionView::Marked, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        let class = text.find("documentclass").unwrap();
        let package = text.find("RequirePackage{xcolor}").unwrap();
        assert!(package > class, "{text}");
    }
    use super::*;
    use io::Memory;
    use source::Span;

    /// Bytes chosen to break anything that decodes, normalises or re-encodes:
    /// a lone `0xFF`, Latin-1 text, a CRLF, a trailing tab and no final newline.
    const AWKWARD: &[u8] = b"\\section{Caf\xE9}\r\n%% comment\t\n\\ref{a}\xFF  ";

    #[test]
    fn a_nested_import_emits_the_path_tex_resolves_from_the_root() {
        // `sections/intro.xtex` importing `nested.xtex` finds
        // `sections/nested.xtex`; the emitted `\input` must say so, because
        // TeX resolves it from the root's directory, not the file's.
        let mut sources = Sources::new();
        let id = sources.add(
            "sections/intro.xtex",
            b"\\section{S}\n@import(\"nested.xtex\")\n@add(c) {@import(\"deeper/x.xtex\")}"
                .to_vec(),
        );
        let document = parse(&sources, id);
        let mut out = Vec::new();
        emit(&sources, &document, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("\\input{sections/nested.tex}"), "{text}");
        assert!(text.contains("\\input{sections/deeper/x.tex}"), "{text}");

        // A root-level file gains no prefix.
        let root = sources.add("main.xtex", b"@import(\"sections/intro.xtex\")".to_vec());
        let document = parse(&sources, root);
        let mut out = Vec::new();
        emit(&sources, &document, &mut out).unwrap();
        assert_eq!(out, b"\\input{sections/intro.tex}");
    }

    #[test]
    fn untouched_latex_comes_out_byte_identical() {
        let mut store = Memory::new().with_input("main.tex", AWKWARD);
        transport("main.tex", &store.clone(), &mut store).unwrap();

        assert_eq!(store.output("main.tex"), Some(AWKWARD));
    }

    #[test]
    fn transport_holds_for_every_truncation_of_an_awkward_input() {
        // Truncating at each byte boundary is the cheapest generator that finds
        // real boundary bugs: it manufactures unterminated constructs of every
        // shape. It runs through the tree, so it keeps working as the parser
        // learns to bound things.
        for cut in 0..=AWKWARD.len() {
            let slice = &AWKWARD[..cut];
            let mut store = Memory::new().with_input("main.tex", slice);
            transport("main.tex", &store.clone(), &mut store).unwrap();

            assert_eq!(
                store.output("main.tex"),
                Some(slice),
                "transport changed bytes when truncated at {cut}"
            );
        }
    }

    #[test]
    fn transport_holds_for_every_single_byte_input() {
        for byte in 0u8..=255 {
            let input = [byte];
            let mut store = Memory::new().with_input("main.tex", input.as_slice());
            transport("main.tex", &store.clone(), &mut store).unwrap();

            assert_eq!(
                store.output("main.tex"),
                Some(input.as_slice()),
                "transport changed the single byte {byte:#04x}"
            );
        }
    }

    #[test]
    fn an_empty_source_transports_to_an_empty_output() {
        let mut store = Memory::new().with_input("main.tex", b"".as_slice());
        transport("main.tex", &store.clone(), &mut store).unwrap();

        assert_eq!(store.output("main.tex"), Some(b"".as_slice()));
    }

    #[test]
    fn the_core_reaches_the_host_only_through_the_traits() {
        // The whole pipeline runs against an in-memory store: no filesystem, no
        // current directory, no process. This is the property that lets the same
        // crate compile to WebAssembly, and it is asserted rather than assumed.
        let mut store = Memory::new().with_input("a/b/main.tex", AWKWARD);
        transport("a/b/main.tex", &store.clone(), &mut store).unwrap();

        assert_eq!(store.output("a/b/main.tex"), Some(AWKWARD));
        assert_eq!(
            store.output_names().collect::<Vec<_>>(),
            vec!["a/b/main.tex"]
        );
    }

    #[test]
    fn emission_reassembles_a_split_region_exactly() {
        // Two nodes covering halves of one source must reassemble byte for byte.
        // This is what distinguishes a tree walk from a whole-buffer copy, and
        // it is the property the parser relies on as it splits the opaque region
        // into smaller ones.
        let mut sources = Sources::new();
        let id = sources.add("main.tex", AWKWARD);
        let cut = u32::try_from(AWKWARD.len() / 2).unwrap();
        let total = u32::try_from(AWKWARD.len()).unwrap();

        let mut document = Document::new(id);
        for span in [Span::new(0, cut), Span::new(cut, total)] {
            document.push(Node::Opaque {
                source: id,
                span,
                confidence: ParseConfidence::OpaqueBalanced,
            });
        }

        let mut out = Vec::new();
        emit(&sources, &document, &mut out).unwrap();
        assert_eq!(out, AWKWARD);
    }

    #[test]
    fn emission_reassembles_a_region_split_at_every_boundary() {
        let mut sources = Sources::new();
        let id = sources.add("main.tex", AWKWARD);
        let total = u32::try_from(AWKWARD.len()).unwrap();

        for cut in 0..=total {
            let mut document = Document::new(id);
            document.push(Node::Opaque {
                source: id,
                span: Span::new(0, cut),
                confidence: ParseConfidence::OpaqueBalanced,
            });
            document.push(Node::Opaque {
                source: id,
                span: Span::new(cut, total),
                confidence: ParseConfidence::OpaqueBalanced,
            });

            let mut out = Vec::new();
            emit(&sources, &document, &mut out).unwrap();
            assert_eq!(out, AWKWARD, "split at {cut} did not reassemble");
        }
    }

    #[test]
    fn a_node_spanning_past_its_source_is_reported_not_ignored() {
        let mut sources = Sources::new();
        let id = sources.add("main.tex", b"abc".as_slice());
        let mut document = Document::new(id);
        document.push(Node::Opaque {
            source: id,
            span: Span::new(0, 99),
            confidence: ParseConfidence::OpaqueBalanced,
        });

        let mut out = Vec::new();
        let error = emit(&sources, &document, &mut out).unwrap_err();

        assert_eq!((error.start, error.end), (0, 99));
        assert!(out.is_empty(), "nothing is written when a span is broken");
    }

    #[test]
    fn latex_carrying_no_construct_is_wholly_opaque() {
        let mut sources = Sources::new();
        let id = sources.add("main.tex", AWKWARD);
        let document = parse(&sources, id);

        // The fixture holds a comment, so the scanner splits it into prose and
        // an excluded region. Both are transported, so both are opaque nodes.
        assert!(!document.is_empty());
        assert!(document.iter().all(Node::is_opaque));
        assert!((document.coverage() - 0.0).abs() < f64::EPSILON);
        assert!(!document.reached_end_of_recognition());
    }

    #[test]
    fn a_construct_raises_coverage_above_zero() {
        let mut sources = Sources::new();
        let id = sources.add("main.xtex", b"See @ref(a).".as_slice());
        let document = parse(&sources, id);

        assert!(document.coverage() > 0.0);
        assert!(document.iter().any(|n| !n.is_opaque()));
    }

    #[test]
    fn braced_field_bytes_are_copied_without_utf8_decoding() {
        let input =
            b"before \\table(t) { caption = {Caf\xE9 \\% {nested}} body = {a\xFF\\\\b} } after";
        let mut sources = Sources::new();
        let id = sources.add("main.xtex", input.as_slice());
        let document = parse(&sources, id);
        let mut out = Vec::new();
        emit(&sources, &document, &mut out).unwrap();

        assert!(out.starts_with(b"before \\begin{table}"));
        for needle in [b"Caf\xE9 \\% {nested}".as_slice(), b"a\xFF\\\\b".as_slice()] {
            assert!(out.windows(needle.len()).any(|part| part == needle));
        }
        assert!(out.ends_with(b"\\end{table} after"));
    }
}

//! Finds where a ExactTeX construct may begin.
//!
//! This is the half of the parser that decides whether `@ref(` is syntax or
//! ordinary text. `docs/grammar.md` §8 lists the regions in which it is text,
//! and getting that wrong is not a missing feature — it is a parser that
//! rewrites the inside of somebody's `verbatim` block.
//!
//! The scanner walks bytes once, left to right, holding a small amount of
//! state. It never looks ahead beyond a bounded window, and when it cannot
//! locate the end of a region it stops recognising rather than guessing.
//!
//! # What it does not do
//!
//! Command arguments and display-math environment bodies are exclusion regions
//! in §8. Their boundaries come from the signature tables below and in
//! [`crate::signatures`].

use crate::source::Span;

mod boundaries;
mod queries;
mod regions;
mod tables;
#[cfg(test)]
#[path = "tests.rs"]
mod tests;
mod unread;

pub use boundaries::{CommentRule, balanced_end, balanced_end_with};
pub(crate) use boundaries::{is_escaped, optional_argument_end};
pub use queries::undecided_branches;
pub use queries::{calls_of, discarding_macros, is_display_math_region, readable_content};
pub use queries::{
    closed_environments, construct_shaped_text, constructs_in_arguments, split_keys,
};
pub use queries::{listing_header_labels, readable_for, substitution_separator, withdrawn_content};
pub use tables::{
    DEFAULT_CITE_COMMANDS, DEFAULT_REF_COMMANDS, DEFAULT_VERBATIM_ENVIRONMENTS,
    DEFINITION_COMMANDS, LIST_REF_COMMANDS,
};

use boundaries::{close_import, close_paren, ident_end, span, span_at};
pub(crate) use queries::{block_fields, substitution_arrows};
use regions::{
    Extent, Region, command_extent, display_math_environment_opening, environment_end,
    region_opening_at, text_argument_interior,
};
pub(crate) use regions::{
    control_word_at, entry_token_at, is_verbatim_environment, verbatim_command_end,
};
use tables::{closes_a_conditional, if_name_is_not_a_conditional};
pub(crate) use unread::{Hiding, Opener, recognition_stop, unread_constructs};

/// A stretch of the source, classified.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    /// Prose: bytes in which a construct would have been recognised, and none
    /// was.
    Text(Span),
    /// A region where recognition stopped for good.
    ///
    /// Distinguished from [`Piece::Excluded`] because an excluded region ends
    /// and recognition resumes after it, while this one does not: its boundary
    /// could not be located, so every byte after it is unrecognisable rather
    /// than merely unrecognised. `ROADMAP.md` calls it `OpaqueToEof`.
    Quarantined(Span),
    /// A command and its arguments.
    ///
    /// Excluded from *construct recognition* like any other §8 region, and
    /// separate from [`Piece::Excluded`] because it is the only exclusion whose
    /// bytes are still document content. A `\label` inside `\caption{…}` is a
    /// real declaration; the same bytes inside a comment or a verbatim block
    /// are not, and one variant for both made those indistinguishable.
    Arguments(Span),
    /// A region §8 excludes, such as a comment, math, or a verbatim block.
    ///
    /// Distinguished from [`Piece::Text`] because a consumer that searches the
    /// source for something other than a construct — a bibliography
    /// declaration, say — must not find it here either.
    Excluded(Span),
    /// A complete ExactTeX entry token and everything it delimits.
    Construct {
        /// Which construct the entry token opened.
        kind: EntryToken,
        /// The whole construct, entry token through closing delimiter.
        span: Span,
        /// Constructs recognised inside this construct's document content.
        ///
        /// Typed block fields use this to keep their outer boundary as one
        /// piece while exposing constructs in braced values.
        children: Vec<Piece>,
    },
    /// An entry token whose construct could not be closed.
    ///
    /// The bytes are still transported; the diagnostic is what changes.
    Malformed {
        /// Which construct the entry token opened.
        kind: EntryToken,
        /// The entry token itself, which is where the diagnostic points.
        span: Span,
    },
}

/// The byte sequences that can begin a construct.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum EntryToken {
    /// `@add(`
    Add,
    /// `@del(`
    Del,
    /// `@sub(`
    Sub,
    /// `@note(`
    Note,
    /// `@id(`
    Id,
    /// `@ref(`, `@cref(`, `@Cref(`, `@autoref(` or `@pageref(`; see
    /// [`DEFAULT_REF_COMMANDS`].
    Ref,
    /// `@cite(`, `@citep(`, `@citet(`, `@textcite(` or `@parencite(`; see
    /// [`DEFAULT_CITE_COMMANDS`].
    Cite,
    /// `@import(`
    Import,
    /// `latex {`
    Raw,
    /// `\figure(`
    Figure,
    /// `\table(`
    Table,
}

impl EntryToken {
    /// The literal that opens this construct, without its `(` or `{`.
    const fn keyword(self) -> &'static [u8] {
        match self {
            Self::Add => b"@add",
            Self::Del => b"@del",
            Self::Sub => b"@sub",
            Self::Note => b"@note",
            Self::Id => b"@id",
            Self::Ref => b"@ref",
            Self::Cite => b"@cite",
            Self::Import => b"@import",
            Self::Raw => b"latex",
            Self::Figure => b"\\figure",
            Self::Table => b"\\table",
        }
    }

    /// Name used in diagnostics.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Add => "@add",
            Self::Del => "@del",
            Self::Sub => "@sub",
            Self::Note => "@note",
            Self::Id => "@id",
            Self::Ref => "@ref",
            Self::Cite => "@cite",
            Self::Import => "@import",
            Self::Raw => "latex",
            Self::Figure => "\\figure",
            Self::Table => "\\table",
        }
    }
}

/// The command word an `@` construct names: the bytes between its `@` and
/// its `(`.
///
/// A citation or reference construct carries the LaTeX command it emits in
/// its own bytes — `@citep(` names `citep`, `@Cref(` names `Cref` — so the
/// emitter, the checker and the editor all read it here rather than keeping
/// a variant per command.
#[must_use]
pub fn at_command(construct: &[u8]) -> &[u8] {
    let open = construct
        .iter()
        .position(|byte| *byte == b'(')
        .unwrap_or(construct.len());
    construct.get(1..open).unwrap_or_default()
}

/// Whether a reference construct's command accepts a list of identifiers.
#[must_use]
pub fn names_a_list(construct: &[u8]) -> bool {
    let command = at_command(construct);
    LIST_REF_COMMANDS
        .iter()
        .any(|known| known.as_bytes() == command)
}

/// Splits a source into text and constructs.
///
/// The result covers every byte exactly once and in order, so concatenating the
/// pieces reproduces the input. That is asserted by the tests rather than
/// assumed, because it is the property emission depends on.
#[must_use]
pub fn scan(bytes: &[u8]) -> Vec<Piece> {
    scan_recording(bytes, &mut Vec::new())
}

/// What kind of region an [`Piece::Excluded`] or [`Piece::Quarantined`]
/// piece belongs to.
///
/// The pieces do not say, and a reader asking whether an annotation there
/// would print needs to know: a comment prints nothing, mathematics prints
/// the bytes as a formula. Guessing it back from the bytes fails where a
/// region does not begin at its opener — a display body begins after its
/// header, and the text after `\end{document}` begins anywhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RegionKind {
    Comment,
    Math,
    Verbatim,
    InternalMacros,
    ControlName,
    Conditional,
    AfterDocument,
    /// A `\catcode` assignment, or a command whose group never closes.
    Hazard,
}

/// Where the scanner entered an excluded region, where the region's own
/// content begins past its opener, and what kind of region it is.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Opening {
    pub(crate) at: usize,
    pub(crate) interior: usize,
    pub(crate) kind: RegionKind,
}

impl RegionKind {
    const fn of(region: &Region) -> Option<Self> {
        Some(match region {
            Region::Prose | Region::Raw { .. } => return None,
            Region::Comment => Self::Comment,
            Region::InlineMath
            | Region::DisplayMath { .. }
            | Region::Environment { math: true, .. } => Self::Math,
            Region::Verb { .. } | Region::Environment { math: false, .. } => Self::Verbatim,
            Region::InternalMacros => Self::InternalMacros,
            Region::ControlName => Self::ControlName,
            Region::Conditional { .. } => Self::Conditional,
            Region::Quarantine => Self::Hazard,
        })
    }
}

/// [`scan`], recording in `openings`, in source order, every excluded or
/// quarantined region the scanner entered.
///
/// A piece belongs to the last opening at or before its start: the scanner
/// is in one region at a time, so nothing opens between a region's opener
/// and the pieces it is cut into.
#[allow(clippy::too_many_lines)]
pub(crate) fn scan_recording(bytes: &[u8], openings: &mut Vec<Opening>) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut region = Region::Prose;
    let mut text_start = 0usize;
    let mut excluded_start = 0usize;
    let mut at = 0usize;
    let mut display_opening: Option<(usize, Vec<u8>)> = None;
    // Text-bearing arguments being scanned as prose. Each entry is the byte
    // where the argument's interior ends and the byte where the whole call
    // ends; the tail between them is the closing delimiter, emitted as an
    // `Arguments` piece when prose reaches it. A region that overruns the
    // interior (an unbalanced `$` inside a caption) simply passes the
    // boundary: the entry is dropped and whatever tail remains is still
    // classified, so every byte stays covered exactly once.
    let mut text_arguments: Vec<(usize, usize)> = Vec::new();

    /// Closes the run of ordinary bytes that ends here.
    macro_rules! flush {
        ($end:expr) => {
            if $end > text_start {
                pieces.push(Piece::Text(span(text_start, $end)));
            }
        };
    }

    /// Leaves prose for an excluded region beginning at `$start`.
    ///
    /// Both halves are required and neither is optional: the prose has to end,
    /// and the region has to know where it began. A site that sets one without
    /// the other makes the next piece start where an older one did, and the
    /// same bytes are emitted twice. That has happened twice, which is why
    /// leaving prose goes through here instead of being written out by hand.
    macro_rules! enter {
        ($start:expr) => {
            flush!($start);
            excluded_start = $start;
        };
    }

    /// Records the region just entered at `$start`, its content beginning
    /// at `$interior`.
    macro_rules! opened {
        ($start:expr, $interior:expr) => {
            if let Some(kind) = RegionKind::of(&region) {
                openings.push(Opening {
                    at: $start,
                    interior: $interior,
                    kind,
                });
            }
        };
    }

    while at < bytes.len() {
        match &region {
            Region::Prose => {
                if let Some(&(interior_end, call_end)) = text_arguments.last()
                    && at >= interior_end
                {
                    flush!(at.min(interior_end));
                    text_arguments.pop();
                    let tail = at.max(interior_end);
                    if tail < call_end {
                        pieces.push(Piece::Arguments(span(tail, call_end)));
                        at = call_end;
                    }
                    text_start = at;
                    continue;
                }
                if let Some((start, name)) = display_opening.as_ref()
                    && at == *start
                {
                    enter!(at);
                    region = Region::Environment {
                        name: name.clone(),
                        math: true,
                    };
                    opened!(at, at);
                    display_opening = None;
                    continue;
                }
                // A pending opening that scanning has passed can never be
                // entered, and while it stands no later display is noticed.
                // The cap on `\begin`'s extent below keeps this from
                // happening; dropping the opening keeps one miss from
                // costing the rest of the file.
                if display_opening
                    .as_ref()
                    .is_some_and(|(start, _)| at > *start)
                {
                    display_opening = None;
                }
                if display_opening.is_none()
                    && let Some(opening) = display_math_environment_opening(bytes, at)
                {
                    display_opening = Some(opening);
                }
                if let Some((token, end)) = entry_token_at(bytes, at) {
                    if matches!(
                        token,
                        EntryToken::Add | EntryToken::Del | EntryToken::Sub | EntryToken::Note
                    ) {
                        flush!(at);
                        let (piece, resume) = revision_piece(bytes, token, at, end);
                        pieces.push(piece);
                        at = resume;
                        text_start = at;
                        continue;
                    }
                    if let Some(kind) = block_kind(token) {
                        flush!(at);
                        let piece = match crate::blocks::parse_block(bytes, kind, at, end) {
                            Ok(block) => Piece::Construct {
                                kind: token,
                                span: block.span,
                                children: block_children(bytes, &block),
                            },
                            Err(_) => Piece::Malformed {
                                kind: token,
                                span: span(at, end),
                            },
                        };
                        let resume = match piece {
                            Piece::Construct { span, .. } => span.end(),
                            _ => end,
                        };
                        pieces.push(piece);
                        at = resume;
                        text_start = at;
                        continue;
                    }
                    if token == EntryToken::Raw {
                        flush!(at);
                        region = Region::Raw { depth: 1 };
                        text_start = at;
                        at = end;
                        continue;
                    }
                    flush!(at);
                    // A construct that never closes on its line is reported at
                    // its entry token, and its bytes are still transported.
                    let close = if token == EntryToken::Import {
                        close_import(bytes, end)
                    } else {
                        close_paren(bytes, end)
                    };
                    let (piece, resume) = match close {
                        Some(close) => (
                            Piece::Construct {
                                kind: token,
                                span: span(at, close + 1),
                                children: Vec::new(),
                            },
                            close + 1,
                        ),
                        None => (
                            Piece::Malformed {
                                kind: token,
                                span: span(at, end),
                            },
                            end,
                        ),
                    };
                    pieces.push(piece);
                    at = resume;
                    text_start = at;
                    continue;
                }
                if let Some((new_region, resume)) = region_opening_at(bytes, at) {
                    enter!(at);
                    region = new_region;
                    opened!(at, resume);
                    at = resume;
                    continue;
                }
                // A category-code assignment changes what a byte *means* from
                // here on, and TeX's grouping after expansion can differ from
                // the braces we can see. There is no boundary to trust, so
                // recognition stops rather than resuming somewhere plausible.
                // `ROADMAP.md`'s hazard table, and the plan's declared
                // uncertainty, both land here.
                if bytes[at..].starts_with(b"\\catcode") {
                    enter!(at);
                    region = Region::Quarantine;
                    opened!(at, at + b"\\catcode".len());
                    continue;
                }
                // A command's arguments are an exclusion region. The shape comes
                // from a signature, never from guessing which groups belong to
                // it — see signatures.rs.
                if bytes[at] == b'\\' {
                    match command_extent(bytes, at) {
                        Extent::Through(end) => {
                            // The body of a display environment begins where
                            // its header slot ends, whatever follows. Without
                            // this, `\begin{equation} [a,b)` claimed the
                            // bracket as an optional argument of `\begin`,
                            // scanning ran past the body's first byte, and the
                            // region never opened — nor did any later display
                            // in the file, because the opening stayed pending
                            // (corpus E2, arXiv 2312.17141).
                            let end = match display_opening.as_ref() {
                                Some((start, _)) if *start > at => end.min(*start),
                                _ => end,
                            };
                            // A caption is prose. The head of the call — the
                            // command, its data arguments, the opening
                            // delimiter — stays an exclusion region, and the
                            // interior is scanned exactly as the prose
                            // outside it, every inner region included.
                            // Issue #83; grammar §8's composition rule.
                            if let Some((interior_start, interior_end)) =
                                text_argument_interior(bytes, at)
                            {
                                enter!(at);
                                pieces.push(Piece::Arguments(span(at, interior_start)));
                                text_arguments.push((interior_end, end));
                                text_start = interior_start;
                                at = interior_start;
                                continue;
                            }
                            // §8 makes a command's arguments an exclusion
                            // region, and `Piece::Excluded` is what tells a
                            // consumer searching the source not to look here.
                            // Leaving these bytes inside a `Text` piece made
                            // that promise false: a `\label` in a
                            // `\newcommand` body was found by a reader that
                            // was doing exactly what the documentation said
                            // was safe.
                            enter!(at);
                            pieces.push(Piece::Arguments(span(at, end)));
                            text_start = end;
                            at = end;
                            continue;
                        }
                        Extent::Unbounded => {
                            // Quarantine is an excluded region like any other.
                            enter!(at);
                            region = Region::Quarantine;
                            let name =
                                regions::control_word_at(bytes, at).map_or(at + 1, |(_, end)| end);
                            opened!(at, name);
                            continue;
                        }
                        Extent::NotACommand => {}
                    }
                }
                at += 1;
            }

            Region::Comment => {
                at += 1;
                if bytes[at - 1] == b'\n' {
                    pieces.push(Piece::Excluded(span(excluded_start, at)));
                    text_start = at;
                    region = Region::Prose;
                }
            }

            Region::InlineMath => {
                let closes = bytes[at] == b'$' && !is_escaped(bytes, at);
                at += 1;
                if closes {
                    pieces.push(Piece::Excluded(span(excluded_start, at)));
                    text_start = at;
                    region = Region::Prose;
                }
            }

            Region::DisplayMath { dollars } => {
                if let Some(resume) = display_body_id(bytes, at, excluded_start, &mut pieces) {
                    at = resume;
                    excluded_start = at;
                    continue;
                }
                if *dollars {
                    if bytes[at] == b'$'
                        && !is_escaped(bytes, at)
                        && bytes.get(at + 1) == Some(&b'$')
                    {
                        at += 2;
                        pieces.push(Piece::Excluded(span(excluded_start, at)));
                        text_start = at;
                        region = Region::Prose;
                        continue;
                    }
                } else if bytes[at] == b'\\' && bytes.get(at + 1) == Some(&b']') {
                    at += 2;
                    pieces.push(Piece::Excluded(span(excluded_start, at)));
                    text_start = at;
                    region = Region::Prose;
                    continue;
                }
                at += 1;
            }

            Region::Verb { delimiter } => {
                let closes = bytes[at] == *delimiter;
                at += 1;
                if closes {
                    pieces.push(Piece::Excluded(span(excluded_start, at)));
                    text_start = at;
                    region = Region::Prose;
                }
            }

            Region::Environment { name, math } => {
                if *math
                    && let Some(resume) = display_body_id(bytes, at, excluded_start, &mut pieces)
                {
                    at = resume;
                    excluded_start = at;
                    continue;
                }
                if let Some(end) = environment_end(bytes, at, name) {
                    at = end;
                    pieces.push(Piece::Excluded(span(excluded_start, at)));
                    text_start = at;
                    region = Region::Prose;
                } else {
                    at += 1;
                }
            }

            Region::ControlName => {
                if bytes[at..].starts_with(b"\\endcsname") {
                    at += b"\\endcsname".len();
                    pieces.push(Piece::Excluded(span(excluded_start, at)));
                    text_start = at;
                    region = Region::Prose;
                } else {
                    at += 1;
                }
            }

            Region::Conditional { depth } => {
                let mut depth = *depth;
                if closes_a_conditional(&bytes[at..]) {
                    at += b"\\fi".len();
                    depth -= 1;
                    if depth == 0 {
                        pieces.push(Piece::Excluded(span(excluded_start, at)));
                        text_start = at;
                        region = Region::Prose;
                        continue;
                    }
                } else if bytes[at..].starts_with(b"\\if") {
                    // A nested conditional. Counting them is what keeps the
                    // first `\fi` of an inner one from closing the outer.
                    let rest = &bytes[at + 3..];
                    let name_len = rest.iter().take_while(|b| b.is_ascii_alphabetic()).count();
                    if !if_name_is_not_a_conditional(&rest[..name_len]) {
                        depth += 1;
                    }
                    at += 3 + name_len;
                } else {
                    at += 1;
                }
                region = Region::Conditional { depth };
            }

            Region::InternalMacros => {
                if bytes[at..].starts_with(b"\\makeatother") {
                    at += b"\\makeatother".len();
                    pieces.push(Piece::Excluded(span(excluded_start, at)));
                    text_start = at;
                    region = Region::Prose;
                } else {
                    at += 1;
                }
            }

            Region::Quarantine => {
                at = bytes.len();
            }

            Region::Raw { depth } => {
                let mut depth = *depth;
                if !is_escaped(bytes, at) {
                    match bytes[at] {
                        b'%' => {
                            // A comment inside a raw block hides its braces.
                            while at < bytes.len() && bytes[at] != b'\n' {
                                at += 1;
                            }
                            continue;
                        }
                        b'{' => depth += 1,
                        b'}' => depth -= 1,
                        _ => {}
                    }
                }
                at += 1;
                if depth == 0 {
                    pieces.push(Piece::Construct {
                        kind: EntryToken::Raw,
                        span: span(text_start, at),
                        children: Vec::new(),
                    });
                    text_start = at;
                    region = Region::Prose;
                } else {
                    region = Region::Raw { depth };
                }
            }
        }
    }

    // An unterminated region is still transported; only its classification
    // changes, and the diagnostic belongs to whatever opened it.
    match region {
        Region::Raw { .. } => pieces.push(Piece::Malformed {
            kind: EntryToken::Raw,
            span: span(text_start, bytes.len()),
        }),
        Region::Prose => flush!(bytes.len()),
        // A comment ends at end of file the same way it ends at a newline, so
        // its boundary was found and nothing is in doubt.
        Region::Comment => {
            if bytes.len() > excluded_start {
                pieces.push(Piece::Excluded(span(excluded_start, bytes.len())));
            }
        }
        // Every other region needed a terminator and did not get one. Its
        // boundary was never located, so recognition stopped where it opened
        // rather than resuming at a byte nobody can justify.
        _ => {
            if bytes.len() > excluded_start {
                pieces.push(Piece::Quarantined(span(excluded_start, bytes.len())));
            }
        }
    }

    exclude_after_document(bytes, &mut pieces, openings);
    pieces
}

/// Where TeX first obeys `command`: templates name `\documentclass` in the
/// comments above it, and a `filecontents` block may hold a whole document.
pub(crate) fn command_in_force(bytes: &[u8], command: &[u8]) -> Option<usize> {
    (0..bytes.len()).find(|&at| {
        bytes[at..].starts_with(command)
            && !crate::table_rows::commented(bytes, at)
            && !in_a_written_file(bytes, at)
    })
}

/// Whether `at` stands in the body of a `filecontents` block, which is the
/// text of another file (#342).
fn in_a_written_file(bytes: &[u8], at: usize) -> bool {
    let last = |mark: &[u8]| (0..at).rev().find(|&from| bytes[from..].starts_with(mark));
    let open = last(b"\\begin{filecontents");
    open.is_some_and(|open| {
        !crate::table_rows::commented(bytes, open) && last(b"\\end{filecontents") < Some(open)
    })
}

/// Makes everything after `\end{document}` one excluded region.
///
/// LaTeX stops reading there, and authors keep old drafts below it. Read as
/// prose, a reference in that text to a label long gone was a hard error on
/// a document that builds clean, and a `\label` there resolved references
/// LaTeX reports as undefined (arXiv 1908.08190, #221). Only an
/// `\end{document}` the scanner read as a command counts, so one inside a
/// comment or a verbatim body ends nothing. The boundary is the end of the
/// file, which is known: the tail is excluded, never quarantined.
fn exclude_after_document(bytes: &[u8], pieces: &mut Vec<Piece>, openings: &mut Vec<Opening>) {
    const END: &[u8] = b"\\end{document}";
    let Some(index) = pieces.iter().position(|piece| {
        matches!(piece, Piece::Arguments(span) if bytes[span.start()..span.end()].starts_with(END)
            && !in_a_written_file(bytes, span.start()))
    }) else {
        return;
    };
    let Piece::Arguments(end) = pieces[index] else {
        return;
    };
    let after = end.start() + END.len();
    pieces.truncate(index);
    pieces.push(Piece::Arguments(span(end.start(), after)));
    openings.retain(|opening| opening.at < after);
    if after < bytes.len() {
        pieces.push(Piece::Excluded(span(after, bytes.len())));
        openings.push(Opening {
            at: after,
            interior: after,
            kind: RegionKind::AfterDocument,
        });
    }
}

/// An `@id(…)` inside a display-math body, if one starts at `at`.
///
/// The bytes before it become their own excluded piece, the construct is
/// recognised, and scanning resumes after it with the region unchanged.
/// Only `@id`: a reference or citation inside a formula stays formula.
fn display_body_id(
    bytes: &[u8],
    at: usize,
    excluded_start: usize,
    pieces: &mut Vec<Piece>,
) -> Option<usize> {
    let (EntryToken::Id, after_open) = entry_token_at(bytes, at)? else {
        return None;
    };
    let close = close_paren(bytes, after_open)?;
    if at > excluded_start {
        pieces.push(Piece::Excluded(span(excluded_start, at)));
    }
    pieces.push(Piece::Construct {
        kind: EntryToken::Id,
        span: span(at, close + 1),
        children: Vec::new(),
    });
    Some(close + 1)
}

fn block_children(bytes: &[u8], block: &crate::blocks::Block) -> Vec<Piece> {
    block
        .fields
        .iter()
        .filter_map(|field| match field.value {
            crate::blocks::Value::Braced(value) => Some(value),
            _ => None,
        })
        .flat_map(|value| {
            let start = value.start() + 1;
            scan(&bytes[start..value.end() - 1])
                .into_iter()
                .map(move |piece| piece.shifted(start))
        })
        .collect()
}

impl Piece {
    fn shifted(self, by: usize) -> Self {
        let shift = |span: Span| span_at(span.start() + by, span.end() + by);
        match self {
            Self::Text(span) => Self::Text(shift(span)),
            Self::Excluded(span) => Self::Excluded(shift(span)),
            Self::Arguments(span) => Self::Arguments(shift(span)),
            Self::Quarantined(span) => Self::Quarantined(shift(span)),
            Self::Construct {
                kind,
                span,
                children,
            } => Self::Construct {
                kind,
                span: shift(span),
                children: children
                    .into_iter()
                    .map(|child| child.shifted(by))
                    .collect(),
            },
            Self::Malformed { kind, span } => Self::Malformed {
                kind,
                span: shift(span),
            },
        }
    }

    /// Visits this piece and every nested piece in source order.
    pub fn walk(&self, visit: &mut impl FnMut(&Self)) {
        visit(self);
        if let Self::Construct { children, .. } = self {
            for child in children {
                child.walk(visit);
            }
        }
    }
}

/// The block kind an entry token opens, if it opens one.
const fn block_kind(token: EntryToken) -> Option<crate::blocks::BlockKind> {
    match token {
        EntryToken::Figure => Some(crate::blocks::BlockKind::Figure),
        EntryToken::Table => Some(crate::blocks::BlockKind::Table),
        _ => None,
    }
}

fn revision_piece(
    bytes: &[u8],
    token: EntryToken,
    start: usize,
    after_open: usize,
) -> (Piece, usize) {
    let Some(header_end) = revision_header_end(bytes, token, after_open) else {
        return (
            Piece::Malformed {
                kind: token,
                span: span(start, after_open),
            },
            after_open,
        );
    };
    let mut open = header_end;
    while bytes.get(open).is_some_and(u8::is_ascii_whitespace) {
        open += 1;
    }
    if bytes.get(open) != Some(&b'{') {
        let resume = (open + usize::from(open < bytes.len())).max(after_open);
        return (
            Piece::Malformed {
                kind: token,
                span: span(start, resume),
            },
            resume,
        );
    }
    let Some(end) = balanced_end(bytes, open) else {
        return (
            Piece::Malformed {
                kind: token,
                span: span(start, bytes.len()),
            },
            bytes.len(),
        );
    };
    let nested = nested_pieces(bytes, open + 1, end - 1);
    let valid = token != EntryToken::Sub || substitution_arrows(bytes, open + 1, end - 1) == 1;
    let piece = if valid {
        Piece::Construct {
            kind: token,
            span: span(start, end),
            children: nested,
        }
    } else {
        Piece::Malformed {
            kind: token,
            span: span(start, end),
        }
    };
    (piece, end)
}

fn revision_header_end(bytes: &[u8], token: EntryToken, mut at: usize) -> Option<usize> {
    at = ident_end(bytes, at)?;
    if token == EntryToken::Note {
        if bytes.get(at) != Some(&b',') {
            return None;
        }
        at += 1;
        while bytes.get(at).is_some_and(u8::is_ascii_whitespace) {
            at += 1;
        }
        if !bytes.get(at..)?.starts_with(b"on") {
            return None;
        }
        at += 2;
        while bytes.get(at).is_some_and(u8::is_ascii_whitespace) {
            at += 1;
        }
        if bytes.get(at) != Some(&b'=') {
            return None;
        }
        at += 1;
        while bytes.get(at).is_some_and(u8::is_ascii_whitespace) {
            at += 1;
        }
        at = ident_end(bytes, at)?;
    }
    (bytes.get(at) == Some(&b')')).then_some(at + 1)
}

fn nested_pieces(bytes: &[u8], start: usize, end: usize) -> Vec<Piece> {
    scan(&bytes[start..end])
        .into_iter()
        .filter_map(|piece| match piece {
            Piece::Construct { .. } => Some(piece.shifted(start)),
            Piece::Malformed { kind, span: inner } => Some(Piece::Malformed {
                kind,
                span: span(start + inner.start(), start + inner.end()),
            }),
            Piece::Text(_) | Piece::Excluded(_) | Piece::Arguments(_) | Piece::Quarantined(_) => {
                None
            }
        })
        .collect()
}

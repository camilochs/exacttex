//! Questions other modules ask about a scanned buffer.

use super::boundaries::{balanced_end, is_escaped};
use super::regions::{Extent, command_extent};
use super::tables::{DEFINITION_COMMANDS, DISPLAY_MATH_ENVIRONMENTS, looks_like_a_construct_word};
use super::{EntryToken, Piece, scan};
use crate::source::Span;

/// Regions a reader looking for `commands` may search.
///
/// Prose, plus any excluded region that *is* one of those commands — a
/// command's arguments are an exclusion region, and the only reader entitled to
/// look inside one is the reader that asked for that command by name.
///
/// The distinction matters: `\bibliography{refs}` is a declaration, and the
/// same bytes inside a `\newcommand` body are not. Searching every excluded
/// region would find both; searching none would find neither.
#[must_use]
pub fn readable_for(bytes: &[u8], commands: &[&str]) -> Vec<Span> {
    let mut spans = Vec::new();
    for piece in scan(bytes) {
        match piece {
            Piece::Text(span) => spans.push(span),
            Piece::Arguments(span) => {
                let region = &bytes[span.start()..span.end()];
                if commands.iter().any(|command| {
                    region
                        .strip_prefix(b"\\")
                        .is_some_and(|rest| rest.starts_with(command.as_bytes()))
                }) {
                    spans.push(span);
                }
            }
            _ => {}
        }
    }
    spans
}

/// Whether a region is a display-math body: it opens with `\[`, `$$` or the
/// `\begin{…}` of a display environment, or it closes with that
/// environment's `\end{…}`.
///
/// Both ends are checked because the scanner's excluded piece for an
/// environment begins after the header slot (grammar §4) and so does not
/// carry its own `\begin`; it does carry the `\end`.
#[must_use]
pub fn is_display_math_region(region: &[u8]) -> bool {
    if region.starts_with(b"\\[") || region.starts_with(b"$$") {
        return true;
    }
    if let Some(rest) = region.strip_prefix(b"\\begin{")
        && let Some(close) = rest.iter().position(|byte| *byte == b'}')
        && is_display_math_name(&rest[..close])
    {
        return true;
    }
    let Some(open) = region
        .windows(b"\\end{".len())
        .rposition(|w| w == b"\\end{")
    else {
        return false;
    };
    region.ends_with(b"}")
        && is_display_math_name(&region[open + b"\\end{".len()..region.len() - 1])
}

/// Whether a region is an inline-math body, `$…$`.
///
/// LaTeX defines a `\\label` wherever it is expanded, and authors label a
/// line of an `algorithmic` block from inside the `$…$` of its statement
/// (arXiv 2304.09850, #238). Constructs are still not recognised here.
fn is_inline_math(region: &[u8]) -> bool {
    region.len() >= 2
        && region.starts_with(b"$")
        && !region.starts_with(b"$$")
        && region.ends_with(b"$")
}

fn is_display_math_name(name: &[u8]) -> bool {
    DISPLAY_MATH_ENVIRONMENTS
        .iter()
        .any(|(known, _)| known.as_bytes() == name)
}

/// The bytes of a revision the final view drops, and the bytes it keeps.
///
/// `@add` keeps its body. `@del` and `@note` keep nothing. `@sub` drops its
/// old half and keeps the new one. `None` for a construct that is not a
/// revision, or a substitution with no separator.
pub(super) fn revision_halves(
    bytes: &[u8],
    kind: EntryToken,
    construct: Span,
) -> Option<(std::ops::Range<usize>, std::ops::Range<usize>)> {
    let own = bytes.get(construct.start()..construct.end())?;
    let open = construct.start() + own.iter().position(|byte| *byte == b'{')?;
    let end = construct.end().checked_sub(1).filter(|end| *end > open)?;
    match kind {
        EntryToken::Add => Some((end..end, open + 1..end)),
        EntryToken::Del | EntryToken::Note => Some((open + 1..end, end..end)),
        EntryToken::Sub => {
            let separator = substitution_separator(bytes, open + 1, end)?;
            Some((open + 1..separator, (separator + 2).min(end)..end))
        }
        _ => None,
    }
}

/// The macros `bytes` defines to throw their arguments away: at least one
/// parameter, and a body that uses none.
///
/// `\newcommand{\hide}[1]{}` is how an author switches a passage off, and
/// LaTeX never sees what `\hide{…}` holds. TeX discards an argument the body
/// does not name, so a body with no `#` discards them all. Read from the
/// definitions the scanner bounds: `\newcommand`, `\renewcommand` and
/// `\providecommand` with a parameter count, and `\def` with parameter text.
#[must_use]
pub fn discarding_macros(bytes: &[u8]) -> Vec<Vec<u8>> {
    scan(bytes)
        .into_iter()
        .filter_map(|piece| match piece {
            Piece::Arguments(span) => discarded_by_definition_at(bytes, span.start()),
            _ => None,
        })
        .collect()
}

/// The name a definition at `at` gives to a macro that discards its
/// arguments, read from the bytes themselves: the scanner bounds
/// `\newcommand\hide[1]{}`, with the name unbraced, short of its body.
fn discarded_by_definition_at(bytes: &[u8], at: usize) -> Option<Vec<u8>> {
    let letters = |from: usize| {
        from + bytes[from..]
            .iter()
            .take_while(|byte| byte.is_ascii_alphabetic())
            .count()
    };
    let spaces = |from: usize| {
        from + bytes[from..]
            .iter()
            .take_while(|byte| matches!(byte, b' ' | b'\t'))
            .count()
    };
    let command_end = letters(at + 1);
    let command = &bytes[at + 1..command_end];
    let counted = matches!(command, b"newcommand" | b"renewcommand" | b"providecommand");
    if !counted && command != b"def" {
        return None;
    }
    // The name: `{\hide}` or `\hide`, after an optional star.
    let mut cursor = spaces(command_end);
    if bytes.get(cursor) == Some(&b'*') {
        cursor = spaces(cursor + 1);
    }
    let braced = bytes.get(cursor) == Some(&b'{');
    if braced {
        cursor = spaces(cursor + 1);
    }
    if bytes.get(cursor) != Some(&b'\\') {
        return None;
    }
    let name_end = letters(cursor + 1);
    let name = &bytes[cursor + 1..name_end];
    cursor = spaces(name_end);
    if braced {
        if bytes.get(cursor) != Some(&b'}') {
            return None;
        }
        cursor = spaces(cursor + 1);
    }
    // What stands before the body says whether the macro takes an argument.
    let open = cursor + bytes[cursor..].iter().position(|byte| *byte == b'{')?;
    let before = &bytes[cursor..open];
    let takes_arguments = if counted {
        before.first() == Some(&b'[') && before.get(1).is_some_and(|d| (b'1'..=b'9').contains(d))
    } else {
        before.contains(&b'#')
    };
    if before.contains(&b'\n') || name.is_empty() || !takes_arguments {
        return None;
    }
    let body = &bytes[open..balanced_end(bytes, open)?];
    (!body.contains(&b'#')).then(|| name.to_vec())
}

/// The span of every call of one of `macros` with the arguments it claims.
#[must_use]
pub fn calls_of(bytes: &[u8], macros: &[Vec<u8>]) -> Vec<Span> {
    scan(bytes)
        .into_iter()
        .filter_map(|piece| match piece {
            Piece::Arguments(span) => Some(span),
            _ => None,
        })
        .filter(|span| {
            let region = &bytes[span.start()..span.end()];
            region.strip_prefix(b"\\").is_some_and(|rest| {
                let word = rest
                    .iter()
                    .take_while(|byte| byte.is_ascii_alphabetic())
                    .count();
                macros.iter().any(|name| name.as_slice() == &rest[..word])
            })
        })
        .collect()
}

/// The inside of each braced field of a typed block, in source order.
///
/// `caption = {…}` lowers to `\\caption{…}`, and what an author writes in
/// one is what they would write in the other. Nothing for a construct that
/// is not a typed block, or a block that does not parse.
pub(super) fn block_fields(
    bytes: &[u8],
    kind: EntryToken,
    construct: Span,
) -> Vec<std::ops::Range<usize>> {
    let (block, entry) = match kind {
        EntryToken::Figure => (crate::blocks::BlockKind::Figure, b"\\figure(".len()),
        EntryToken::Table => (crate::blocks::BlockKind::Table, b"\\table(".len()),
        _ => return Vec::new(),
    };
    let at = construct.start();
    let Ok(block) = crate::blocks::parse_block(bytes, block, at, at + entry) else {
        return Vec::new();
    };
    block
        .fields
        .into_iter()
        .filter_map(|field| match field.value {
            crate::blocks::Value::Braced(value) if value.len() >= 2 => {
                Some(value.start() + 1..value.end() - 1)
            }
            _ => None,
        })
        .collect()
}

/// What the final view of the document does not carry: the body of every
/// `@del` and `@note`, and the old half of every `@sub`.
///
/// The sources are checked in the final view (`docs/revisions.md` §8). A
/// construct in one of these spans declares nothing and demands nothing: an
/// `@id` in a deleted section left its name declared with no `\\label` to
/// carry it, and a section moved by a `@del` and an `@add` was reported as
/// declared twice (#249).
#[must_use]
pub fn withdrawn_content(bytes: &[u8]) -> Vec<Span> {
    fn visit(bytes: &[u8], pieces: &[Piece], found: &mut Vec<Span>) {
        for piece in pieces {
            let Piece::Construct {
                kind,
                span,
                children,
            } = piece
            else {
                continue;
            };
            if let Some((dropped, _)) = revision_halves(bytes, *kind, *span)
                && !dropped.is_empty()
            {
                found.push(Span::new(
                    u32::try_from(dropped.start).unwrap_or(u32::MAX),
                    u32::try_from(dropped.end).unwrap_or(u32::MAX),
                ));
            }
            visit(bytes, children, found);
        }
    }
    let mut found = Vec::new();
    visit(bytes, &scan(bytes), &mut found);
    found
}

/// The parts of the conditional regions of `bytes` that LaTeX may typeset.
///
/// A conditional is excluded whole, because which branch runs is not known
/// without running TeX. For a reader asking whether a name is written
/// anywhere, both branches of `\ifjournal … \else … \fi` count: one of them
/// is typeset, and a paper of the corpus campaign declares the same label in
/// each (arXiv 2212.04008, #265). `\iffalse … \fi` is how authors switch
/// text off, and only what follows its own `\else` counts.
#[must_use]
pub fn undecided_branches(bytes: &[u8]) -> Vec<Span> {
    let declared = super::regions::declared_conditionals(bytes);
    scan(bytes)
        .into_iter()
        .filter_map(|piece| {
            let Piece::Excluded(span) = piece else {
                return None;
            };
            let region = &bytes[span.start()..span.end()];
            let rest = region.strip_prefix(b"\\if")?;
            let name_len = rest.iter().take_while(|b| b.is_ascii_alphabetic()).count();
            if &rest[..name_len] != b"false" {
                return Some(span);
            }
            let from = span.start() + else_of_the_conditional(region, &declared)?;
            Some(Span::new(
                u32::try_from(from).unwrap_or(u32::MAX),
                u32::try_from(span.end()).unwrap_or(u32::MAX),
            ))
        })
        .collect()
}

/// Where the `\else` branch of the conditional that opens `region` begins.
/// Nested conditionals are counted as the scanner counts them.
fn else_of_the_conditional(region: &[u8], declared: &[Vec<u8>]) -> Option<usize> {
    let mut depth = 0usize;
    let mut at = 0usize;
    while at < region.len() {
        let here = &region[at..];
        if super::tables::closes_a_conditional(here) {
            depth = depth.checked_sub(1)?;
            at += b"\\fi".len();
        } else if depth == 1 && here.starts_with(b"\\else") {
            return Some(at + b"\\else".len());
        } else if let Some(rest) = here.strip_prefix(b"\\if") {
            let name_len = rest.iter().take_while(|b| b.is_ascii_alphabetic()).count();
            if super::tables::opens_a_conditional(&rest[..name_len], declared) {
                depth += 1;
            }
            at += b"\\if".len() + name_len;
        } else {
            at += 1;
        }
    }
    None
}

/// Which pieces are part of a display body that an `@id` cut in several,
/// apart from the piece that carries the delimiter.
fn pieces_of_a_split_display(bytes: &[u8], pieces: &[Piece]) -> Vec<bool> {
    // A display body that holds an `@id` reaches here in several pieces:
    // the bytes before the construct, the construct, the bytes after it.
    // Only the last piece ends with the environment's `\end`, so the ones
    // before it are found from it, walking back over each `@id` (#225: a
    // `\label` beside an `@id` in one `align` was not read).
    let mut body = vec![false; pieces.len()];
    for last in 0..pieces.len() {
        // Only an environment's body is split this way, and its last piece
        // is the one that carries the `\\end`: a `$$…$$` or `\\[…\\]` after
        // an `@id` is a display of its own, and what precedes that `@id` may
        // be a comment.
        let closes_environment = matches!(&pieces[last], Piece::Excluded(span) if {
            let region = &bytes[span.start()..span.end()];
            is_display_math_region(region) && !region.starts_with(b"\\[") && !region.starts_with(b"$$")
        });
        if !closes_environment {
            continue;
        }
        let mut at = last;
        while at >= 2 {
            let (
                Piece::Excluded(before),
                Piece::Construct {
                    kind: EntryToken::Id,
                    span: id,
                    ..
                },
                Piece::Excluded(after),
            ) = (&pieces[at - 2], &pieces[at - 1], &pieces[at])
            else {
                break;
            };
            if before.end() != id.start() || id.end() != after.start() {
                break;
            }
            body[at - 2] = true;
            at -= 2;
        }
    }
    // A `\\[…\\]` or `$$…$$` body is split the same way, and there it is the
    // first piece that tells: it carries the opening delimiter and not the
    // closing one. The rest are found from it, walking forward over each
    // `@id` to the piece that closes the display (#270: a `\label` after an
    // `@id` in one `\\[…\\]` was not read).
    for first in 0..pieces.len() {
        let Piece::Excluded(span) = &pieces[first] else {
            continue;
        };
        let region = &bytes[span.start()..span.end()];
        let closer: &[u8] = if region.starts_with(b"\\[") {
            b"\\]"
        } else if region.starts_with(b"$$") {
            b"$$"
        } else {
            continue;
        };
        if region.len() >= 4 && region.ends_with(closer) {
            continue;
        }
        let mut at = first;
        while at + 2 < pieces.len() {
            let (
                Piece::Excluded(before),
                Piece::Construct {
                    kind: EntryToken::Id,
                    span: id,
                    ..
                },
                Piece::Excluded(after),
            ) = (&pieces[at], &pieces[at + 1], &pieces[at + 2])
            else {
                break;
            };
            if before.end() != id.start() || id.end() != after.start() {
                break;
            }
            body[at + 2] = true;
            if bytes[after.start()..after.end()].ends_with(closer) {
                break;
            }
            at += 2;
        }
    }
    body
}

/// Regions holding content a reader may search.
///
/// Prose, plus every excluded region except a definition's, plus display-math
/// bodies. A command's arguments are an exclusion region so that *constructs*
/// are not recognised there; a reader looking for the author's own `\label`
/// is asking a different question, and the answer differs only for
/// definitions. A display body is excluded for the same reason and read for
/// the same one: `\label{eq:x}` before `\end{align}` is where equations are
/// labelled, and an inventory that skipped it called correct references
/// undeclared (corpus E2, 17 labels in 6 papers).
#[must_use]
pub fn readable_content(bytes: &[u8]) -> Vec<Span> {
    let pieces = scan(bytes);
    let is_display = |piece: &Piece| matches!(piece, Piece::Excluded(span) if is_display_math_region(&bytes[span.start()..span.end()]));
    let body = pieces_of_a_split_display(bytes, &pieces);
    let mut spans = Vec::new();
    for (index, piece) in pieces.iter().enumerate() {
        match piece {
            Piece::Text(span) => spans.push(*span),
            Piece::Excluded(span)
                if body[index]
                    || is_display(piece)
                    || is_inline_math(&bytes[span.start()..span.end()]) =>
            {
                spans.push(*span);
            }
            Piece::Arguments(span) => {
                let region = &bytes[span.start()..span.end()];
                let defines = region.strip_prefix(b"\\").is_some_and(|rest| {
                    DEFINITION_COMMANDS.iter().any(|command| {
                        rest.strip_prefix(command.as_bytes()).is_some_and(|after| {
                            !after.first().is_some_and(u8::is_ascii_alphabetic)
                        })
                    })
                });
                if !defines {
                    spans.push(*span);
                }
            }
            // A braced field of a typed block lowers to a command's argument
            // and is read as one (#250).
            // What a revision keeps in the final view is content like the
            // text around it: a `\\label` in a proposed section is a
            // declaration (#249).
            Piece::Construct { kind, span, .. } => {
                for kept in revision_halves(bytes, *kind, *span)
                    .map(|(_, kept)| kept)
                    .into_iter()
                    .chain(block_fields(bytes, *kind, *span))
                {
                    let at = kept.start;
                    spans.extend(readable_content(&bytes[kept]).into_iter().map(|inner| {
                        Span::new(
                            u32::try_from(at + inner.start()).unwrap_or(u32::MAX),
                            u32::try_from(at + inner.end()).unwrap_or(u32::MAX),
                        )
                    }));
                }
            }
            _ => {}
        }
    }
    spans
}

/// Every environment the scanner read both ends of: the span of its name,
/// and the span from its `\begin` through its `\end`.
///
/// A `\begin` or `\end` counts only where the scanner read it as a command,
/// so one inside a comment, a verbatim body or a macro definition opens or
/// closes nothing. A display-math body is an excluded region that carries
/// its own `\end`, and closes here too. An environment whose `\end` was
/// never read — the author never wrote it, or the file went to quarantine
/// before it — has no extent the scanner located, and is left out. An
/// `@id` takes the class of the float around it from this list, which is
/// what keeps a second walk over the bytes from meeting a `\begin{figure}`
/// the scanner had excluded.
#[must_use]
pub fn closed_environments(bytes: &[u8]) -> Vec<(Span, Span)> {
    let mut open: Vec<(Span, usize)> = Vec::new();
    let mut closed = Vec::new();
    for piece in scan(bytes) {
        let (span, at) = match piece {
            Piece::Arguments(span) => (span, span.start()),
            Piece::Excluded(span) if is_display_math_region(&bytes[span.start()..span.end()]) => {
                let Some(end) = bytes[span.start()..span.end()]
                    .windows(b"\\end{".len())
                    .rposition(|w| w == b"\\end{")
                else {
                    continue;
                };
                (span, span.start() + end)
            }
            _ => continue,
        };
        if let Some(name) = environment_name(bytes, at, b"\\begin") {
            open.push((name, span.start()));
        } else if let Some(name) = environment_name(bytes, at, b"\\end") {
            let wanted = &bytes[name.start()..name.end()];
            // The innermost open environment of that name. Anything opened
            // after it and still open was never closed, and is dropped. The
            // body ends at the `}` closing the name: `\end` has no signature,
            // so its piece also claims any braced group that follows it.
            if let Some(index) = open
                .iter()
                .rposition(|(opened, _)| &bytes[opened.start()..opened.end()] == wanted)
            {
                let (opened, begin) = open[index];
                open.truncate(index);
                closed.push((
                    opened,
                    Span::new(
                        u32::try_from(begin).unwrap_or(u32::MAX),
                        u32::try_from(name.end() + 1).unwrap_or(u32::MAX),
                    ),
                ));
            }
        }
    }
    closed
}

/// The name in `\begin{name}` or `\end{name}` at `at`, given the keyword.
fn environment_name(bytes: &[u8], at: usize, keyword: &[u8]) -> Option<Span> {
    let mut cursor = at + keyword.len();
    if bytes.get(at..cursor)? != keyword {
        return None;
    }
    while bytes.get(cursor).is_some_and(u8::is_ascii_whitespace) {
        cursor += 1;
    }
    if bytes.get(cursor) != Some(&b'{') {
        return None;
    }
    let start = cursor + 1;
    let end = start
        + bytes[start..]
            .iter()
            .position(|byte| matches!(byte, b'}' | b'{' | b'\n' | b'\r'))?;
    (bytes[end] == b'}' && end > start).then(|| {
        Span::new(
            u32::try_from(start).unwrap_or(u32::MAX),
            u32::try_from(end).unwrap_or(u32::MAX),
        )
    })
}

/// The comma-separated keys in a construct payload, as byte ranges relative
/// to the payload, untrimmed.
///
/// One splitter for the checker, the editor and rename, so that "which key
/// is this" has one answer. A payload with no comma is one key; an empty
/// payload is one empty key.
#[must_use]
pub fn split_keys(payload: &[u8]) -> Vec<(usize, usize)> {
    let mut keys = Vec::new();
    let mut start = 0usize;
    for (at, byte) in payload.iter().enumerate() {
        if *byte == b',' {
            keys.push((start, at));
            start = at + 1;
        }
    }
    keys.push((start, payload.len()));
    keys
}

/// Every `@word(…)` in prose that no construct claims and that reads like
/// one.
///
/// The shape is the entry token's own — `@`, letters, `(`, a payload, `)` on
/// one line — with a word the grammar does not know. Such bytes are
/// transported, so `@eqref(eq:x)` reaches the PDF as literal text with exit
/// 0; the advisory built on this is what tells the author. Only prose is
/// searched: a comment, verbatim text, math or a command's data argument
/// keeps its bytes, and so does an email address (`a@b(` has a letter
/// before the `@`) or a control symbol (`\@ifnextchar(`). The prose inside
/// a typed block's braced fields and inside revision content is searched
/// too, because a caption is where the shape was first found in the wild.
#[must_use]
pub fn construct_shaped_text(bytes: &[u8]) -> Vec<Span> {
    let mut found = Vec::new();
    shapes_in(bytes, 0, bytes.len(), &mut found);
    found
}

/// Every construct written inside a command's data argument, with the
/// span of that command's name.
///
/// §8 makes a data argument an exclusion region, so `\\subfloat[@id(x)…]`
/// declares nothing: the bytes are transported and typeset as they stand.
/// The advisory built on this is what tells the author (#219). Found by
/// scanning the argument as the prose it would be, so a comment, math or a
/// verbatim command inside it still hides its bytes. A definition's body
/// is not searched, because nothing in it has been typeset, and neither is
/// `\\texttt`, which grammar §8 names as how prose shows a literal token.
#[must_use]
pub fn constructs_in_arguments(bytes: &[u8]) -> Vec<(Span, Span)> {
    let mut found = Vec::new();
    for piece in scan(bytes) {
        if let Piece::Arguments(span) = piece {
            constructs_in_argument(bytes, span.start(), span.end(), &mut found);
        }
    }
    found
}

/// Where the arguments of the command at `start` begin, past its name, or
/// `None` for the commands whose arguments are never searched for a
/// construct: a definition, whose body has not been typeset, and
/// `\\texttt`, which grammar §8 names as how prose shows a literal token.
pub(super) fn argument_content(bytes: &[u8], start: usize, end: usize) -> Option<usize> {
    let name_start = start + 1;
    let mut name_end = name_start;
    while name_end < end && bytes[name_end].is_ascii_alphabetic() {
        name_end += 1;
    }
    let name = &bytes[name_start..name_end];
    let exempt = name == b"texttt"
        || DEFINITION_COMMANDS
            .iter()
            .any(|command| command.as_bytes() == name);
    (!exempt).then_some(name_end)
}

fn constructs_in_argument(bytes: &[u8], start: usize, end: usize, found: &mut Vec<(Span, Span)>) {
    let Some(name_end) = argument_content(bytes, start, end) else {
        return;
    };
    let command = Span::new(
        u32::try_from(start).unwrap_or(u32::MAX),
        u32::try_from(name_end).unwrap_or(u32::MAX),
    );
    // Past the command's own name the bytes scan as prose would, which is
    // the question: what would have been a construct here.
    for piece in scan(&bytes[name_end..end]) {
        match piece {
            Piece::Construct { span, .. } | Piece::Malformed { span, .. } => found.push((
                Span::new(
                    u32::try_from(name_end + span.start()).unwrap_or(u32::MAX),
                    u32::try_from(name_end + span.end()).unwrap_or(u32::MAX),
                ),
                command,
            )),
            Piece::Arguments(span) => {
                constructs_in_argument(
                    bytes,
                    name_end + span.start(),
                    name_end + span.end(),
                    found,
                );
            }
            _ => {}
        }
    }
}

fn shapes_in(bytes: &[u8], start: usize, end: usize, found: &mut Vec<Span>) {
    for piece in scan(&bytes[start..end]) {
        match piece {
            Piece::Text(text) => {
                shapes_in_text(bytes, start + text.start(), start + text.end(), found);
            }
            Piece::Construct { kind, span, .. } => {
                let at = start + span.start();
                let close = start + span.end();
                match kind {
                    EntryToken::Figure | EntryToken::Table => {
                        let (block_kind, entry) = if kind == EntryToken::Figure {
                            (crate::blocks::BlockKind::Figure, b"\\figure(".len())
                        } else {
                            (crate::blocks::BlockKind::Table, b"\\table(".len())
                        };
                        let Ok(block) =
                            crate::blocks::parse_block(bytes, block_kind, at, at + entry)
                        else {
                            continue;
                        };
                        for field in block.fields {
                            if let crate::blocks::Value::Braced(value) = field.value {
                                shapes_in(bytes, value.start() + 1, value.end() - 1, found);
                            }
                        }
                    }
                    EntryToken::Add | EntryToken::Del | EntryToken::Sub | EntryToken::Note => {
                        // The header ends at its first `)`; the content is the
                        // balanced group after it.
                        let Some(header) = bytes[at..close].iter().position(|byte| *byte == b')')
                        else {
                            continue;
                        };
                        let Some(open) = bytes[at + header..close]
                            .iter()
                            .position(|byte| *byte == b'{')
                        else {
                            continue;
                        };
                        let open = at + header + open;
                        if let Some(end) = balanced_end(bytes, open).filter(|end| *end <= close) {
                            shapes_in(bytes, open + 1, end - 1, found);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

fn shapes_in_text(bytes: &[u8], start: usize, end: usize, found: &mut Vec<Span>) {
    let mut at = start;
    while at < end {
        if bytes[at] != b'@' {
            at += 1;
            continue;
        }
        let before = at.checked_sub(1).map(|i| bytes[i]);
        if before.is_some_and(|b| b == b'\\' || b == b'@' || b.is_ascii_alphanumeric()) {
            at += 1;
            continue;
        }
        let word_start = at + 1;
        let mut word_end = word_start;
        while word_end < end && bytes[word_end].is_ascii_alphabetic() {
            word_end += 1;
        }
        if word_end == word_start || bytes.get(word_end) != Some(&b'(') {
            at = word_end.max(at + 1);
            continue;
        }
        let Some(close) = bytes[word_end..end]
            .iter()
            .position(|byte| matches!(byte, b')' | b'\n' | b'\r'))
            .map(|i| word_end + i)
            .filter(|i| bytes[*i] == b')')
        else {
            at = word_end;
            continue;
        };
        if looks_like_a_construct_word(&bytes[word_start..word_end]) {
            found.push(Span::new(
                u32::try_from(at).unwrap_or(u32::MAX),
                u32::try_from(close + 1).unwrap_or(u32::MAX),
            ));
        }
        at = close + 1;
    }
}

/// The offsets of the `->` at the top level of a substitution body.
///
/// One walk serves both callers below. Each text piece is read to its last
/// byte: stopping one short, to have a byte to peek at, skipped a `}` that
/// ends a piece — `(lr){3-4}` glued to the next command — and every arrow
/// after it read as nested, so a well-formed substitution was refused with
/// XT1021 (issue #209).
fn top_level_arrows(bytes: &[u8], start: usize, end: usize) -> Vec<usize> {
    let mut depth = 1u32;
    let mut found = Vec::new();
    for piece in scan(&bytes[start..end]) {
        let Piece::Text(text) = piece else { continue };
        let mut at = start + text.start();
        let text_end = start + text.end();
        while at < text_end {
            if bytes[at] == b'\\'
                && let Extent::Through(next) = command_extent(bytes, at)
                && next <= text_end
            {
                at = next;
                continue;
            }
            if !is_escaped(bytes, at) {
                match bytes[at] {
                    b'{' => depth += 1,
                    b'}' => depth = depth.saturating_sub(1),
                    b'-' if depth == 1 && at + 1 < text_end && bytes[at + 1] == b'>' => {
                        found.push(at);
                        at += 2;
                        continue;
                    }
                    _ => {}
                }
            }
            at += 1;
        }
    }
    found
}

pub(crate) fn substitution_arrows(bytes: &[u8], start: usize, end: usize) -> usize {
    top_level_arrows(bytes, start, end).len()
}

/// The depth-one separator in a valid substitution.
#[must_use]
pub fn substitution_separator(bytes: &[u8], start: usize, end: usize) -> Option<usize> {
    top_level_arrows(bytes, start, end).first().copied()
}

/// The `label` values declared in listing-environment header options.
///
/// `\begin{lstlisting}[…, label={lst:x}]` declares `lst:x` with no `\label`
/// anywhere — the label is a package option, read here so a correct
/// `@ref(lst:x)` is not a false hard error. The environments are only the
/// ones whose `label` option *is* a reference target: `listings` runs
/// `\label` internally for it. `fancyvrb`'s `Verbatim` also takes a `label`
/// option, but there it titles the frame and declares nothing, and plain
/// `verbatim` takes no options at all — reading a `[` from its body as an
/// option list would misread a correct document.
///
/// Only headers the scanner itself opened are read: an excluded region that
/// begins with the environment's `\begin` is one the scanner entered, so a
/// `\begin{lstlisting}` inside a comment or another verbatim body never
/// reaches this.
///
/// A `\label{…}` written inside an option value declares too:
/// `[caption=Example\label{lst:x}]` is how many authors label a listing,
/// and `listings` typesets the caption, where that `\label` runs (corpus
/// campaign: ten references in one paper reported as undeclared, #213).
///
/// # Errors
///
/// A `label` value or a `\label` name that is not literal — a control
/// sequence, inner braces, non-ASCII — or an option list whose `]` cannot be
/// found returns the span it stopped at. The caller makes the whole inventory unavailable: a
/// half-read inventory turns correct references into false errors.
pub fn listing_header_labels(bytes: &[u8]) -> Result<Vec<(String, Span)>, Span> {
    const LABEL_OPTION_ENVIRONMENTS: &[&str] = &["lstlisting"];
    let mut found = Vec::new();
    for piece in scan(bytes) {
        let Piece::Excluded(region) = piece else {
            continue;
        };
        let start = region.start();
        let slice = &bytes[start..region.end()];
        let Some(rest) = slice.strip_prefix(b"\\begin{") else {
            continue;
        };
        let Some(close) = rest.iter().position(|byte| *byte == b'}') else {
            continue;
        };
        if !LABEL_OPTION_ENVIRONMENTS
            .iter()
            .any(|name| name.as_bytes() == &rest[..close])
        {
            continue;
        }
        let mut at = b"\\begin{".len() + close + 1;
        // Spaces and tabs may precede the option list; a line ending means
        // the body has begun and there are no options.
        while matches!(slice.get(at), Some(b' ' | b'\t')) {
            at += 1;
        }
        if slice.get(at) != Some(&b'[') {
            continue;
        }
        at += 1;
        let list_start = at;
        // The option list is TeX tokens under default category codes, so a
        // `%` opens a comment to the line ending — the measured header in
        // the Phase 0a paper carries one — and braces nest.
        let mut depth = 0usize;
        let mut segment = list_start;
        let mut closed = None;
        while at < slice.len() {
            match slice[at] {
                b'%' if !is_escaped(slice, at) => {
                    while at < slice.len() && slice[at] != b'\n' {
                        at += 1;
                    }
                    continue;
                }
                b'\\' if command_at(slice, at, b"\\label") => {
                    match read_label_command(slice, at + b"\\label".len()) {
                        Ok((name, open, end)) => {
                            found.push((
                                name,
                                Span::new(
                                    u32::try_from(start + open).unwrap_or(u32::MAX),
                                    u32::try_from(start + end).unwrap_or(u32::MAX),
                                ),
                            ));
                            at = end + 1;
                            continue;
                        }
                        Err(stop) => {
                            return Err(Span::new(
                                u32::try_from(start + at).unwrap_or(u32::MAX),
                                u32::try_from(start + stop).unwrap_or(u32::MAX),
                            ));
                        }
                    }
                }
                b'{' => depth += 1,
                b'}' => depth = depth.saturating_sub(1),
                b',' | b']' if depth == 0 => {
                    read_label_option(&slice[segment..at], start + segment, &mut found).map_err(
                        |offset| {
                            Span::new(
                                u32::try_from(start + segment + offset).unwrap_or(u32::MAX),
                                u32::try_from(start + at).unwrap_or(u32::MAX),
                            )
                        },
                    )?;
                    if slice[at] == b']' {
                        closed = Some(at);
                        break;
                    }
                    segment = at + 1;
                }
                _ => {}
            }
            at += 1;
        }
        if closed.is_none() {
            // The list never closes. Its contents cannot be bounded, so
            // nothing read from it may be trusted.
            return Err(region);
        }
    }
    Ok(found)
}

/// Whether the control word `name` (with its backslash) starts at `at`:
/// not escaped, and not the head of a longer control word.
fn command_at(slice: &[u8], at: usize, name: &[u8]) -> bool {
    slice[at..].starts_with(name)
        && !is_escaped(slice, at)
        && !slice
            .get(at + name.len())
            .is_some_and(u8::is_ascii_alphabetic)
}

/// Reads the arguments of a `\label` whose name ends at `cursor`: an
/// optional `[…]`, then `{name}`. Returns the trimmed name and the byte
/// range of the braced text, or the offset where a literal name stopped
/// being readable (a control sequence, an inner brace, a missing `}`).
fn read_label_command(slice: &[u8], mut cursor: usize) -> Result<(String, usize, usize), usize> {
    while matches!(slice.get(cursor), Some(b' ' | b'\t')) {
        cursor += 1;
    }
    if slice.get(cursor) == Some(&b'[') {
        let close = slice[cursor..]
            .iter()
            .position(|byte| *byte == b']')
            .ok_or(cursor)?;
        cursor += close + 1;
    }
    if slice.get(cursor) != Some(&b'{') {
        return Err(cursor);
    }
    let open = cursor + 1;
    let close = open
        + slice[open..]
            .iter()
            .position(|byte| matches!(byte, b'}' | b'{' | b'\\'))
            .ok_or(open)?;
    if slice[close] != b'}' {
        return Err(close);
    }
    let name = std::str::from_utf8(&slice[open..close])
        .ok()
        .map(str::trim)
        .filter(|name| {
            !name.is_empty()
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii() && !byte.is_ascii_control())
        })
        .ok_or(open)?;
    Ok((name.to_owned(), open, close))
}

/// Reads one `key = value` option segment, keeping only a literal `label`.
///
/// Returns the offset of an unusable `label` value inside the segment.
pub(crate) fn read_label_option(
    segment: &[u8],
    base: usize,
    found: &mut Vec<(String, Span)>,
) -> Result<(), usize> {
    let equals = segment.iter().position(|byte| *byte == b'=');
    let Some(equals) = equals else { return Ok(()) };
    let key: Vec<u8> = segment[..equals]
        .iter()
        .copied()
        .filter(|byte| !byte.is_ascii_whitespace())
        .collect();
    if key != b"label" {
        return Ok(());
    }
    let raw = &segment[equals + 1..];
    let lead = raw
        .iter()
        .position(|byte| !byte.is_ascii_whitespace())
        .unwrap_or(raw.len());
    let trail = raw
        .iter()
        .rposition(|byte| !byte.is_ascii_whitespace())
        .map_or(lead, |i| i + 1);
    let mut value = &raw[lead..trail];
    let mut offset = equals + 1 + lead;
    // The braced and unbraced forms both occur; strip one balanced pair.
    if value.first() == Some(&b'{') && value.last() == Some(&b'}') && value.len() >= 2 {
        value = &value[1..value.len() - 1];
        offset += 1;
    }
    let literal = !value.is_empty()
        && value.iter().all(|byte| {
            byte.is_ascii() && !byte.is_ascii_control() && !matches!(byte, b'\\' | b'{' | b'}')
        });
    if !literal {
        return Err(offset);
    }
    if let Ok(name) = std::str::from_utf8(value) {
        found.push((
            name.trim().to_owned(),
            Span::new(
                u32::try_from(base + offset).unwrap_or(u32::MAX),
                u32::try_from(base + offset + value.len()).unwrap_or(u32::MAX),
            ),
        ));
    }
    Ok(())
}

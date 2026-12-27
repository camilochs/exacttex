//! Deleted text arranged for `\sout`, for the marked view.
//!
//! `ulem` reads the argument of `\sout` word by word, and some commands stop
//! the run there. A footnote cannot be struck through at all: the strike ends
//! before it and starts again after it. A short citation, a reference that
//! `cleveref` or `hyperref` writes, a quantity of `siunitx` or a mark of `soul`
//! is struck as one box.

use crate::scanner::{Piece, balanced_end, control_word_at, optional_argument_end, scan};
use crate::table_rows::commented;

/// How a command stands in struck text.
enum Place {
    /// `\sout` reads it as it is.
    Inside,
    /// In an `\mbox`, which cannot break its line.
    Boxed,
    /// Between two strikes.
    Outside,
    /// Between two strikes, with its text struck where the note prints it.
    Note,
}

/// Where the command `name` with these arguments goes.
fn place(name: &[u8], arguments: &[u8]) -> Place {
    match name {
        b"footnote" | b"footnotetext" | b"tablefootnote" | b"endnote" | b"thanks" => Place::Note,
        // These print a mark and set the note themselves; `\autocite` does
        // where the style of the bibliography says so.
        b"footnotemark" | b"footcite" | b"footcites" | b"footcitetext" | b"footfullcite"
        | b"smartcite" | b"smartcites" | b"autocite" | b"Autocite" | b"autocites" | b"fullcite"
        | b"todo" => Place::Outside,
        _ if arguments.is_empty() => Place::Inside,
        // The last three mark an author, not a place in the text.
        b"ref" | b"eqref" | b"href" | b"nocite" | b"corref" | b"fnref" | b"tnoteref" => {
            Place::Inside
        }
        b"ul" | b"st" | b"hl" | b"so" | b"caps" | b"SI" | b"si" | b"num" | b"qty" | b"unit"
        | b"ang" | b"SIrange" | b"qtyrange" | b"numrange" => Place::Boxed,
        _ if is_citation(name) => {
            // More than two entries need to break their line.
            if arguments.split(|byte| *byte == b',').count() > 2 || arguments.len() > 80 {
                Place::Outside
            } else {
                Place::Boxed
            }
        }
        _ if name.ends_with(b"ref") || name.ends_with(b"refrange") => Place::Boxed,
        _ => Place::Inside,
    }
}

/// `latex` struck through. `None` when something that belongs outside the
/// strike stands inside a group or a formula, where the strike cannot stop, or
/// when the text cannot be read to its end.
pub(crate) fn struck(latex: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(latex.len() + 8);
    let mut piece = Vec::new();
    let mut depth = 0usize;
    let mut formula = false;
    let mut at = 0usize;
    while at < latex.len() {
        if let Some((name, after)) = control_word_at(latex, at) {
            let end = arguments_end(latex, after, is_citation(name));
            let place = match place(name, &latex[after..end]) {
                Place::Boxed if formula => Place::Inside,
                place => place,
            };
            match place {
                Place::Inside => {
                    piece.extend_from_slice(&latex[at..after]);
                    at = after;
                }
                Place::Boxed => {
                    piece.extend_from_slice(b"\\mbox{");
                    piece.extend_from_slice(&latex[at..end]);
                    close_citation(&mut piece);
                    piece.push(b'}');
                    at = end;
                }
                Place::Outside | Place::Note if depth > 0 || formula => return None,
                Place::Outside => {
                    push_struck(&mut piece, &mut out);
                    out.extend_from_slice(&latex[at..end]);
                    if !latex.get(end).is_some_and(u8::is_ascii_whitespace) {
                        close_citation(&mut out);
                    }
                    at = end;
                    // The space after a command's name is not printed.
                    while end == after && latex.get(at).is_some_and(u8::is_ascii_whitespace) {
                        at += 1;
                    }
                }
                Place::Note => {
                    push_struck(&mut piece, &mut out);
                    at = push_note(latex, at, after, &mut out)?;
                }
            }
            continue;
        }
        let end = match latex[at] {
            b'%' => latex[at..]
                .iter()
                .position(|byte| *byte == b'\n')
                .map_or(latex.len(), |line| at + line + 1),
            // A displayed formula has no place in a line of struck words.
            b'\\' if latex.get(at + 1) == Some(&b'[') => return None,
            b'$' if latex.get(at + 1) == Some(&b'$') => return None,
            b'\\' => {
                match latex.get(at + 1) {
                    Some(b'(') => formula = true,
                    Some(b')') => formula = false,
                    _ => {}
                }
                (at + 2).min(latex.len())
            }
            // In an argument TeX reads it as a parameter, in an address too.
            b'#' => return None,
            byte => {
                match byte {
                    b'{' => depth += 1,
                    b'}' => depth = depth.checked_sub(1)?,
                    b'$' => formula = !formula,
                    _ => {}
                }
                at + 1
            }
        };
        piece.extend_from_slice(&latex[at..end]);
        at = end;
    }
    push_struck(&mut piece, &mut out);
    (depth == 0).then_some(out)
}

/// Ends the strike: `piece` goes to `out` in its own `\sout`. The space at its
/// end stays outside, where the command that follows can take it back.
fn push_struck(piece: &mut Vec<u8>, out: &mut Vec<u8>) {
    let words = piece
        .iter()
        .rposition(|byte| !byte.is_ascii_whitespace())
        .map_or(0, |last| last + 1);
    // The line end of a comment closes it, and has to stay with it.
    let words = if commented(piece, words) {
        piece.len()
    } else {
        words
    };
    if words > 0 {
        out.extend_from_slice(b"\\xtexsout{");
        out.extend_from_slice(&piece[..words]);
        out.push(b'}');
    }
    out.extend_from_slice(&piece[words..]);
    piece.clear();
}

/// Writes the note at `at`, whose name ends at `after`, with its text red and
/// struck, and returns the offset past it.
fn push_note(latex: &[u8], at: usize, after: usize, out: &mut Vec<u8>) -> Option<usize> {
    let open = note_opens(latex, after)?;
    let end = balanced_end(latex, open)?;
    out.extend_from_slice(&latex[at..=open]);
    out.extend_from_slice(b"\\textcolor{red}{");
    out.extend_from_slice(&struck(&latex[open + 1..end - 1])?);
    out.extend_from_slice(b"}}");
    Some(end)
}

fn is_citation(name: &[u8]) -> bool {
    name.windows(4).any(|part| part == b"cite")
}

/// Writes an empty group after the citation that `out` ends in, if it does. A
/// superscript citation of `revtex4-1` looks at what follows it, to stand after
/// the full stop, and stops the run when that is a brace or a command (#343).
pub(crate) fn close_citation(out: &mut Vec<u8>) {
    let mut end = out.len();
    while end > 0 && b".,:;".contains(&out[end - 1]) {
        end -= 1;
    }
    let mut starts = (0..end).rev().filter(|&at| out[at] == b'\\');
    let ends_in_one = starts.any(|at| {
        control_word_at(out, at).is_some_and(|(name, after)| {
            // `\cites{a}{b}` would read the group as one more entry.
            is_citation(name)
                && !name.ends_with(b"cites")
                && end > after
                && arguments_end(out, after, true) == end
        })
    });
    if ends_in_one {
        out.extend_from_slice(b"{}");
    }
}

/// `latex` with the text of its notes, captions, figures and tables in `colour`: LaTeX
/// sets them apart, and there they do not take the colour around them (#344).
pub(crate) fn coloured_apart(latex: &[u8], colour: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(latex.len());
    let mut copied = 0usize;
    let hidden: Vec<_> = scan(latex)
        .into_iter()
        .filter_map(|piece| match piece {
            Piece::Excluded(span) | Piece::Quarantined(span) => Some(span.start()..span.end()),
            _ => None,
        })
        .collect();
    for at in 0..latex.len() {
        let Some((name, after)) = control_word_at(latex, at) else {
            continue;
        };
        let inside = if name == b"begin" {
            balanced_end(latex, after)
                .filter(|end| is_float(&latex[after + 1..end - 1]))
                .map(|end| begin_end(latex, end, &latex[after + 1..end - 1]))
        } else if matches!(place(name, &[]), Place::Note) {
            note_opens(latex, after).map(|open| open + 1)
        } else if matches!(name, b"caption" | b"captionabove" | b"captionbelow") {
            // The package `caption` sets it in the normal colour.
            let star = usize::from(latex.get(after) == Some(&b'*'));
            note_opens(latex, after + star).map(|open| open + 1)
        } else if name == b"captionof" {
            let kind = after + usize::from(latex.get(after) == Some(&b'*'));
            balanced_end(latex, kind)
                .and_then(|end| note_opens(latex, end))
                .map(|open| open + 1)
        } else {
            None
        };
        let Some(inside) = inside else { continue };
        // `at < copied` inside the arguments of a float, `[\footnote{n}]`.
        if at < copied || hidden.iter().any(|text| text.contains(&at)) {
            continue;
        }
        out.extend_from_slice(&latex[copied..inside]);
        out.extend_from_slice(&[b"\\color{", colour, b"}"].concat());
        copied = inside;
    }
    out.extend_from_slice(&latex[copied..]);
    out
}

/// Where the text of a note opens, past the name that ends at `after` and the
/// number it may give. `None` without a whole argument.
fn note_opens(latex: &[u8], after: usize) -> Option<usize> {
    let mut open = after;
    while latex.get(open) == Some(&b'[') {
        open = optional_argument_end(latex, open)?;
    }
    balanced_end(latex, open).map(|_| open)
}

fn is_float(name: &[u8]) -> bool {
    const FLOATS: [&[u8]; 7] = [
        b"figure",
        b"table",
        b"algorithm",
        b"wrapfigure",
        b"wraptable",
        b"sidewaysfigure",
        b"sidewaystable",
    ];
    FLOATS.contains(&name.strip_suffix(b"*").unwrap_or(name))
}

/// Offset past the arguments of a `\begin{name}` that ends at `at`. A space or
/// a line end may stand before each. A float takes no braces, except those that
/// text flows around, so a brace after it is its content.
pub(crate) fn begin_end(latex: &[u8], mut at: usize, name: &[u8]) -> usize {
    let braces = !is_float(name) || name.starts_with(b"wrap");
    loop {
        let mut open = at;
        while latex.get(open).is_some_and(u8::is_ascii_whitespace) {
            open += 1;
        }
        let blank_line = latex[at..open]
            .iter()
            .filter(|b| **b == b'\n')
            .nth(1)
            .is_some();
        let end = match latex.get(open) {
            _ if blank_line => None,
            Some(b'[') => optional_argument_end(latex, open),
            Some(b'{') if braces => balanced_end(latex, open),
            _ => None,
        };
        let Some(end) = end else { return at };
        at = end;
    }
}

/// Offset past the star and the arguments that follow a command's name at once.
/// `apacite` writes the words before a citation as `\cite<see>{q}`.
pub(crate) fn arguments_end(latex: &[u8], mut at: usize, citation: bool) -> usize {
    if latex.get(at) == Some(&b'*') {
        at += 1;
    }
    loop {
        let end = match latex.get(at) {
            Some(b'[') => optional_argument_end(latex, at),
            Some(b'{') => balanced_end(latex, at),
            Some(b'<') if citation => latex[at..]
                .iter()
                .position(|byte| *byte == b'>')
                .map(|close| at + close + 1),
            _ => None,
        };
        let Some(end) = end else { return at };
        at = end;
    }
}

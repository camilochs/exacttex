//! Deleted text arranged for `\sout`, for the marked view.
//!
//! `ulem` reads the argument of `\sout` word by word, and some commands stop
//! the run there. A footnote cannot be struck through at all: the strike ends
//! before it and starts again after it. A short citation, a reference that
//! `cleveref` or `hyperref` writes, a quantity of `siunitx` or a mark of `soul`
//! is struck as one box.

use crate::scanner::{balanced_end, control_word_at, optional_argument_end};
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
        _ if name.windows(4).any(|part| part == b"cite") => {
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
            let end = arguments_end(latex, after);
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
                    piece.push(b'}');
                    at = end;
                }
                Place::Outside | Place::Note if depth > 0 || formula => return None,
                Place::Outside => {
                    push_struck(&mut piece, &mut out);
                    out.extend_from_slice(&latex[at..end]);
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
        out.extend_from_slice(b"\\sout{");
        out.extend_from_slice(&piece[..words]);
        out.push(b'}');
    }
    out.extend_from_slice(&piece[words..]);
    piece.clear();
}

/// Writes the note at `at`, whose name ends at `after`, with its text red and
/// struck, and returns the offset past it.
fn push_note(latex: &[u8], at: usize, after: usize, out: &mut Vec<u8>) -> Option<usize> {
    let mut open = after;
    while latex.get(open) == Some(&b'[') {
        open = optional_argument_end(latex, open)?;
    }
    let end = balanced_end(latex, open)?;
    out.extend_from_slice(&latex[at..=open]);
    out.extend_from_slice(b"\\textcolor{red}{");
    out.extend_from_slice(&struck(&latex[open + 1..end - 1])?);
    out.extend_from_slice(b"}}");
    Some(end)
}

/// Offset past the star and the arguments that follow a command's name at once.
fn arguments_end(latex: &[u8], mut at: usize) -> usize {
    if latex.get(at) == Some(&b'*') {
        at += 1;
    }
    loop {
        let end = match latex.get(at) {
            Some(b'[') => optional_argument_end(latex, at),
            Some(b'{') => balanced_end(latex, at),
            _ => None,
        };
        let Some(end) = end else { return at };
        at = end;
    }
}

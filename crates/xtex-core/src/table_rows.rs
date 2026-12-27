//! Table rows read as cells, for the marked view.
//!
//! TeX ends a cell at `&` and a row at `\\`, and it finds neither inside a
//! group. A colour written around a whole row therefore takes the row's own
//! separators out of the table: the rows after it print on one line, or the
//! run stops. The marked view colours each cell instead, and this module says
//! where the cells are.

use std::ops::Range;

use crate::scanner::{
    EntryToken, balanced_end, control_word_at, entry_token_at, is_escaped, optional_argument_end,
};

/// One stretch of a half that holds table rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Part {
    /// What a cell prints, without the spaces and comments around it.
    Cell(Range<usize>),
    /// `&`, or the end of a row with its options: `\\[2pt]`.
    Separator(Range<usize>),
    /// A rule or another command that only works between rows.
    Rule(Range<usize>),
    /// A proposal inside this one that holds separators of its own, and whether
    /// it ends a row.
    Nested(Range<usize>, bool),
    /// Spaces, comments and notes, which print nothing.
    Blank(Range<usize>),
}

/// The old text of a cell, its new text, and the separator after it.
pub(crate) type PairedCell<'a> = (&'a [u8], &'a [u8], &'a [u8]);

impl Part {
    pub(crate) fn range(&self) -> Range<usize> {
        let (Self::Cell(range)
        | Self::Separator(range)
        | Self::Rule(range)
        | Self::Nested(range, _)
        | Self::Blank(range)) = self;
        range.clone()
    }
}

/// Commands that stand between rows, with their number of braced arguments.
/// They expand to `\noalign`, `\cr` or `\omit`, which TeX refuses inside a group.
///
/// `\hline` and `\cline` are LaTeX's; the rest belong to array, booktabs,
/// colortbl, longtable, hhline, makecell and arydshln.
const RULES: [(&[u8], usize); 23] = [
    (b"hline", 0),
    (b"cline", 1),
    (b"toprule", 0),
    (b"midrule", 0),
    (b"bottomrule", 0),
    (b"cmidrule", 1),
    (b"morecmidrules", 0),
    (b"addlinespace", 0),
    (b"specialrule", 3),
    (b"noalign", 1),
    (b"rowcolor", 1),
    (b"arrayrulecolor", 1),
    (b"endfirsthead", 0),
    (b"endhead", 0),
    (b"endfoot", 0),
    (b"endlastfoot", 0),
    (b"hhline", 1),
    (b"Xhline", 1),
    (b"Xcline", 2),
    (b"hdashline", 0),
    (b"cdashline", 1),
    (b"firsthline", 0),
    (b"lasthline", 0),
];

/// Environments whose body is read as cells and rows.
const TABLES: [&[u8]; 13] = [
    b"tabular",
    b"tabular*",
    b"tabularx",
    b"tabulary",
    b"longtable",
    b"xltabular",
    b"supertabular",
    b"xtabular",
    b"NiceTabular",
    b"tblr",
    b"longtblr",
    b"tabu",
    b"longtabu",
];

/// Whether the innermost environment open at the end of `before` is a table.
/// `None` when no environment is open there.
pub(crate) fn in_table(before: &[u8]) -> Option<bool> {
    let mut closed = 0usize;
    for at in (0..before.len()).rev() {
        let (is_end, name_at) = match control_word_at(before, at) {
            Some((b"begin", end)) => (false, end),
            Some((b"end", end)) => (true, end),
            _ => continue,
        };
        if commented(before, at) {
            continue;
        }
        if is_end {
            closed += 1;
        } else if closed > 0 {
            closed -= 1;
        } else {
            let end = balanced_end(before, name_at)?;
            return Some(TABLES.contains(&&before[name_at + 1..end - 1]));
        }
    }
    None
}

/// Whether a `%` earlier in the line makes `at` part of a comment.
pub(crate) fn commented(bytes: &[u8], at: usize) -> bool {
    let line = bytes[..at].iter().rposition(|byte| *byte == b'\n');
    let line = line.map_or(0, |newline| newline + 1);
    (line..at).any(|at| bytes[at] == b'%' && !is_escaped(bytes, at))
}

/// The parts of a half that holds table rows, in order and covering every
/// byte. `None` when the half is not table rows, or when it opens or closes an
/// environment or a group whose other end lies outside it.
///
/// `&`, a rule and a spanning cell say it by themselves, so the rows of a file
/// that a table reads in are known without the table. `\\` does not, because
/// prose breaks lines with it: it counts when the half stands `in_table`.
pub(crate) fn rows(bytes: &[u8], in_table: bool) -> Option<Vec<Part>> {
    let (parts, found) = read(bytes, in_table)?;
    found.then_some(parts)
}

/// The parts of a half known to stand in a table, one cell or several.
pub(crate) fn parts(bytes: &[u8]) -> Option<Vec<Part>> {
    read(bytes, true).map(|(parts, _)| parts)
}

/// The parts, and whether they say by themselves that they are table rows.
fn read(bytes: &[u8], in_table: bool) -> Option<(Vec<Part>, bool)> {
    let mut parts = Vec::new();
    let mut found = false;
    let mut cell: Option<Range<usize>> = None;
    let mut row_start = true;
    let mut at = 0usize;
    while at < bytes.len() {
        let blank = blank_end(bytes, at);
        if blank > at {
            at = blank;
            if cell.is_none() {
                push_blank(&mut parts, at);
            }
            continue;
        }
        let divides = if let Some(end) = separator_end(bytes, at) {
            row_start = bytes[at] != b'&';
            found |= !row_start || in_table;
            Some(Part::Separator(at..end))
        } else if let Some((nested, ends_a_row)) = nested_rows(bytes, at, in_table) {
            row_start = ends_a_row;
            found = true;
            Some(Part::Nested(nested, ends_a_row))
        } else if cell.is_none() && row_start {
            let rule = rule_end(bytes, at).map(|end| Part::Rule(at..end));
            found |= rule.is_some();
            rule
        } else {
            None
        };
        if let Some(part) = divides {
            parts.extend(cell.take().map(Part::Cell));
            push_blank(&mut parts, at);
            at = part.range().end;
            parts.push(part);
            continue;
        }
        if cell.is_none() {
            found |= match control_word_at(bytes, at) {
                Some((b"multicolumn", _)) => true,
                Some((b"caption", _)) => in_table,
                _ => false,
            };
        }
        let end = unit_end(bytes, at)?;
        cell = Some(cell.map_or(at, |cell| cell.start)..end);
        at = end;
    }
    parts.extend(cell.map(Part::Cell));
    push_blank(&mut parts, bytes.len());
    Some((parts, found))
}

/// The proposal at `at`, if it holds separators, and whether it ends a row.
/// Its cells take its own colour.
fn nested_rows(bytes: &[u8], at: usize, in_table: bool) -> Option<(Range<usize>, bool)> {
    let (EntryToken::Add | EntryToken::Del | EntryToken::Sub, _) = entry_token_at(bytes, at)?
    else {
        return None;
    };
    let open = at + bytes[at..].iter().position(|byte| *byte == b'{')?;
    let end = balanced_end(bytes, open)?;
    let inside = &bytes[open + 1..end - 1];
    let parts = rows(inside, in_table)?;
    Some((at..end, ends_a_row(inside, &parts)))
}

/// The cells of two halves that are the same stretch of a row or of several,
/// each with its counterpart and the separator after it. `None` when their
/// separators differ, when a rule or another proposal stands between their
/// cells, when they are whole rows, or when a cell changes the columns it spans.
pub(crate) fn paired_cells<'a>(
    old: &'a [u8],
    new: &'a [u8],
    in_table: bool,
) -> Option<Vec<PairedCell<'a>>> {
    let (was, now) = (cells(old, in_table)?, cells(new, in_table)?);
    if was.len() != now.len() {
        return None;
    }
    let pairs = was.into_iter().zip(now);
    pairs
        .map(|((was, before), (now, after))| {
            let columns = |cell: &'a [u8]| spanning(cell).map(|printed| &cell[..printed.start]);
            (before == after && columns(was) == columns(now)).then_some((was, now, after))
        })
        .collect()
}

/// Each cell with the separator after it, empty after the last one.
fn cells(bytes: &[u8], in_table: bool) -> Option<Vec<(&[u8], &[u8])>> {
    let parts = rows(bytes, in_table)?;
    if ends_a_row(bytes, &parts) {
        return None;
    }
    let mut cells = Vec::new();
    let mut cell = &bytes[..0];
    for part in parts {
        match part {
            Part::Cell(range) => cell = &bytes[range],
            Part::Separator(range) => {
                cells.push((cell, &bytes[range]));
                cell = &bytes[..0];
            }
            Part::Rule(_) | Part::Nested(..) => return None,
            Part::Blank(_) => {}
        }
    }
    cells.push((cell, &bytes[..0]));
    Some(cells)
}

/// What each cell prints, those of a proposal inside this one included.
pub(crate) fn cell_texts<'a>(bytes: &'a [u8], parts: &[Part]) -> Vec<&'a [u8]> {
    let mut texts = Vec::new();
    for part in parts {
        let text = &bytes[part.range()];
        match part {
            Part::Cell(_) => texts.push(text),
            Part::Nested(..) => {
                let open = text.iter().position(|byte| *byte == b'{');
                let inside = &text[open.map_or(0, |open| open + 1)..text.len() - 1];
                texts.extend(self::parts(inside).map_or(vec![inside], |p| cell_texts(inside, &p)));
            }
            Part::Separator(_) | Part::Rule(_) | Part::Blank(_) => {}
        }
    }
    texts
}

/// Whether a new row can follow these parts: a row or a rule ends them.
pub(crate) fn ends_a_row(bytes: &[u8], parts: &[Part]) -> bool {
    match last_printed(parts) {
        Some(Part::Separator(range)) => bytes[range.start] != b'&',
        Some(Part::Nested(_, ends_a_row)) => *ends_a_row,
        Some(Part::Cell(_)) => false,
        _ => true,
    }
}

fn last_printed(parts: &[Part]) -> Option<&Part> {
    parts.iter().rfind(|part| !matches!(part, Part::Blank(_)))
}

/// The argument that `\multicolumn`, or the `\caption` of a longtable, prints.
/// Both have to be the first thing in their cell, so the colour goes inside.
pub(crate) fn spanning(cell: &[u8]) -> Option<Range<usize>> {
    let (name, mut at) = control_word_at(cell, 0)?;
    let before = match name {
        b"multicolumn" => 2,
        b"caption" => 0,
        _ => return None,
    };
    at += usize::from(cell.get(at) == Some(&b'*'));
    at = options_end(cell, at);
    for _ in 0..before {
        at = balanced_end(cell, blank_end(cell, at))?;
    }
    let open = blank_end(cell, at);
    Some(open + 1..balanced_end(cell, open)? - 1)
}

/// Adds the stretch between the last part and `end`, if there is any.
fn push_blank(parts: &mut Vec<Part>, end: usize) {
    let start = parts.last().map_or(0, |part| part.range().end);
    if start < end {
        parts.push(Part::Blank(start..end));
    }
}

/// Offset past the spaces, line ends, comments and notes at `at`.
fn blank_end(bytes: &[u8], mut at: usize) -> usize {
    loop {
        match bytes.get(at) {
            Some(b'%') => {
                while bytes.get(at).is_some_and(|byte| *byte != b'\n') {
                    at += 1;
                }
            }
            Some(byte) if byte.is_ascii_whitespace() => at += 1,
            Some(b'@') => match note_end(bytes, at) {
                Some(end) => at = end,
                None => return at,
            },
            _ => return at,
        }
    }
}

fn note_end(bytes: &[u8], at: usize) -> Option<usize> {
    let (EntryToken::Note, _) = entry_token_at(bytes, at)? else {
        return None;
    };
    balanced_end(
        bytes,
        at + bytes[at..].iter().position(|byte| *byte == b'{')?,
    )
}

/// Offset past the cell or row separator at `at`.
fn separator_end(bytes: &[u8], at: usize) -> Option<usize> {
    if bytes[at] == b'&' {
        return Some(at + 1);
    }
    let mut end = if bytes[at..].starts_with(b"\\\\") {
        at + 2
    } else {
        let (name, end) = control_word_at(bytes, at)?;
        [&b"tabularnewline"[..], b"cr", b"crcr"]
            .contains(&name)
            .then_some(end)?
    };
    if bytes.get(end) == Some(&b'*') {
        end += 1;
    }
    Some(options_end(bytes, end))
}

/// Offset past the rule at `at`, its options and its arguments included.
fn rule_end(bytes: &[u8], at: usize) -> Option<usize> {
    let (name, end) = control_word_at(bytes, at)?;
    let (_, arguments) = RULES.iter().find(|(rule, _)| *rule == name)?;
    let mut end = options_end(bytes, end);
    for _ in 0..*arguments {
        end = balanced_end(bytes, blank_end(bytes, end))?;
    }
    Some(options_end(bytes, end))
}

/// Offset past the `[…]` and `(…)` that follow at once, as in `\\[2pt]` and
/// `\cmidrule(lr)`.
fn options_end(bytes: &[u8], mut at: usize) -> usize {
    loop {
        let end = match bytes.get(at) {
            Some(b'[') => optional_argument_end(bytes, at),
            Some(b'(') => bytes[at..]
                .iter()
                .position(|byte| *byte == b')')
                .map(|close| at + close + 1),
            _ => None,
        };
        let Some(end) = end else { return at };
        at = end;
    }
}

/// Offset past what stands at `at` and cannot be divided: a group, an
/// environment, a command's name, or one byte. `None` where the end is missing.
fn unit_end(bytes: &[u8], at: usize) -> Option<usize> {
    match bytes[at] {
        b'{' => balanced_end(bytes, at),
        b'}' => None,
        b'\\' => match control_word_at(bytes, at) {
            Some((b"begin", _)) => environment_end(bytes, at),
            Some((b"end", _)) => None,
            Some((_, end)) => Some(end),
            None => Some((at + 2).min(bytes.len())),
        },
        _ => Some(at + 1),
    }
}

/// Offset past the `\end{…}` of the environment that opens at `at`.
fn environment_end(bytes: &[u8], mut at: usize) -> Option<usize> {
    let mut depth = 0usize;
    while at < bytes.len() {
        at = blank_end(bytes, at);
        match control_word_at(bytes, at) {
            Some((b"begin", end)) => {
                depth += 1;
                at = end;
            }
            Some((b"end", end)) => {
                depth -= 1;
                at = balanced_end(bytes, end)?;
                if depth == 0 {
                    return Some(at);
                }
            }
            Some((_, end)) => at = end,
            None if bytes.get(at) == Some(&b'\\') => at += 2,
            None => at += 1,
        }
    }
    None
}

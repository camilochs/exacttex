//! Constructs an author wrote where the scanner reads none.
//!
//! Grammar §8 makes every entry token ordinary bytes inside an excluded
//! region, so `@ref(x)` inside a conditional, inside mathematics or after a
//! `\catcode` is transported as it stands and typeset as literal text. The
//! bytes have to stay as they are; what changes is that the check says so
//! (#287). This module finds those constructs and the region that hides each
//! one, by reading the region's content exactly as prose would be read: what
//! prose would have recognised there is what the author wrote.

use super::boundaries::{is_escaped, span};
use super::queries::{argument_content, block_fields, revision_halves};
use super::regions::entry_token_at;
use super::{EntryToken, Opening, Piece, RegionKind, scan_recording};
use crate::source::Span;

/// What keeps the scanner from reading a construct.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hiding {
    /// `$…$`, `$$…$$`, `\[…\]`, or the body of a display environment.
    Mathematics,
    /// A conditional, from its `\if…` to its `\fi`.
    Conditional,
    /// From `\makeatletter` to `\makeatother`.
    InternalMacros,
    /// Recognition stopped before this point for the rest of the file.
    Stopped,
}

/// A construct written where constructs are not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Unread {
    /// The construct as prose would have read it.
    pub(crate) span: Span,
    /// The outermost region that hides it.
    pub(crate) hiding: Hiding,
    /// What opened that region.
    pub(crate) opener: Opener,
}

/// The bytes that opened a region — the `\if…`, the `\catcode`, the `$` —
/// and the kind of region they open. Empty for a display environment's
/// body, which begins after its header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Opener {
    pub(crate) span: Span,
    pub(crate) kind: RegionKind,
}

/// Every construct in `bytes` that a region the scanner does not read
/// hides, in source order.
///
/// Comments, verbatim material, a `\csname` name and the text after
/// `\end{document}` print nothing or print the bytes on purpose, and are
/// not searched; neither are a definition's body and `\texttt`, which
/// `XT1022` exempts for the same reasons. A construct directly inside a
/// command's data argument is `XT1022`'s and is not repeated here.
#[must_use]
pub(crate) fn unread_constructs(bytes: &[u8]) -> Vec<Unread> {
    // Most files hold no entry token in any region, and most regions hold
    // none: one pass finds them all, and a region without one is not read.
    let tokens: Vec<usize> = (0..bytes.len())
        .filter(|at| entry_token_at(bytes, *at).is_some())
        .collect();
    let mut found = Vec::new();
    if !tokens.is_empty() {
        let walk = Walk {
            bytes,
            tokens: &tokens,
        };
        walk.content(0, bytes.len(), None, &mut found);
    }
    found
}

/// The place where recognition stops for the rest of `bytes`, if it does.
#[must_use]
pub(crate) fn recognition_stop(bytes: &[u8]) -> Option<Opener> {
    let mut openings = Vec::new();
    let pieces = scan_recording(bytes, &mut openings);
    let Some(Piece::Quarantined(region)) = pieces.last() else {
        return None;
    };
    let opening = opening_of(&openings, region.start())?;
    Some(Opener {
        span: span(opening.at, opening.interior),
        kind: opening.kind,
    })
}

/// The opening a piece starting at `start` belongs to: the last one at or
/// before it, since the scanner is in one region at a time.
fn opening_of(openings: &[Opening], start: usize) -> Option<Opening> {
    let after = openings.partition_point(|opening| opening.at <= start);
    after.checked_sub(1).map(|index| openings[index])
}

struct Walk<'a> {
    bytes: &'a [u8],
    tokens: &'a [usize],
}

impl Walk<'_> {
    /// Whether an entry token begins somewhere in `start..end`.
    fn holds_a_token(&self, start: usize, end: usize) -> bool {
        self.tokens.partition_point(|at| *at < start) < self.tokens.partition_point(|at| *at < end)
    }

    /// Reads `bytes[start..end]` as prose. With `hidden`, that is the content
    /// of a region where constructs are not read, and every construct prose
    /// would find is reported under the outermost hiding.
    fn content(
        &self,
        start: usize,
        end: usize,
        hidden: Option<(Hiding, Opener)>,
        found: &mut Vec<Unread>,
    ) {
        if start >= end || !self.holds_a_token(start, end) {
            return;
        }
        let mut openings = Vec::new();
        for piece in scan_recording(&self.bytes[start..end], &mut openings) {
            match piece {
                Piece::Construct {
                    kind, span: own, ..
                } if hidden.is_none() => {
                    let (at, close) = (start + own.start(), start + own.end());
                    self.inside_a_construct(kind, span(at, close), found);
                }
                Piece::Construct { span: own, .. } | Piece::Malformed { span: own, .. } => {
                    let at = start + own.start();
                    if let Some((hiding, opener)) = hidden
                        && self.stands_alone(at)
                    {
                        found.push(Unread {
                            span: span(at, start + own.end()),
                            hiding,
                            opener,
                        });
                    }
                }
                Piece::Arguments(own) => {
                    let (at, close) = (start + own.start(), start + own.end());
                    if let Some(from) = argument_content(self.bytes, at, close) {
                        self.content(from, close, hidden, found);
                    }
                }
                Piece::Excluded(own) | Piece::Quarantined(own) => {
                    let quarantined = matches!(piece, Piece::Quarantined(_));
                    if let Some(opening) = opening_of(&openings, own.start()) {
                        self.region(start, own, opening, quarantined, hidden, found);
                    }
                }
                Piece::Text(_) => {}
            }
        }
    }

    /// The content of one excluded or quarantined piece of the slice that
    /// begins at `base`.
    fn region(
        &self,
        base: usize,
        own: Span,
        opening: Opening,
        quarantined: bool,
        hidden: Option<(Hiding, Opener)>,
        found: &mut Vec<Unread>,
    ) {
        let opener = Opener {
            span: span(base + opening.at, base + opening.interior),
            kind: opening.kind,
        };
        // A region whose end was not found hides everything after its
        // opener, whatever kind it was meant to be: the scanner never
        // located where it ends, so it cannot say the text after is not
        // prose.
        let hiding = if quarantined {
            Hiding::Stopped
        } else {
            match opening.kind {
                RegionKind::Math => Hiding::Mathematics,
                RegionKind::Conditional => Hiding::Conditional,
                RegionKind::InternalMacros => Hiding::InternalMacros,
                RegionKind::Comment
                | RegionKind::Verbatim
                | RegionKind::ControlName
                | RegionKind::AfterDocument
                | RegionKind::Hazard => return,
            }
        };
        // Only the piece that carries the opener skips it: a display body
        // cut by an `@id` continues in pieces that begin mid-formula.
        let from = base
            + if own.start() == opening.at {
                opening.interior
            } else {
                own.start()
            };
        let to = base + own.end();
        self.content(from, to, Some(hidden.unwrap_or((hiding, opener))), found);
    }

    /// The prose a construct carries, read as prose is: a typed block's
    /// braced fields and both halves of a revision.
    fn inside_a_construct(&self, kind: EntryToken, own: Span, found: &mut Vec<Unread>) {
        let halves = revision_halves(self.bytes, kind, own)
            .map(|(dropped, kept)| [dropped, kept])
            .into_iter()
            .flatten();
        for range in block_fields(self.bytes, kind, own)
            .into_iter()
            .chain(halves)
        {
            self.content(range.start, range.end, None, found);
        }
    }

    /// Whether the construct at `at` is a token of its own. An `@` after a
    /// letter, a digit, `@` or `\` is part of a word or a control sequence:
    /// with `@` a letter, `\pgf@id(` is one control word, and both regions
    /// that make `@` a letter — `\makeatletter` and a `\catcode` — are read
    /// here.
    fn stands_alone(&self, at: usize) -> bool {
        let before = at.checked_sub(1).map(|index| self.bytes[index]);
        match self.bytes[at] {
            b'@' => !before.is_some_and(|b| b == b'\\' || b == b'@' || b.is_ascii_alphanumeric()),
            b'\\' => !is_escaped(self.bytes, at),
            _ => !before.is_some_and(|b| b == b'\\' || b.is_ascii_alphanumeric()),
        }
    }
}

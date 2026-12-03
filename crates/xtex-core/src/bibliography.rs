//! Where citation keys come from, and when we may say one is missing.
//!
//! `@cite(k)` can only be checked against a key set, and a LaTeX document
//! declares its bibliography in three ways. Two point at a `.bib` file; the
//! third puts the entries in the document itself.
//!
//! # The rule that keeps this honest
//!
//! Any failure makes the whole document's state [`Bibliography::Unavailable`]
//! rather than yielding a partial key set. A partial set produces false
//! "missing key" errors, which is worse than no checking: it teaches an author
//! to distrust the diagnostic, and then the real missing key is ignored too.
//!
//! Under `Unavailable`, a citation gets an advisory saying checking was not
//! possible. It never gets a missing-key error, and the exit code does not
//! change.
//!
//! # What this does not check
//!
//! That a key **exists**. Not that the entry behind it is real. An entry with a
//! correct title, a DOI that resolves and a fabricated author list satisfies
//! every check here, because from inside the document that key exists and is
//! spelled correctly. Verifying an entry against Crossref or arXiv is a
//! different job and needs the network.

use std::collections::{BTreeMap, BTreeSet};

use crate::source::{SourceId, Sources, Span};
use crate::symbols::{Reference, SymbolTable};

/// Why a key set could not be assembled.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Unavailable {
    /// The document declares no bibliography at all.
    NoneDeclared,
    /// A declared path is computed rather than literal, so it cannot be read.
    ComputedPath {
        /// Where the declaration is.
        span: Span,
    },
    /// A declared resource could not be read.
    Unreadable {
        /// The resource that was requested.
        name: String,
    },
    /// Recognition stopped before the end of a file, and the document
    /// writes entries of its own.
    ///
    /// An entry after that point cannot be seen, so the ones before it are a
    /// subset rather than a set.
    Quarantined,
    /// An entry's boundary could not be located.
    UnparsableEntry {
        /// The resource the entry is in.
        name: String,
        /// A location and description that can be printed without a source map.
        detail: String,
    },
}

impl Unavailable {
    /// Why the key set is missing, in the words a reader of the diagnostic needs.
    ///
    /// The derived `Debug` spelling carries field names and byte offsets, which
    /// are the compiler's business rather than the author's.
    #[must_use]
    pub fn reason(&self) -> String {
        match self {
            Self::NoneDeclared => "the document declares no bibliography".to_owned(),
            Self::ComputedPath { .. } => {
                "the declared bibliography path is computed rather than literal".to_owned()
            }
            Self::Unreadable { name } => format!("`{name}` could not be read"),
            Self::Quarantined => {
                "the document writes its own entries and a file could not be read to its end"
                    .to_owned()
            }
            Self::UnparsableEntry { name, detail } => {
                format!("`{name}` did not parse — {detail}")
            }
        }
    }
}

/// What the document's bibliography amounts to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bibliography {
    /// Every declared resource was read and every entry parsed.
    Complete(BTreeSet<String>),
    /// Something failed, so no key may be called missing.
    Unavailable(Unavailable),
}

impl Bibliography {
    /// Whether `key` is absent from a key set that is known to be complete.
    ///
    /// Returns `false` under [`Bibliography::Unavailable`], because absence of
    /// evidence is not evidence of absence and the caller must not report a
    /// missing key it cannot substantiate.
    #[must_use]
    pub fn is_missing(&self, key: &str) -> bool {
        match self {
            Self::Complete(keys) => !keys.contains(key),
            Self::Unavailable(_) => false,
        }
    }

    /// The keys, when they are known.
    #[must_use]
    pub const fn keys(&self) -> Option<&BTreeSet<String>> {
        match self {
            Self::Complete(keys) => Some(keys),
            Self::Unavailable(_) => None,
        }
    }
}

/// A `.bib` file the document says it uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resource {
    /// The path as the document wrote it, with `.bib` appended if it lacked it.
    pub name: String,
    /// The declaration it came from, for a diagnostic.
    pub span: Span,
}

/// A file the document writes itself, with `\begin{filecontents}{name}`.
///
/// Springer's and Elsevier's templates are often shipped this way: the
/// `.bib` lives inside the document and TeX writes it at compile time, so no
/// such file exists in the project. Read only as a project file, the
/// bibliography was "unreadable" and no citation was checked or verified
/// (vitela, 2026-11-21).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Embedded {
    /// The document that holds the block.
    pub source: SourceId,
    /// The body, in that document: from the line after `\begin` to `\end`.
    pub body: Span,
    /// The body's bytes.
    pub bytes: Vec<u8>,
    /// `[overwrite]` or `[force]`: TeX writes the body even over an existing
    /// file, so the body is what BibTeX reads. Without it an existing file wins.
    pub overwrite: bool,
}

/// What a document declares about its bibliography.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Declared {
    /// External `.bib` files, in declaration order.
    pub resources: Vec<Resource>,
    /// Keys given by `\bibitem` inside the document itself.
    pub inline_keys: BTreeSet<String>,
    /// A declaration whose path could not be read literally.
    pub computed: Option<Span>,
    /// Files the document writes with `filecontents`, by name.
    pub embedded: BTreeMap<String, Embedded>,
    /// Whether an `\\addbibresource` was met: the document is a `biblatex`
    /// one, whose default processor, Biber, compares keys exactly. Without
    /// it the processor is BibTeX, which ignores letter case in keys.
    pub biblatex: bool,
}

/// Where a declared resource's bytes come from.
#[derive(Debug)]
pub enum Found<'a, T> {
    /// A file the host loaded.
    File(T),
    /// A `filecontents` block of a document.
    Block(&'a Embedded),
}

impl Declared {
    /// Where `resource` is read from: a file the host loads (`load`), or a
    /// `filecontents` block that writes it. TeX's rule decides between the
    /// two: the block replaces an existing file only with `[overwrite]`.
    pub fn resource<'a, T>(
        &'a self,
        resource: &Resource,
        load: impl FnOnce(&str) -> Option<T>,
    ) -> Option<Found<'a, T>> {
        let block = self.embedded.get(&resource.name);
        if let Some(block) = block.filter(|b| b.overwrite) {
            return Some(Found::Block(block));
        }
        load(&resource.name)
            .map(Found::File)
            .or(block.map(Found::Block))
    }
}

/// Reads what `source` declares about its bibliography.
///
/// Three forms are recognised, because real documents use all three. Measured
/// across 224 files: 39 point at a `.bib`, and 14 hold their entries inline
/// with 501 `\bibitem` between them.
///
/// A declaration counts only from a recognition region. One inside a comment, a
/// verbatim block or a macro body declares nothing, which is the same rule that
/// governs every other construct.
#[must_use]
pub fn declared_in(sources: &Sources, id: SourceId) -> Declared {
    let mut found = Declared::default();
    let Some(source) = sources.get(id) else {
        return found;
    };
    let bytes = source.bytes();

    // Prose, plus the two commands this reader is entitled to look inside.
    // `\bibitem` is included because a `thebibliography` environment holds them
    // and they are declarations there.
    for span in crate::scanner::readable_for(
        bytes,
        &[
            "bibliography",
            "addbibresource",
            "bibitem",
            "harvarditem",
            "begin",
        ],
    ) {
        let region = &bytes[span.start()..span.end()];
        let base = span.start();

        collect_resources(region, base, b"\\bibliography{", &mut found, true);
        found.biblatex |= find(region, 0, b"\\addbibresource").is_some();
        collect_resources(region, base, b"\\addbibresource{", &mut found, false);
        collect_bibitems(region, &mut found);
        collect_harvarditems(region, &mut found);
        collect_filecontents(bytes, base, region, id, &mut found);
    }
    // A `thebibliography` pasted into the document is a `.bbl` in the
    // source, and is read as one. Region by region, an entry whose key
    // stands on the line after a `%` lost it: the comment ends the region,
    // and ACM's style writes every entry that way (#255: three bundles of
    // eighty with a list in the document and no key read from it).
    for (name, body) in crate::scanner::closed_environments(bytes) {
        if &bytes[name.start()..name.end()] == b"thebibliography" {
            found
                .inline_keys
                .extend(keys_in_bbl(&bytes[body.start()..body.end()]));
        }
    }
    found
}

/// Finds `\begin{filecontents}[options]{name}` (or `filecontents*`) in one
/// region and records its body, up to `\end{filecontents`.
fn collect_filecontents(
    bytes: &[u8],
    base: usize,
    region: &[u8],
    id: SourceId,
    found: &mut Declared,
) {
    const OPEN: &[u8] = b"\\begin{filecontents";
    let mut at = 0usize;
    while let Some(hit) = find(region, at, OPEN) {
        at = hit + 1;
        let mut i = base + hit + OPEN.len();
        if bytes.get(i) == Some(&b'*') {
            i += 1;
        }
        if bytes.get(i) != Some(&b'}') {
            continue;
        }
        i += 1;
        let mut overwrite = false;
        if bytes.get(i) == Some(&b'[') {
            let Some(close) = bytes[i..].iter().position(|b| *b == b']') else {
                continue;
            };
            overwrite = bytes[i + 1..i + close]
                .split(|b| *b == b',')
                .any(|option| matches!(trim(option), b"overwrite" | b"force"));
            i += close + 1;
        }
        if bytes.get(i) != Some(&b'{') {
            continue;
        }
        let Some(close) = bytes[i..].iter().position(|b| *b == b'}').map(|n| i + n) else {
            continue;
        };
        let Ok(name) = std::str::from_utf8(trim(&bytes[i + 1..close])) else {
            continue;
        };
        let start = bytes[close..]
            .iter()
            .position(|b| *b == b'\n')
            .map_or(bytes.len(), |n| close + n + 1);
        let Some(end) = find(bytes, start, b"\\end{filecontents") else {
            continue;
        };
        found.embedded.insert(
            name.to_owned(),
            Embedded {
                source: id,
                body: Span::new(
                    u32::try_from(start).unwrap_or(u32::MAX),
                    u32::try_from(end).unwrap_or(u32::MAX),
                ),
                bytes: bytes[start..end].to_vec(),
                overwrite,
            },
        );
    }
}

/// Finds `\bibliography{a,b}` or `\addbibresource{a.bib}` in one region.
fn collect_resources(
    region: &[u8],
    base: usize,
    keyword: &[u8],
    found: &mut Declared,
    comma_separated: bool,
) {
    let mut at = 0usize;
    while let Some(hit) = find(region, at, keyword) {
        let open = hit + keyword.len();
        let Some(close) = region[open..]
            .iter()
            .position(|b| *b == b'}')
            .map(|i| open + i)
        else {
            at = open;
            continue;
        };
        let argument = &region[open..close];
        let span = Span::new(
            u32::try_from(base + hit).unwrap_or(u32::MAX),
            u32::try_from(base + close + 1).unwrap_or(u32::MAX),
        );

        // A path built from a macro cannot be resolved without expanding it,
        // and expanding is what this compiler does not do.
        if argument.contains(&b'\\') || argument.contains(&b'{') || argument.is_empty() {
            found.computed = Some(span);
            at = close + 1;
            continue;
        }

        let items: Vec<&[u8]> = if comma_separated {
            argument.split(|b| *b == b',').collect()
        } else {
            vec![argument]
        };
        for item in items {
            let trimmed = trim(item);
            if trimmed.is_empty() {
                found.computed = Some(span);
                continue;
            }
            let Ok(text) = std::str::from_utf8(trimmed) else {
                found.computed = Some(span);
                continue;
            };
            // `\bibliography{refs}` names the file without its extension;
            // `\addbibresource{refs.bib}` with it. Both must reach the same
            // name, and a `.BIB` written on a case-insensitive file system is
            // the same file as a `.bib`.
            let has_extension = std::path::Path::new(text)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("bib"));
            let name = if has_extension {
                text.to_owned()
            } else {
                format!("{text}.bib")
            };
            found.resources.push(Resource { name, span });
        }
        at = close + 1;
    }
}

/// Finds `\bibitem{key}` and `\bibitem[label]{key}` in one region.
///
/// Both forms occur: 483 without a label and 18 with, across the measured
/// corpus. A reader that handled only the common one would silently lose the
/// keys of the other. TeX skips the spaces after a control word and between
/// arguments, so `\bibitem {key}` is the same entry (corpus campaign, #215).
fn collect_bibitems(region: &[u8], found: &mut Declared) {
    let keyword = b"\\bibitem";
    let mut at = 0usize;
    while let Some(hit) = find(region, at, keyword) {
        let mut cursor = hit + keyword.len();
        cursor = skip_spaces(region, cursor);
        // An optional [label] may precede the key.
        if region.get(cursor) == Some(&b'[') {
            let Some(end) = optional_end(region, cursor) else {
                at = cursor;
                continue;
            };
            cursor = skip_spaces(region, end + 1);
        }
        let Some(close) = group_end(region, cursor) else {
            at = cursor.max(hit + 1);
            continue;
        };
        insert_key(&region[cursor + 1..close], found);
        at = close + 1;
    }
}

/// Where `key` is declared by a `\bibitem` of a `thebibliography` in
/// `bytes`: the span of the key itself, as [`entry_span_in_bib`] gives for a
/// `.bib`.
///
/// It reads the forms [`declared_in`] reads, so a key the checker accepts
/// from the list is a key a definition reaches: an optional label (braces
/// and all), spaces before the key, a `%` ending the label's line with the
/// key on the next one, and `harvard`'s `\harvarditem`, whose key is its
/// third argument (#327). A commented-out entry is skipped.
#[must_use]
pub fn bibitem_key_span(bytes: &[u8], key: &str) -> Option<Span> {
    // The entry command, and which of its mandatory arguments is the key.
    const ENTRIES: [(&[u8], usize); 2] = [(b"\\bibitem", 1), (b"\\harvarditem", 3)];
    for (name, body) in crate::scanner::closed_environments(bytes) {
        if &bytes[name.start()..name.end()] != b"thebibliography" {
            continue;
        }
        for (keyword, arguments) in ENTRIES {
            let mut at = body.start();
            while let Some(hit) = find(&bytes[..body.end()], at, keyword) {
                at = hit + keyword.len();
                if bytes.get(at).is_some_and(u8::is_ascii_alphabetic) || in_comment(bytes, hit) {
                    continue;
                }
                let Some((open, close)) = key_group(bytes, at, arguments) else {
                    continue;
                };
                let raw = &bytes[open + 1..close];
                if trim(raw) == key.as_bytes() {
                    let start =
                        open + 1 + raw.iter().take_while(|b| b.is_ascii_whitespace()).count();
                    return Some(Span::new(
                        u32::try_from(start).ok()?,
                        u32::try_from(start + key.len()).ok()?,
                    ));
                }
                at = close + 1;
            }
        }
    }
    None
}

/// The braces of the `arguments`-th mandatory argument of the command whose
/// name ends at `at`, after an optional `[label]`.
fn key_group(bytes: &[u8], at: usize, arguments: usize) -> Option<(usize, usize)> {
    let mut cursor = skip_filler(bytes, at);
    if bytes.get(cursor) == Some(&b'[') {
        cursor = skip_filler(bytes, optional_end(bytes, cursor)? + 1);
    }
    let mut group = None;
    for _ in 0..arguments {
        let close = group_end(bytes, cursor)?;
        group = Some((cursor, close));
        cursor = skip_filler(bytes, close + 1);
    }
    group
}

/// Whether an unescaped `%` earlier on the line of `at` comments it out.
fn in_comment(bytes: &[u8], at: usize) -> bool {
    let line = bytes[..at]
        .iter()
        .rposition(|b| *b == b'\n')
        .map_or(0, |newline| newline + 1);
    (line..at).any(|i| bytes[i] == b'%' && (i == 0 || bytes[i - 1] != b'\\'))
}

/// The offset after what TeX skips between a `\bibitem`'s arguments:
/// spaces, line ends, and comments to the end of their line.
fn skip_filler(bytes: &[u8], mut at: usize) -> usize {
    loop {
        match bytes.get(at) {
            Some(b' ' | b'\t' | b'\r' | b'\n') => at += 1,
            Some(b'%') => {
                while bytes.get(at).is_some_and(|b| *b != b'\n') {
                    at += 1;
                }
            }
            _ => return at,
        }
    }
}

/// Finds `\harvarditem[abbr]{authors}{year}{key}` in one region.
///
/// The entry form of the `harvard` package, which `natbib` reads as a
/// `\bibitem`: the key is the third mandatory argument (#215).
fn collect_harvarditems(region: &[u8], found: &mut Declared) {
    let keyword = b"\\harvarditem";
    let mut at = 0usize;
    while let Some(hit) = find(region, at, keyword) {
        at = hit + keyword.len();
        let mut cursor = skip_spaces(region, at);
        if region.get(cursor) == Some(&b'[') {
            let Some(end) = optional_end(region, cursor) else {
                continue;
            };
            cursor = skip_spaces(region, end + 1);
        }
        // authors, year, then the key.
        let mut key = None;
        for _ in 0..3 {
            let Some(close) = group_end(region, cursor) else {
                key = None;
                break;
            };
            key = Some((cursor + 1, close));
            cursor = skip_spaces(region, close + 1);
        }
        if let Some((open, close)) = key {
            insert_key(&region[open..close], found);
            at = close + 1;
        }
    }
}

/// The offset after any spaces and tabs, which TeX skips between a control
/// word and its argument.
fn skip_spaces(region: &[u8], mut at: usize) -> usize {
    while matches!(region.get(at), Some(b' ' | b'\t')) {
        at += 1;
    }
    at
}

/// The `]` that closes the optional argument opening at `open`.
///
/// TeX ends an optional argument at the first `]` outside braces, so a label
/// may hold one inside a group. ACM's style writes an undated entry as
/// `\\bibitem[\\protect\\citeauthoryear{A}{A}{[n. d.]}]`, and the first `]`
/// of the line is not the end of it (corpus campaign: two keys of two
/// papers read as absent from a `.bbl` that holds them, #255).
fn optional_end(region: &[u8], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut at = open + 1;
    while at < region.len() {
        match region[at] {
            b'\\' => at += 1,
            b'{' => depth += 1,
            b'}' => depth = depth.saturating_sub(1),
            b']' if depth == 0 => return Some(at),
            _ => {}
        }
        at += 1;
    }
    None
}

/// The `}` that closes the balanced group opening at `open`, if `open` is a `{`.
fn group_end(region: &[u8], open: usize) -> Option<usize> {
    if region.get(open) != Some(&b'{') {
        return None;
    }
    let mut depth = 0usize;
    let mut at = open;
    while let Some(byte) = region.get(at) {
        match byte {
            b'\\' => at += 1,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
        at += 1;
    }
    None
}

fn insert_key(raw: &[u8], found: &mut Declared) {
    if let Ok(key) = std::str::from_utf8(trim(raw))
        && !key.is_empty()
    {
        found.inline_keys.insert(key.to_owned());
    }
}

/// The keys a `.bbl` file defines.
///
/// A `.bbl` is what BibTeX or Biber wrote for the document on its last run,
/// and what LaTeX reads: `\\bibitem` entries from BibTeX, `\\entry{key}` from
/// Biber. It is evidence that a key prints today, never that the `.bib`
/// holds it, so it does not join the key set; the checker uses it only to
/// decide how to say that a key is missing from the `.bib` (#223).
#[must_use]
pub fn keys_in_bbl(bytes: &[u8]) -> BTreeSet<String> {
    // A `%` eats the rest of its line, the line ending and the indentation
    // of the next line, as TeX does. ACM's style writes every entry as
    // `\\bibitem[label]%` with the key on the line below.
    let mut text = Vec::with_capacity(bytes.len());
    let mut at = 0usize;
    while at < bytes.len() {
        if bytes[at] == b'%' && (at == 0 || bytes[at - 1] != b'\\') {
            while at < bytes.len() && bytes[at] != b'\n' {
                at += 1;
            }
            at += 1;
            while matches!(bytes.get(at), Some(b' ' | b'\t')) {
                at += 1;
            }
            continue;
        }
        text.push(bytes[at]);
        at += 1;
    }
    let bytes = text.as_slice();
    let mut found = Declared::default();
    collect_bibitems(bytes, &mut found);
    let keyword = b"\\entry{";
    let mut at = 0usize;
    while let Some(hit) = find(bytes, at, keyword) {
        let open = hit + keyword.len() - 1;
        let Some(close) = group_end(bytes, open) else {
            break;
        };
        insert_key(&bytes[open + 1..close], &mut found);
        at = close + 1;
    }
    found.inline_keys
}

/// Assembles the key set from what was declared and what could be read.
///
/// `read` is asked for each external resource by name. It returns the file's
/// bytes, or `None` when the host cannot supply them.
#[must_use]
pub fn assemble(
    declared: &Declared,
    mut read: impl FnMut(&str) -> Option<Vec<u8>>,
) -> Bibliography {
    if let Some(span) = declared.computed {
        return Bibliography::Unavailable(Unavailable::ComputedPath { span });
    }
    if declared.resources.is_empty() && declared.inline_keys.is_empty() {
        return Bibliography::Unavailable(Unavailable::NoneDeclared);
    }

    let mut keys = declared.inline_keys.clone();
    for resource in &declared.resources {
        let bytes = match declared.resource(resource, &mut read) {
            Some(Found::File(bytes)) => bytes,
            Some(Found::Block(block)) => block.bytes.clone(),
            None => {
                return Bibliography::Unavailable(Unavailable::Unreadable {
                    name: resource.name.clone(),
                });
            }
        };
        match scan_bib(&crate::review::view_bytes(
            &bytes,
            crate::RevisionView::Final,
        )) {
            Ok(found) => keys.extend(found),
            Err(detail) => {
                return Bibliography::Unavailable(Unavailable::UnparsableEntry {
                    name: resource.name.clone(),
                    detail,
                });
            }
        }
    }
    Bibliography::Complete(keys)
}

/// Keys declared by a `.bib` file.
///
/// An entry begins `@type{key,` or `@type(key,`. `@comment`, `@preamble` and
/// `@string` declare no citation key and are skipped.
#[must_use]
pub fn keys_in_bib(bytes: &[u8]) -> Option<BTreeSet<String>> {
    scan_bib(&crate::review::view_bytes(
        bytes,
        crate::RevisionView::Final,
    ))
    .ok()
}

fn scan_bib(bytes: &[u8]) -> Result<BTreeSet<String>, String> {
    Ok(scan_bib_entries(bytes)?
        .into_iter()
        .map(|(key, _)| key)
        .collect())
}

/// Citation commands a reader may look inside: `\cite` and the natbib and
/// biblatex families. `cite` covers every `\cite…` variant by prefix; the
/// rest carry the word later in their name, where a prefix cannot reach it.
const CITATION_COMMANDS: &[&str] = &[
    "cite",
    "Cite",
    "parencite",
    "Parencite",
    "textcite",
    "Textcite",
    "autocite",
    "Autocite",
    "footcite",
    "smartcite",
    "nocite",
];

/// The plain-LaTeX citation key under `offset`: a `\cite{a,b}` (or any of
/// [`CITATION_COMMANDS`], starred, with optional `[…]` arguments) whose
/// braces cover the offset, answered as the one key the cursor is on.
///
/// Plain `\cite` is the author's LaTeX, outside any ExactTeX construct, and
/// the checker never reports its keys. Navigation asks a different question
/// — "where is this defined?" — and the answer is the same either way. The
/// offset must fall in one of [`crate::scanner::readable_for`]'s regions,
/// same prose and same skips as every other reader, so a commented-out
/// citation stays silent here exactly as it does everywhere else. (The
/// command's shape is read from the bytes directly, because the scanner
/// splits a starred or bracketed `\citep*[…]{…}` across two regions.)
#[must_use]
pub fn latex_citation_key_at(bytes: &[u8], offset: usize) -> Option<String> {
    crate::scanner::readable_for(bytes, CITATION_COMMANDS)
        .into_iter()
        .find(|region| offset >= region.start() && offset < region.end())?;

    // The brace group covering the offset. Keys carry no braces of their
    // own, so the nearest brace to the left decides: a `}` means the offset
    // sits between groups, not inside one.
    let open = bytes[..offset]
        .iter()
        .rposition(|&b| b == b'{' || b == b'}')?;
    if bytes[open] != b'{' {
        return None;
    }
    let close = open + bytes[open..].iter().position(|&b| b == b'}')?;
    if offset >= close {
        return None;
    }

    // Walk left from the brace over what a citation may carry — up to two
    // `[…]` arguments and a star — to the command that owns the group.
    let mut cursor = open;
    for _ in 0..2 {
        if cursor > 0 && bytes[cursor - 1] == b']' {
            cursor = bytes[..cursor - 1].iter().rposition(|&b| b == b'[')?;
        }
    }
    if cursor > 0 && bytes[cursor - 1] == b'*' {
        cursor -= 1;
    }
    let name_end = cursor;
    while cursor > 0 && bytes[cursor - 1].is_ascii_alphabetic() {
        cursor -= 1;
    }
    if cursor == name_end || cursor == 0 || bytes[cursor - 1] != b'\\' {
        return None;
    }
    let name = &bytes[cursor..name_end];
    if !CITATION_COMMANDS
        .iter()
        .any(|command| name.starts_with(command.as_bytes()))
    {
        return None;
    }

    // The one key the cursor is on, out of a comma-separated list. A cursor
    // sitting exactly on a comma is on no key, and no key is the answer.
    let mut start = open + 1;
    let mut boundary = start;
    while boundary <= close {
        if boundary < close && bytes[boundary] != b',' {
            boundary += 1;
            continue;
        }
        if offset >= start && offset < boundary {
            let mut from = start;
            let mut to = boundary;
            while from < to && bytes[from].is_ascii_whitespace() {
                from += 1;
            }
            while to > from && bytes[to - 1].is_ascii_whitespace() {
                to -= 1;
            }
            if from == to {
                return None;
            }
            return Some(String::from_utf8_lossy(&bytes[from..to]).into_owned());
        }
        start = boundary + 1;
        boundary += 1;
    }
    None
}

/// The span of `key`'s own token in a `.bib` file, when the file declares it.
///
/// This is a citation's definition site: the one place a `@cite` can send
/// the editor. The scan is [`scan_bib`]'s — same entries, same skips — so a
/// key this finds is exactly a key the checker accepts.
#[must_use]
pub fn entry_span_in_bib(bytes: &[u8], key: &str) -> Option<Span> {
    scan_bib_entries(bytes)
        .ok()?
        .into_iter()
        .find(|(found, _)| found == key)
        .map(|(_, span)| span)
}

/// The named entry's fields, parsed: `title`, `author`, `doi`, … — names
/// lowercased, one level of braces stripped from values. This is the
/// document's side of a verification diff; the scan and balancing are
/// [`scan_bib_entries`]'s, so an entry it reads is exactly an entry the
/// checker accepts.
#[must_use]
pub fn entry_fields(bytes: &[u8], key: &str) -> Option<Vec<(String, String)>> {
    let span = entry_span_in_bib(bytes, key)?;
    // From just past the key to the entry's balanced close.
    let mut at = span.end();
    let mut depth = 1usize; // we are inside the entry's opener
    let mut fields = Vec::new();
    while at < bytes.len() && depth > 0 {
        match bytes[at] {
            b',' | b' ' | b'\t' | b'\n' | b'\r' => at += 1,
            b'}' | b')' => {
                depth -= 1;
                at += 1;
            }
            _ => {
                let name_start = at;
                while matches!(bytes.get(at), Some(b) if b.is_ascii_alphanumeric() || *b == b'-' || *b == b'_')
                {
                    at += 1;
                }
                if at == name_start {
                    at += 1;
                    continue;
                }
                let name = String::from_utf8_lossy(&bytes[name_start..at]).to_lowercase();
                at = skip_space(bytes, at);
                if bytes.get(at) != Some(&b'=') {
                    continue;
                }
                at = skip_space(bytes, at + 1);
                let value = match bytes.get(at) {
                    Some(b'{') => {
                        let start = at + 1;
                        let mut inner = 1usize;
                        at += 1;
                        while at < bytes.len() && inner > 0 {
                            match bytes[at] {
                                b'{' => inner += 1,
                                b'}' => inner -= 1,
                                _ => {}
                            }
                            at += 1;
                        }
                        String::from_utf8_lossy(&bytes[start..at.saturating_sub(1)]).into_owned()
                    }
                    Some(b'"') => {
                        let start = at + 1;
                        at += 1;
                        while at < bytes.len() && bytes[at] != b'"' {
                            at += 1;
                        }
                        let value = String::from_utf8_lossy(&bytes[start..at]).into_owned();
                        at += 1;
                        value
                    }
                    _ => {
                        let start = at;
                        while matches!(bytes.get(at), Some(b) if *b != b',' && *b != b'}' && *b != b')')
                        {
                            at += 1;
                        }
                        String::from_utf8_lossy(&bytes[start..at]).trim().to_owned()
                    }
                };
                fields.push((name, value.trim().to_owned()));
            }
        }
    }
    Some(fields)
}

fn scan_bib_entries(bytes: &[u8]) -> Result<Vec<(String, Span)>, String> {
    let mut keys = Vec::new();
    let mut at = 0usize;
    while at < bytes.len() {
        if bytes[at] != b'@' {
            at += 1;
            continue;
        }
        let type_start = at + 1;
        let mut cursor = type_start;
        while matches!(bytes.get(cursor), Some(b) if b.is_ascii_alphabetic()) {
            cursor += 1;
        }
        let entry_type = bytes[type_start..cursor].to_ascii_lowercase();
        cursor = skip_space(bytes, cursor);
        let opener = match bytes.get(cursor) {
            Some(b'{') => (b'{', b'}'),
            Some(b'(') => (b'(', b')'),
            _ => {
                at = type_start;
                continue;
            }
        };
        let entry_open = cursor;
        cursor += 1;
        // `@comment` is the one entry type BibTeX does not read. It skips to the
        // next `@` and resumes there, so an unbalanced brace inside a comment is
        // not an error, and an entry a writer commented out by wrapping it is
        // still a database entry. Measured against BibTeX 0.99e, both ways:
        // `@comment{a stray { brace}` is accepted, and a `@book` inside a
        // `@comment` still resolves when cited.
        if entry_type == b"comment" {
            at = cursor;
            continue;
        }
        let body_start = cursor;
        let close = entry_end(
            bytes,
            cursor,
            opener.0,
            opener.1,
            entry_open,
            entry_type == b"preamble",
        )?;
        let key_start = skip_space(bytes, cursor);
        let mut key_end = key_start;
        while matches!(bytes.get(key_end), Some(b) if !b.is_ascii_whitespace() && *b != b',' && *b != opener.1)
        {
            key_end += 1;
        }
        if !matches!(entry_type.as_slice(), b"preamble" | b"string") {
            validate_field_separators(bytes, body_start, close)?;
        }
        if !matches!(entry_type.as_slice(), b"preamble" | b"string")
            && key_end > key_start
            && let Ok(key) = std::str::from_utf8(&bytes[key_start..key_end])
        {
            #[allow(clippy::cast_possible_truncation)] // a .bib past 4GB is not a .bib
            keys.push((key.to_owned(), Span::new(key_start as u32, key_end as u32)));
        }
        at = close + 1;
    }
    Ok(keys)
}

/// Offsets are remembered and lines computed only on the error path. Each
/// `line_at` walks the file from its start, and computing one per opening
/// brace made reading a bibliography cost entries × braces × bytes — sixty
/// seconds on a 1.6 MB file with 2,313 entries (arXiv 2212.13773, corpus
/// E1), paid by every check of a document that merely declared it.
fn entry_end(
    bytes: &[u8],
    mut at: usize,
    open: u8,
    close: u8,
    entry_open: usize,
    mut value_position: bool,
) -> Result<usize, String> {
    let mut braces: Vec<usize> = Vec::new();
    let mut quote: Option<usize> = None;
    while let Some(&byte) = bytes.get(at) {
        if quote.is_some() && byte == b'"' && braces.is_empty() {
            quote = None;
        } else if quote.is_none() && value_position && byte == b'"' && braces.is_empty() {
            quote = Some(at);
            value_position = false;
        } else if byte == b'{' {
            braces.push(at);
        } else if byte == b'}' && !braces.is_empty() {
            braces.pop();
        } else if byte == close && braces.is_empty() && quote.is_none() {
            return Ok(at);
        } else if braces.is_empty() && quote.is_none() {
            if matches!(byte, b'=' | b'#') {
                value_position = true;
            } else if !byte.is_ascii_whitespace() {
                value_position = false;
            }
        }
        at += 1;
    }
    if let Some(offset) = quote {
        Err(format!(
            "a quoted value opened at line {} is never closed",
            line_at(bytes, offset)
        ))
    } else if let Some(offset) = braces.first() {
        Err(format!(
            "a value opened at line {} is never closed",
            line_at(bytes, *offset)
        ))
    } else {
        let delimiter = char::from(open);
        Err(format!(
            "an entry delimiter `{delimiter}` opened at line {} is never closed",
            line_at(bytes, entry_open)
        ))
    }
}

fn validate_field_separators(bytes: &[u8], start: usize, end: usize) -> Result<(), String> {
    let mut at = start;
    let mut braces = 0usize;
    let mut quoted = false;
    while at < end {
        match bytes[at] {
            b'"' if braces == 0 => quoted = !quoted,
            b'{' if !quoted => braces += 1,
            b'}' if !quoted => braces = braces.saturating_sub(1),
            _ => {}
        }
        if braces == 0
            && !quoted
            && matches!(bytes[at], b'}' | b'"' | b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z')
        {
            let mut next = at + 1;
            while next < end && bytes[next].is_ascii_whitespace() {
                next += 1;
            }
            let value_just_closed = matches!(bytes[at], b'}' | b'"');
            if (value_just_closed || next > at + 1)
                && bytes.get(next).is_some_and(u8::is_ascii_alphabetic)
            {
                let mut equals = next + 1;
                while equals < end
                    && (bytes[equals].is_ascii_alphanumeric() || bytes[equals] == b'_')
                {
                    equals += 1;
                }
                equals = skip_space(bytes, equals);
                if bytes.get(equals) == Some(&b'=') {
                    return Err(format!(
                        "two fields at line {} have no comma between them",
                        line_at(bytes, next)
                    ));
                }
            }
        }
        at += 1;
    }
    Ok(())
}

fn line_at(bytes: &[u8], at: usize) -> usize {
    let mut line = 1;
    for &byte in &bytes[..at.min(bytes.len())] {
        if byte == b'\n' {
            line += 1;
        }
    }
    line
}

fn find(haystack: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    if from >= haystack.len() {
        return None;
    }
    haystack[from..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|i| from + i)
}

fn trim(bytes: &[u8]) -> &[u8] {
    let start = bytes.iter().position(|b| !b.is_ascii_whitespace());
    match start {
        None => &[],
        Some(start) => {
            let end = bytes
                .iter()
                .rposition(|b| !b.is_ascii_whitespace())
                .unwrap_or(start);
            &bytes[start..=end]
        }
    }
}

fn skip_space(bytes: &[u8], mut at: usize) -> usize {
    while matches!(bytes.get(at), Some(b) if b.is_ascii_whitespace()) {
        at += 1;
    }
    at
}

/// Convenience for a host that has the files in memory.
#[must_use]
pub fn assemble_from(declared: &Declared, files: &BTreeMap<String, Vec<u8>>) -> Bibliography {
    assemble(declared, |name| files.get(name).cloned())
}

/// Every `@cite` whose key the bibliography does not contain.
///
/// Yields nothing under [`Bibliography::Unavailable`]. That is the whole point
/// of the distinction: a bibliography that could not be read says nothing about
/// which keys exist, and reporting its citations as absent would blame the
/// author for the reader's failure.
pub fn missing_citations<'a>(
    table: &'a SymbolTable,
    bibliography: &'a Bibliography,
) -> impl Iterator<Item = (&'a str, &'a Reference)> {
    table
        .citations()
        .filter(move |(key, _)| bibliography.is_missing(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bib_is_read_through_the_final_view_of_its_revisions() {
        let bib = b"@article{kept, title = {K}}\n\
            @add(change:a) {@misc{proposed, title = {P}}}\n\
            @del(change:b) {@misc{doomed, title = {D}}}\n\
            @sub(change:c) {@misc{before, title = {B}} -> @misc{after, title = {A}}}\n";
        let keys = keys_in_bib(bib).expect("a bibliography with proposals is still readable");
        for key in ["kept", "proposed", "after"] {
            assert!(
                keys.contains(key),
                "{key} should be declared in the final view"
            );
        }
        for key in ["doomed", "before"] {
            assert!(
                !keys.contains(key),
                "{key} belongs to the original view only"
            );
        }
    }

    fn declared(text: &str) -> Declared {
        let mut sources = Sources::new();
        let id = sources.add("main.xtex", text.as_bytes().to_vec());
        declared_in(&sources, id)
    }

    /// A bibliography the document writes itself with `filecontents`, as
    /// Springer's templates ship it, is read and checked.
    #[test]
    fn a_bibliography_written_by_filecontents_is_read() {
        let text = "\\begin{filecontents}[overwrite]{refs.bib}\n@article{alpha,\n  title = {A}\n}\n\\end{filecontents}\n\\documentclass{article}\n\\begin{document}\n\\bibliography{refs}\n\\end{document}\n";
        let d = declared(text);
        let block = d.embedded.get("refs.bib").expect("the block is recorded");
        assert!(block.overwrite);
        assert_eq!(
            &text[block.body.start()..block.body.end()],
            "@article{alpha,\n  title = {A}\n}\n"
        );
        let bib = assemble(&d, |_| None);
        assert_eq!(
            bib.keys().map(|k| k.iter().cloned().collect::<Vec<_>>()),
            Some(vec!["alpha".to_owned()])
        );
        assert!(bib.is_missing("beta"));
        // [overwrite]: the block is what BibTeX reads, even over a file.
        let over = assemble(&d, |_| Some(b"@article{stale,}".to_vec()));
        assert!(!over.is_missing("alpha") && over.is_missing("stale"));
    }

    /// Without `[overwrite]`, TeX leaves an existing file alone, so the file
    /// is what BibTeX reads; with no file, the block writes it.
    #[test]
    fn without_overwrite_an_existing_file_wins_over_the_block() {
        let text = "\\begin{filecontents*}{refs.bib}\n@article{block,}\n\\end{filecontents*}\n\\bibliography{refs}\n";
        let d = declared(text);
        assert!(!d.embedded["refs.bib"].overwrite);
        let with_file = assemble(&d, |_| Some(b"@article{file,}".to_vec()));
        assert!(!with_file.is_missing("file") && with_file.is_missing("block"));
        let without = assemble(&d, |_| None);
        assert!(!without.is_missing("block"));
    }

    /// A `filecontents` inside a comment writes nothing.
    #[test]
    fn a_commented_filecontents_is_not_a_bibliography() {
        let d = declared(
            "% \\begin{filecontents}{refs.bib}\n% @article{x,}\n% \\end{filecontents}\n\\bibliography{refs}\n",
        );
        assert!(d.embedded.is_empty());
        assert!(matches!(
            assemble(&d, |_| None),
            Bibliography::Unavailable(Unavailable::Unreadable { .. })
        ));
    }

    #[test]
    fn an_external_bibliography_is_found_and_given_its_extension() {
        let d = declared("\\bibliography{refs}");
        assert_eq!(d.resources.len(), 1);
        assert_eq!(d.resources[0].name, "refs.bib");
    }

    #[test]
    fn several_resources_may_share_one_declaration() {
        let d = declared("\\bibliography{refs, extra.bib}");
        let names: Vec<_> = d.resources.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["refs.bib", "extra.bib"]);
    }

    #[test]
    fn addbibresource_is_not_comma_separated() {
        // biblatex takes one resource per call, so a comma is part of the name
        // rather than a separator.
        let d = declared("\\addbibresource{my,file.bib}");
        assert_eq!(d.resources.len(), 1);
        assert_eq!(d.resources[0].name, "my,file.bib");
    }

    #[test]
    fn entries_inside_the_document_are_found() {
        // 14 of 224 measured files hold their bibliography this way, with 501
        // entries between them.
        let d = declared(
            "\\begin{thebibliography}{9}\n\
             \\bibitem{funsearch} B. Romera-Paredes et al.\n\
             \\bibitem{alphaevolve} A. Novikov et al.\n\
             \\end{thebibliography}",
        );
        assert_eq!(
            d.inline_keys.iter().map(String::as_str).collect::<Vec<_>>(),
            ["alphaevolve", "funsearch"]
        );
    }

    #[test]
    fn a_bibitem_with_a_label_is_found_too() {
        // 18 of the 501 measured entries use this form. Handling only the
        // common one loses their keys silently.
        let d = declared("\\bibitem[Knuth 1984]{knuth1984} D. Knuth.");
        assert_eq!(
            d.inline_keys.iter().map(String::as_str).collect::<Vec<_>>(),
            ["knuth1984"]
        );
    }

    #[test]
    fn a_bibitem_with_a_space_before_its_key_is_found() {
        // arXiv 1803.01490 writes its entries this way; TeX skips the space.
        let d = declared("\\bibitem {Forster} T. Forster.\n\\bibitem [F 48] {forster48} T.");
        assert_eq!(
            d.inline_keys.iter().map(String::as_str).collect::<Vec<_>>(),
            ["Forster", "forster48"]
        );
    }

    #[test]
    fn a_harvarditem_declares_its_third_argument() {
        // arXiv 1510.03966, both shapes: with and without the abbreviated
        // citation, the authors nested in braces and broken across a line.
        let d = declared(
            "\\begin{thebibliography}{xx}\n\
             \\harvarditem{Bar-Lev}{1987}{Lev:1987}\nBar-Lev, S.\n\
             \\harvarditem[{Bar-Lev} et~al.]{{Bar-Lev}, {Bshouty} \\harvardand\\\n  {Enis}}{1991}{Lev:1991}\n\
             \\end{thebibliography}",
        );
        assert_eq!(
            d.inline_keys.iter().map(String::as_str).collect::<Vec<_>>(),
            ["Lev:1987", "Lev:1991"]
        );
    }

    #[test]
    fn a_bbl_gives_its_keys_in_both_dialects() {
        // BibTeX with natbib (arXiv 2101.00027), revtex's nested label
        // (arXiv 1806.03841), ACM's key on the next line (arXiv 2301.00152)
        // and Biber.
        let bbl = b"\\bibitem[{Presser(2020)}]{bibliotik}\nPresser.\n\
                    \\bibitem [{\\citenamefont {Georges}\\ and\\ \\citenamefont\n  {Kotliar}(1992)}]{Georges1992}%\n\
                    \\bibitem[Erkan and Radev(2004)]%\n        {LexRank}\n\
                    \\entry{knuth1984}{book}{}\n";
        let keys = keys_in_bbl(bbl);
        assert_eq!(
            keys.iter().map(String::as_str).collect::<Vec<_>>(),
            ["Georges1992", "LexRank", "bibliotik", "knuth1984"]
        );
    }

    #[test]
    fn a_declaration_inside_a_comment_declares_nothing() {
        let d = declared("% \\bibliography{never}\n\\bibliography{real}");
        let names: Vec<_> = d.resources.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["real.bib"]);
    }

    #[test]
    fn the_word_inside_verb_declares_nothing() {
        // 10 occurrences in the measured corpus are `\verb+\bibitem+` written
        // in prose about BibTeX, in 4 files that declare no bibliography. The
        // exclusion rule is what keeps those files silent.
        let d = declared("Always use \\verb+\\bibitem+ and \\verb|\\bibliography{x}| here.");
        assert!(d.inline_keys.is_empty());
        assert_eq!(d.resources, [] as [crate::bibliography::Resource; 0]);
    }

    #[test]
    fn a_computed_path_makes_the_whole_document_unavailable() {
        let d = declared("\\bibliography{\\myrefs}");
        assert!(d.computed.is_some());
        let bib = assemble(&d, |_| Some(b"@article{x,}".to_vec()));
        assert!(matches!(
            bib,
            Bibliography::Unavailable(Unavailable::ComputedPath { .. })
        ));
    }

    #[test]
    fn an_unreadable_resource_never_yields_a_partial_key_set() {
        // The rule that matters: a partial set produces false missing-key
        // errors, and an author who is wrongly accused stops trusting the real
        // ones.
        let d = declared("\\bibliography{present, absent}");
        let bib = assemble(&d, |name| {
            (name == "present.bib").then(|| b"@article{here,}".to_vec())
        });
        assert!(matches!(
            bib,
            Bibliography::Unavailable(Unavailable::Unreadable { .. })
        ));
        assert!(!bib.is_missing("anything"), "nothing may be called missing");
    }

    #[test]
    fn a_document_with_no_bibliography_is_unavailable_not_empty() {
        let d = declared("no bibliography here");
        let bib = assemble(&d, |_| None);
        assert_eq!(bib, Bibliography::Unavailable(Unavailable::NoneDeclared));
        assert!(!bib.is_missing("knuth1984"));
    }

    #[test]
    fn an_invented_key_is_missing_when_the_bibliography_is_complete() {
        let d = declared("\\bibliography{refs}");
        let bib = assemble(&d, |_| {
            Some(b"@article{knuth1984, title = {Literate Programming}}".to_vec())
        });
        assert!(!bib.is_missing("knuth1984"));
        assert!(bib.is_missing("smith2019"));
    }

    #[test]
    fn inline_entries_alone_are_enough_to_be_complete() {
        let d = declared("\\bibitem{funsearch} text");
        let bib = assemble(&d, |_| None);
        assert!(!bib.is_missing("funsearch"));
        assert!(bib.is_missing("invented"));
    }

    #[test]
    fn bib_metadata_entries_declare_no_citation_key() {
        let keys = keys_in_bib(
            b"@string{acm = {ACM}}\n@comment{ignore me}\n@preamble{\"x\"}\n@article{real, title={T}}",
        )
        .unwrap();
        assert_eq!(
            keys.iter().map(String::as_str).collect::<Vec<_>>(),
            ["real"]
        );
    }

    #[test]
    fn reading_a_large_bibliography_is_linear_in_its_size() {
        use std::fmt::Write as _;
        // The E1 reproducer: 2,313 entries and 1.6 MB took sixty seconds
        // because a line number was computed per opening brace. Five
        // thousand entries of a realistic size must read in a small
        // fraction of that; the bound is loose enough for a slow runner and
        // tight enough that the quadratic version cannot pass it.
        let abstract_text =
            "This is a filler sentence that makes the entry about as long as a real one. "
                .repeat(7);
        let mut bib = String::new();
        for i in 0..5_000 {
            let _ = write!(
                bib,
                "@article{{k{i},\n  author = {{Author {i}}},\n  title = {{Title {{{i}}}}},\n  journal = {{J}},\n  year = {{2020}},\n  abstract = {{{abstract_text}}}\n}}\n\n"
            );
        }
        assert!(bib.len() > 3_000_000, "{}", bib.len());
        let started = std::time::Instant::now();
        let keys = keys_in_bib(bib.as_bytes()).expect("a valid bibliography");
        let elapsed = started.elapsed();
        assert_eq!(keys.len(), 5_000);
        assert!(
            elapsed < std::time::Duration::from_secs(2),
            "reading 5,000 entries took {elapsed:?}"
        );
    }

    #[test]
    fn a_bib_entry_may_use_parentheses() {
        let keys = keys_in_bib(b"@article(paren_style, title = {T})").unwrap();
        assert!(keys.contains("paren_style"));
    }

    #[test]
    fn validation_matches_bibtex_on_the_experiment_corpus() {
        let rejected = [
            include_bytes!(
                "../../../tests/experiments/bib-validator/corpus/bad-01-unclosed-field.bib"
            )
            .as_slice(),
            include_bytes!(
                "../../../tests/experiments/bib-validator/corpus/bad-02-unclosed-entry.bib"
            )
            .as_slice(),
            include_bytes!(
                "../../../tests/experiments/bib-validator/corpus/bad-03-missing-comma.bib"
            )
            .as_slice(),
            include_bytes!(
                "../../../tests/experiments/bib-validator/corpus/bad-04-unclosed-quote.bib"
            )
            .as_slice(),
            include_bytes!(
                "../../../tests/experiments/bib-validator/corpus/bad-08-preamble-unbalanced.bib"
            )
            .as_slice(),
            include_bytes!(
                "../../../tests/experiments/bib-validator/corpus/bad-09-string-unbalanced.bib"
            )
            .as_slice(),
            b"@article{k, title={A}year={2020}}",
        ];
        for bytes in rejected {
            assert!(keys_in_bib(bytes).is_none());
        }

        let accepted = [
            include_bytes!("../../../tests/experiments/bib-validator/corpus/bad-05-no-key.bib")
                .as_slice(),
            include_bytes!(
                "../../../tests/experiments/bib-validator/corpus/bad-06-stray-brace.bib"
            )
            .as_slice(),
            include_bytes!(
                "../../../tests/experiments/bib-validator/corpus/bad-07-undefined-string.bib"
            )
            .as_slice(),
            include_bytes!("../../../tests/experiments/bib-validator/corpus/ok-01-plain.bib")
                .as_slice(),
            include_bytes!("../../../tests/experiments/bib-validator/corpus/ok-02-quotes.bib")
                .as_slice(),
            include_bytes!("../../../tests/experiments/bib-validator/corpus/ok-03-strings.bib")
                .as_slice(),
            include_bytes!(
                "../../../tests/experiments/bib-validator/corpus/ok-04-preamble-hash.bib"
            )
            .as_slice(),
            include_bytes!(
                "../../../tests/experiments/bib-validator/corpus/ok-05-comment-and-junk.bib"
            )
            .as_slice(),
            include_bytes!(
                "../../../tests/experiments/bib-validator/corpus/ok-06-nested-braces.bib"
            )
            .as_slice(),
            include_bytes!("../../../tests/experiments/bib-validator/corpus/ok-07-concat.bib")
                .as_slice(),
            include_bytes!(
                "../../../tests/experiments/bib-validator/corpus/ok-08-comment-unbalanced.bib"
            )
            .as_slice(),
            include_bytes!(
                "../../../tests/experiments/bib-validator/corpus/ok-09-comment-wraps-an-entry.bib"
            )
            .as_slice(),
            b"@comment{\" is ordinary comment text}\n@book{k, title={T}}",
            b"@article{k\"x, title={T}, year=2020}",
        ];
        for bytes in accepted {
            assert!(keys_in_bib(bytes).is_some());
        }
    }

    #[test]
    fn a_comment_is_skipped_to_the_next_at_sign_the_way_bibtex_skips_it() {
        // Both halves were settled by running the files through BibTeX 0.99e.
        // It accepts an unbalanced brace inside `@comment`, because it never
        // reads the body; and an entry a writer commented out by wrapping it
        // still resolves when cited, because the skip stops at the next `@`.
        // Validating the body would reject the first and lose the key in the
        // second, and losing a key turns a correct `@cite` into `XT1005`.
        let unbalanced = include_bytes!(
            "../../../tests/experiments/bib-validator/corpus/ok-08-comment-unbalanced.bib"
        );
        assert_eq!(
            keys_in_bib(unbalanced),
            Some(BTreeSet::from(["k1".to_owned()]))
        );

        let wrapped = include_bytes!(
            "../../../tests/experiments/bib-validator/corpus/ok-09-comment-wraps-an-entry.bib"
        );
        assert_eq!(
            keys_in_bib(wrapped),
            Some(BTreeSet::from([
                "commented_out".to_owned(),
                "k1".to_owned()
            ]))
        );
    }

    #[test]
    fn an_invalid_file_makes_the_whole_bibliography_unavailable() {
        let d = declared("\\bibliography{refs}");
        let bibliography = assemble(&d, |_| Some(b"@book{k,\n title = {never closed\n".to_vec()));
        assert_eq!(
            bibliography,
            Bibliography::Unavailable(Unavailable::UnparsableEntry {
                name: "refs.bib".to_owned(),
                detail: "a value opened at line 2 is never closed".to_owned(),
            })
        );
        assert!(!bibliography.is_missing("anything"));

        let mut sources = Sources::new();
        let id = sources.add("main.xtex", b"@cite(anything)".to_vec());
        let document = crate::parse(&sources, id);
        let mut table = SymbolTable::new();
        table.merge(&sources, &document);
        assert!(
            crate::check::check(&table, &bibliography)
                .iter()
                .all(|diagnostic| diagnostic.code != "XT1005")
        );
    }
    /// The three outcomes issue #12 requires, driven through the real pipeline:
    /// parse, build the symbol table, assemble the bibliography, compare.
    fn cited(document: &str, files: &[(&str, &str)]) -> Vec<String> {
        let mut sources = Sources::new();
        let id = sources.add("main.xtex", document.as_bytes().to_vec());
        let parsed = crate::parse(&sources, id);

        let mut table = SymbolTable::new();
        table.merge(&sources, &parsed);

        let found: BTreeMap<String, Vec<u8>> = files
            .iter()
            .map(|(n, t)| ((*n).to_owned(), t.as_bytes().to_vec()))
            .collect();
        let bibliography = assemble_from(&declared_in(&sources, id), &found);

        missing_citations(&table, &bibliography)
            .map(|(key, _)| key.to_owned())
            .collect()
    }

    #[test]
    fn a_key_the_bibliography_holds_passes() {
        let missing = cited(
            "\\bibliography{refs} @cite(knuth1984)",
            &[("refs.bib", "@book{knuth1984, title = {The TeXbook}}")],
        );
        assert!(missing.is_empty(), "found {missing:?}");
    }

    #[test]
    fn a_key_absent_from_a_complete_bibliography_fails() {
        let missing = cited(
            "\\bibliography{refs} @cite(invented2026)",
            &[("refs.bib", "@book{knuth1984, title = {The TeXbook}}")],
        );
        assert_eq!(missing, ["invented2026"]);
    }

    #[test]
    fn a_bibliography_that_could_not_be_read_reports_nothing() {
        // The same invented key. The only difference is that the `.bib` is not
        // there, and that difference must silence the diagnostic.
        let missing = cited("\\bibliography{refs} @cite(invented2026)", &[]);
        assert!(
            missing.is_empty(),
            "an unread bibliography was turned into a missing key: {missing:?}"
        );
    }

    #[test]
    fn a_plain_latex_citation_is_never_reported() {
        // `\\cite` is the author's LaTeX, outside any ExactTeX construct. Only
        // `@cite` carries the guarantee, so only `@cite` is checked.
        let missing = cited(
            "\\bibliography{refs} \\cite{invented2026}",
            &[("refs.bib", "@book{knuth1984}")],
        );
        assert_eq!(missing, [] as [String; 0]);
    }
}

//! Hard diagnostics substantiated by explicit ExactTeX constructs.

use crate::bibliography::{Bibliography, missing_citations};
use crate::blocks::{BlockError, BlockKind, Value, parse_block};
use crate::document::{Document, Node};
use crate::scanner::EntryToken;
use crate::source::{SourceId, Sources, Span};
use crate::symbols::{EntityClass, SymbolError, SymbolTable};
use std::collections::BTreeMap;

/// A location used to explain a diagnostic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Related {
    /// Source holding the bytes.
    pub source: SourceId,
    /// Bytes being referred to.
    pub span: Span,
    /// One sentence without a trailing period.
    pub message: String,
}

/// One checker finding, independent of its human or JSON rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// Stable checker code.
    pub code: &'static str,
    /// Entity involved in the finding.
    pub entity: EntityClass,
    /// Identifier or citation key, when there is one.
    pub name: Option<String>,
    /// Source holding the primary span.
    pub source: SourceId,
    /// Primary bytes at fault.
    pub span: Span,
    /// One sentence without a trailing period.
    pub message: String,
    /// Locations that explain the primary finding.
    pub related: Vec<Related>,
    /// Whether the finding can change the process exit code.
    pub severity: Severity,
    /// Which side of the source boundary the finding belongs to.
    pub blame: Blame,
}

/// How strongly a diagnostic is substantiated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// A substantiated failure in an explicit ExactTeX construct.
    Error,
    /// A condition worth reporting that does not change the exit code.
    Advisory,
}

impl Severity {
    /// The stable spelling used by both renderers.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Advisory => "advisory",
        }
    }
}

/// The side of the source boundary responsible for a diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blame {
    /// An explicit ExactTeX construct.
    XtexConstruct,
    /// The available evidence does not establish a side.
    Unresolved,
}

impl Blame {
    /// The stable spelling used by both renderers.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::XtexConstruct => "xtex-construct",
            Self::Unresolved => "unresolved",
        }
    }
}

/// Runs the checks whose evidence is already assembled for one document root.
#[must_use]
pub fn check(table: &SymbolTable, bibliography: &Bibliography) -> Vec<Diagnostic> {
    check_with_labels(
        table,
        bibliography,
        &crate::labels::Inventory::Complete(BTreeMap::new()),
    )
}

/// Checks with the author's own `\\label` commands available to resolve `@ref`.
///
/// Without them, referencing a figure the author has not annotated yet is a
/// hard error on a document LaTeX resolves without complaint, and annotating a
/// document one figure at a time — the whole on-ramp — does not work.
#[must_use]
pub fn check_with_labels(
    table: &SymbolTable,
    bibliography: &Bibliography,
    labels: &crate::labels::Inventory,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for error in table.errors() {
        match error {
            SymbolError::Duplicate {
                name,
                first,
                first_source,
                second,
                second_source,
            } => {
                let Some(declaration) = table.declaration(name) else {
                    continue;
                };
                diagnostics.push(Diagnostic {
                    code: "XT1001",
                    entity: declaration.class,
                    name: Some(name.clone()),
                    source: *second_source,
                    span: *second,
                    message: format!("identifier `{name}` is already declared"),
                    related: vec![Related {
                        source: *first_source,
                        span: *first,
                        message: "first declared here".to_owned(),
                    }],
                    severity: Severity::Error,
                    blame: Blame::XtexConstruct,
                });
            }
            SymbolError::Malformed { source, construct } => diagnostics.push(Diagnostic {
                code: "XT1002",
                entity: EntityClass::UnknownOpen,
                name: None,
                source: *source,
                span: *construct,
                message: "identifier is empty or contains unsupported bytes — one starts with a letter and continues with letters, digits, `_`, `:`, `.` or `-`".to_owned(),
                related: Vec::new(),
                severity: Severity::Error,
                blame: Blame::XtexConstruct,
            }),
        }
    }
    label_collision_diagnostics(table, labels, &mut diagnostics);
    unresolved_reference_diagnostics(table, labels, &mut diagnostics);
    unchecked_reference_diagnostics(table, labels, &mut diagnostics);
    // A prefix that disagrees with the class changes nothing on the page:
    // advisory since #267. The word before the reference prints, and stays
    // the error below.
    for (name, reference, demand, declaration) in table.inconsistent_references() {
        diagnostics.push(Diagnostic {
            code: "XT2007",
            entity: demand,
            name: Some(name.to_owned()),
            source: reference.payload.source,
            span: reference.payload.span,
            message: format!(
                "reference `{name}` requires {}, but its target is {}",
                demand.name(),
                declaration.class.name()
            ),
            related: vec![Related {
                source: declaration.payload.source,
                span: declaration.payload.span,
                message: format!("{} declared here", declaration.class.name()),
            }],
            severity: Severity::Advisory,
            blame: Blame::XtexConstruct,
        });
    }
    for (name, reference, prose, declaration) in table.prose_mismatches() {
        diagnostics.push(Diagnostic {
            code: "XT1020",
            entity: prose.class,
            name: Some(name.to_owned()),
            source: reference.payload.source,
            span: prose.span,
            message: format!(
                "prose says `{}` but `{name}` is {} {}",
                prose.word,
                article(declaration.class.name()),
                declaration.class.name()
            ),
            related: vec![Related {
                source: declaration.payload.source,
                span: declaration.payload.span,
                message: format!("{} declared here", declaration.class.name()),
            }],
            severity: Severity::Error,
            blame: Blame::XtexConstruct,
        });
    }
    missing_citation_diagnostics(table, bibliography, &mut diagnostics);
    diagnostics
}

/// `a` or `an`, for a class name in a sentence.
const fn article(word: &str) -> &'static str {
    if matches!(
        word.as_bytes().first(),
        Some(b'a' | b'e' | b'i' | b'o' | b'u')
    ) {
        "an"
    } else {
        "a"
    }
}

/// Checks typed blocks in every source belonging to one document root.
///
/// `resolves` receives literal paths and the source that wrote them. A false
/// result is evidence for XT1006; computed paths never reach this callback.
pub fn check_documents(
    sources: &Sources,
    documents: &[Document],
    table: &SymbolTable,
    mut resolves: impl FnMut(SourceId, &str) -> bool,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for document in documents {
        construct_shaped_text_diagnostics(sources, document.source(), &mut diagnostics);
        unread_construct_diagnostics(sources, documents, document.source(), &mut diagnostics);
        document.walk(|node| {
            let (source, span, kind, malformed) = match node {
                Node::Construct {
                    source, span, kind, ..
                } => (*source, *span, *kind, false),
                Node::Malformed { source, span, kind } => (*source, *span, *kind, true),
                Node::Opaque { .. } => return,
            };
            let Some(block_kind) = block_kind(kind) else {
                // An explicit inline construct that never closed: the scanner
                // reported it at its entry token, and the grammar makes that a
                // hard error (grammar.md §inline). Dropping it here was the
                // hole that let `@id(x` fail only at its references.
                if malformed && let Some(entry) = inline_entry(sources, source, span, kind) {
                    // The half-written payload often names the thing the
                    // writer was reaching for; when that name is declared,
                    // point at the declaration so nobody has to hunt it.
                    let related = half_written_target(sources, source, span, kind, table)
                        .map(|(candidate, declaration)| {
                            vec![Related {
                                source: declaration.payload.source,
                                span: declaration.payload.span,
                                message: format!("`{candidate}` is declared here"),
                            }]
                        })
                        .unwrap_or_default();
                    diagnostics.push(Diagnostic {
                        code: "XT1014",
                        entity: EntityClass::UnknownOpen,
                        name: None,
                        source,
                        span,
                        message: format!(
                            "`{entry}` never closes before the end of its line — expected `)`"
                        ),
                        related,
                        severity: Severity::Error,
                        blame: Blame::XtexConstruct,
                    });
                } else if malformed
                    && matches!(
                        kind,
                        EntryToken::Add | EntryToken::Del | EntryToken::Sub | EntryToken::Note
                    )
                {
                    // A revision construct that closed its `(` and never
                    // opened a body. `xtex build` already refuses this, in
                    // the CLI, by walking the nodes itself; the checker
                    // walked past it, so an author met it at build time and
                    // an editor never met it at all. A substitution with a
                    // body is malformed for one other reason: the number of
                    // `->` at the top level of the body is not one, and
                    // "has no body" sent its author looking for a missing
                    // brace (issue #173).
                    let arrows = (kind == EntryToken::Sub)
                        .then(|| sources.get(source).map(crate::source::Source::bytes))
                        .flatten()
                        .and_then(|bytes| {
                            let body = &bytes[span.start()..span.end()];
                            let open = span.start() + body.iter().position(|byte| *byte == b'{')?;
                            // A body that never closes runs to the end of
                            // the file; only one the scanner closed is
                            // malformed for its arrows.
                            (crate::scanner::balanced_end(bytes, open) == Some(span.end())).then(|| {
                                crate::scanner::substitution_arrows(bytes, open + 1, span.end() - 1)
                            })
                        });
                    let message = match arrows {
                        Some(0) => "`@sub` has no `->` between its halves — write `{old -> new}`".to_owned(),
                        Some(n) => format!(
                            "`@sub` carries {n} `->` at the top level of its body, and exactly one separates the halves; an arrow inside braces, a command's argument or math is content"
                        ),
                        None => format!("`{}` has no body — expected `{{`", kind.name()),
                    };
                    diagnostics.push(Diagnostic {
                        code: "XT1021",
                        entity: EntityClass::UnknownOpen,
                        name: None,
                        source,
                        span,
                        message,
                        related: Vec::new(),
                        severity: Severity::Error,
                        blame: Blame::XtexConstruct,
                    });
                }
                return;
            };
            let Some(bytes) = sources.get(source).map(crate::source::Source::bytes) else {
                return;
            };
            let start = span.start();
            let entry = start
                + match block_kind {
                    BlockKind::Figure => b"\\figure(".len(),
                    BlockKind::Table => b"\\table(".len(),
                };
            match parse_block(bytes, block_kind, start, entry) {
                Ok(block) if !malformed => check_block(
                    sources,
                    source,
                    bytes,
                    &block,
                    &mut resolves,
                    &mut diagnostics,
                ),
                Err(error) => diagnostics.push(block_error(source, block_kind, error, bytes)),
                Ok(_) => {}
            }
        });
    }
    diagnostics
}

/// XT1001 for an `@id` whose identifier a source `\\label` also declares.
///
/// Grammar §4: such a collision is a hard error blamed on the `@id`; the
/// `\\label` is never itself the error. Only a complete inventory is
/// evidence, as for every other use of it (#227).
fn label_collision_diagnostics(
    table: &SymbolTable,
    labels: &crate::labels::Inventory,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if !matches!(labels, crate::labels::Inventory::Complete(_)) {
        return;
    }
    for (name, declaration) in table.declarations() {
        if labels.contains(name) {
            diagnostics.push(Diagnostic {
                code: "XT1001",
                entity: declaration.class,
                name: Some(name.to_owned()),
                source: declaration.payload.source,
                span: declaration.payload.span,
                message: format!(
                    "identifier `{name}` is already declared by a `\\label{{{name}}}` in the source"
                ),
                related: Vec::new(),
                severity: Severity::Error,
                blame: Blame::XtexConstruct,
            });
        }
    }
}

/// XT1003 with its fix site: the reference is where the failure shows; a
/// near-miss declaration is usually where the fix belongs. Say both.
fn unresolved_reference_diagnostics(
    table: &SymbolTable,
    labels: &crate::labels::Inventory,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for (name, reference) in table.unresolved_against(labels) {
        // The reference is where the failure SHOWS; a near-miss declaration
        // is usually where the fix BELONGS. Say both.
        let suggestion = nearest(name, table.declared());
        let related = suggestion
            .and_then(|candidate| table.declaration(candidate).map(|d| (candidate, d)))
            .map(|(candidate, declaration)| {
                vec![Related {
                    source: declaration.payload.source,
                    span: declaration.payload.span,
                    message: format!("`{candidate}` is declared here"),
                }]
            })
            .unwrap_or_default();
        diagnostics.push(Diagnostic {
            code: "XT1003",
            entity: table.demand_of(name),
            name: Some(name.to_owned()),
            source: reference.payload.source,
            span: reference.payload.span,
            message: match suggestion {
                Some(candidate) => {
                    format!("identifier `{name}` is not declared — did you mean `{candidate}`?")
                }
                None => format!("identifier `{name}` is not declared"),
            },
            related,
            severity: Severity::Error,
            blame: Blame::XtexConstruct,
        });
    }
}

/// XT2009 for each `@ref` whose name no `@id` declares, when the label
/// inventory is unavailable (#323).
///
/// Such a name may be declared by a `\\label` the inventory could not read,
/// so it is called neither absent nor present. The reference asked for a
/// check, and the author is told it did not run and why.
fn unchecked_reference_diagnostics(
    table: &SymbolTable,
    labels: &crate::labels::Inventory,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let crate::labels::Inventory::Unavailable(reason) = labels else {
        return;
    };
    let because = match reason {
        crate::labels::Unavailable::Quarantined => {
            "recognition stops before the end of a file (advisory XT2008), and no `\\label` after that point is in the inventory"
        }
        crate::labels::Unavailable::UnreadableLabelOption => {
            "the `label` option of a listing could not be read"
        }
        crate::labels::Unavailable::UnreadableEdge => {
            "a file named by `\\input` or `\\include` could not be opened, or its name is computed"
        }
    };
    // The references unresolved against an inventory that holds no label are
    // exactly those no `@id` declares.
    let empty = crate::labels::Inventory::Complete(BTreeMap::new());
    for (name, reference) in table.unresolved_against(&empty) {
        diagnostics.push(Diagnostic {
            code: "XT2009",
            entity: table.demand_of(name),
            name: Some(name.to_owned()),
            source: reference.payload.source,
            span: reference.payload.span,
            message: format!(
                "identifier `{name}` is declared by no `@id`, and the check cannot tell whether a `\\label` declares it: {because}"
            ),
            related: Vec::new(),
            severity: Severity::Advisory,
            blame: Blame::Unresolved,
        });
    }
}

/// XT1005, suggesting the nearest key a complete bibliography holds.
fn missing_citation_diagnostics(
    table: &SymbolTable,
    bibliography: &Bibliography,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for (key, reference) in missing_citations(table, bibliography) {
        let suggestion = match bibliography {
            Bibliography::Complete(keys) => nearest(key, keys.iter().map(String::as_str)),
            Bibliography::Unavailable(_) => None,
        };
        diagnostics.push(Diagnostic {
            code: "XT1005",
            entity: EntityClass::Citation,
            name: Some(key.to_owned()),
            source: reference.payload.source,
            span: reference.payload.span,
            message: match suggestion {
                Some(candidate) => format!(
                    "citation key `{key}` is not in the bibliography — did you mean `{candidate}`?"
                ),
                None => format!("citation key `{key}` is not in the bibliography"),
            },
            related: Vec::new(),
            severity: Severity::Error,
            blame: Blame::XtexConstruct,
        });
    }
}

/// Closest candidate within an edit budget: 1 for short names, 2 otherwise.
/// `None` when nothing is close — a wrong suggestion is worse than silence.
fn nearest<'a>(name: &str, candidates: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let budget = if name.chars().count() <= 4 { 1 } else { 2 };
    let mut best: Option<(&'a str, usize)> = None;
    for candidate in candidates {
        let distance = levenshtein(name, candidate);
        // Also strictly less than either length: replacing a whole short
        // name is not a suggestion, it is noise.
        let floor = name.chars().count().min(candidate.chars().count());
        if distance > 0
            && distance <= budget
            && distance < floor
            && best.is_none_or(|(_, b)| distance < b)
        {
            best = Some((candidate, distance));
        }
    }
    best.map(|(candidate, _)| candidate)
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut previous = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = if ca == cb { previous } else { previous + 1 };
            previous = row[j + 1];
            row[j + 1] = cost.min(row[j] + 1).min(previous + 1);
        }
    }
    row[b.len()]
}

/// The identifier a malformed `@ref(` was reaching for, when the bytes
/// after the entry token spell a declared name.
fn half_written_target<'a>(
    sources: &Sources,
    source: SourceId,
    span: Span,
    kind: EntryToken,
    table: &'a SymbolTable,
) -> Option<(String, &'a crate::symbols::Declaration)> {
    if kind != EntryToken::Ref {
        return None;
    }
    let bytes = sources.get(source).map(crate::source::Source::bytes)?;
    let rest = bytes.get(span.end()..)?;
    let len = rest
        .iter()
        .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b':' | b'.' | b'-'))
        .count();
    let candidate = std::str::from_utf8(&rest[..len]).ok()?;
    let declaration = table.declaration(candidate)?;
    Some((candidate.to_owned(), declaration))
}

/// The entry token a malformed inline construct opened with, as written.
///
/// A reference or citation names its own command, so the message quotes the
/// bytes — `@Cref` when that is what never closed — rather than the family.
fn inline_entry(
    sources: &Sources,
    source: SourceId,
    span: Span,
    kind: EntryToken,
) -> Option<String> {
    match kind {
        EntryToken::Id => Some("@id".to_owned()),
        EntryToken::Import => Some("@import".to_owned()),
        EntryToken::Ref | EntryToken::Cite => {
            let bytes = sources.get(source)?.slice(span)?;
            let command = crate::scanner::at_command(bytes);
            Some(format!("@{}", String::from_utf8_lossy(command)))
        }
        _ => None,
    }
}

/// XT2002: an `@word(…)` in prose that no construct claims, transported as
/// literal text. Advisory, because ordinary LaTeX is never a hard error; and
/// printed without being asked for, because the shape is the entry token's
/// own and the measured corpus holds no such bytes that are not a construct.
fn construct_shaped_text_diagnostics(
    sources: &Sources,
    source: SourceId,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Some(bytes) = sources.get(source).map(crate::source::Source::bytes) else {
        return;
    };
    for span in crate::scanner::construct_shaped_text(bytes) {
        let shape = &bytes[span.start()..span.end()];
        let word = crate::scanner::at_command(shape);
        let lower = word.to_ascii_lowercase();
        let family = if lower.ends_with(b"ref") {
            Some(("reference", crate::scanner::DEFAULT_REF_COMMANDS))
        } else if lower.windows(4).any(|window| window == b"cite") {
            Some(("citation", crate::scanner::DEFAULT_CITE_COMMANDS))
        } else {
            None
        };
        let shown = String::from_utf8_lossy(shape);
        let message = match family {
            Some((kind, commands)) => {
                // The tables are longest-first for the scanner; a reader
                // wants `@ref` before `@pageref`.
                let known = commands
                    .iter()
                    .rev()
                    .map(|command| format!("@{command}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!(
                    "`{shown}` is not a construct and is typeset as literal text — the {kind} commands checked here are {known}"
                )
            }
            None => format!("`{shown}` is not a construct and is typeset as literal text"),
        };
        diagnostics.push(Diagnostic {
            code: "XT2002",
            entity: EntityClass::UnknownOpen,
            name: Some(String::from_utf8_lossy(word).into_owned()),
            source,
            span,
            message,
            related: Vec::new(),
            severity: Severity::Advisory,
            blame: Blame::Unresolved,
        });
    }
    // The same condition one level down: a construct written where §8 reads
    // none. The message names the command, because that is what to change.
    for (span, command) in crate::scanner::constructs_in_arguments(bytes) {
        let shape = &bytes[span.start()..span.end()];
        let shown = match shape.iter().position(|byte| *byte == b')') {
            Some(close) => &shape[..=close],
            None => shape,
        };
        // The author wrote an annotation and it would reach the page as
        // text: an error since #268, where it was an advisory.
        diagnostics.push(Diagnostic {
            code: "XT1022",
            entity: EntityClass::UnknownOpen,
            name: Some(String::from_utf8_lossy(crate::scanner::at_command(shape)).into_owned()),
            source,
            span,
            message: format!(
                "`{}` is inside an argument of `{}`, where constructs are not read: it would be typeset as literal text",
                String::from_utf8_lossy(shown),
                String::from_utf8_lossy(&bytes[command.start()..command.end()]),
            ),
            related: Vec::new(),
            severity: Severity::Error,
            blame: Blame::XtexConstruct,
        });
    }
}

/// XT1023 for every construct written where the scanner reads none, and
/// XT2008 where recognition stops for the rest of the file (#287).
///
/// The construct is transported and reaches the page as text, which is what
/// `XT1022` refuses inside a command's argument; this is the same refusal
/// everywhere else. The message names what hides it, because that is what
/// the author has to move it out of.
fn unread_construct_diagnostics(
    sources: &Sources,
    documents: &[Document],
    source: SourceId,
    diagnostics: &mut Vec<Diagnostic>,
) {
    use crate::scanner::Hiding;
    let Some(bytes) = sources.get(source).map(crate::source::Source::bytes) else {
        return;
    };
    // Recognition stopping is reported where a construct asked for a check
    // that now runs on part of a file (PHILOSOPHY.md §6).
    let annotated = documents.iter().any(|document| {
        document
            .iter()
            .any(|node| matches!(node, Node::Construct { .. } | Node::Malformed { .. }))
    });
    for unread in crate::scanner::unread_constructs(bytes) {
        let opener =
            String::from_utf8_lossy(&bytes[unread.opener.span.start()..unread.opener.span.end()]);
        let (place, here) = match unread.hiding {
            Hiding::Mathematics => (
                "inside mathematics, where constructs are not read".to_owned(),
                None,
            ),
            Hiding::Conditional => (
                format!("inside the conditional `{opener}`, where constructs are not read"),
                Some("the conditional opens here"),
            ),
            Hiding::InternalMacros => (
                "between `\\makeatletter` and `\\makeatother`, where constructs are not read"
                    .to_owned(),
                Some("`\\makeatletter` is here"),
            ),
            Hiding::Stopped => {
                let (what, because) = stop_cause(bytes, unread.opener);
                (
                    format!("after {what}, where recognition stopped because {because}"),
                    Some("recognition stops here"),
                )
            }
        };
        let related = here
            .map(|message| Related {
                source,
                span: unread.opener.span,
                message: message.to_owned(),
            })
            .into_iter()
            .collect();
        diagnostics.push(unread_construct(
            bytes,
            source,
            unread.span,
            &place,
            unread.hiding == Hiding::Conditional,
            related,
        ));
    }
    if annotated && let Some(stop) = crate::scanner::recognition_stop(bytes) {
        let (what, because) = stop_cause(bytes, stop);
        diagnostics.push(Diagnostic {
            code: "XT2008",
            entity: EntityClass::UnknownOpen,
            name: None,
            source,
            span: stop.span,
            message: format!(
                "recognition stops at {what} for the rest of the file, because {because}: no construct after it is read, and no `\\label` after it is in the inventory"
            ),
            related: Vec::new(),
            severity: Severity::Advisory,
            blame: Blame::Unresolved,
        });
    }
}

/// XT1023 for every construct in a `.tex` file that `xtex build` copies
/// without lowering: one the check reaches through `\\input` or
/// `\\include`, and no `@import` names. Its constructs are recognised like
/// any others, and none of them is ever lowered, so each reaches the page
/// as text.
pub(crate) fn unlowered_file_diagnostics(
    sources: &Sources,
    document: &Document,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Some(file) = sources.get(document.source()) else {
        return;
    };
    let place = format!(
        "in `{}`, a `.tex` file the build copies without lowering",
        file.name()
    );
    for node in document.iter() {
        if let Node::Construct { span, .. } | Node::Malformed { span, .. } = node {
            diagnostics.push(unread_construct(
                file.bytes(),
                document.source(),
                *span,
                &place,
                false,
                Vec::new(),
            ));
        }
    }
}

/// One XT1023: `span` is a construct, `place` says where it stands.
fn unread_construct(
    bytes: &[u8],
    source: SourceId,
    span: Span,
    place: &str,
    in_a_branch: bool,
    related: Vec<Related>,
) -> Diagnostic {
    let shape = &bytes[span.start()..span.end()];
    // The entry token and its payload, not a whole typed block: up to the
    // first `)`, or the `{` of a raw escape, and never past a line.
    let line = shape.split(|byte| *byte == b'\n').next().unwrap_or(shape);
    let shown = match line.iter().position(|byte| matches!(byte, b')' | b'{')) {
        Some(close) => &line[..=close],
        None => line,
    };
    let word = if shape.starts_with(b"latex") {
        b"latex".as_slice()
    } else {
        crate::scanner::at_command(shape)
    };
    let effect = if in_a_branch {
        "if TeX typesets this branch, it prints as literal text"
    } else {
        "it would be typeset as literal text"
    };
    Diagnostic {
        code: "XT1023",
        entity: EntityClass::UnknownOpen,
        name: Some(String::from_utf8_lossy(word).into_owned()),
        source,
        span,
        message: format!("`{}` is {place}: {effect}", String::from_utf8_lossy(shown)),
        related,
        severity: Severity::Error,
        blame: Blame::XtexConstruct,
    }
}

/// Where recognition stopped and why, in words: the bytes that opened a
/// region, and why its end was not found.
fn stop_cause(bytes: &[u8], opener: crate::scanner::Opener) -> (String, &'static str) {
    use crate::scanner::RegionKind;
    let shown = String::from_utf8_lossy(&bytes[opener.span.start()..opener.span.end()]);
    if shown.is_empty() {
        return ("a display environment".to_owned(), "it never ends");
    }
    let because = match opener.kind {
        RegionKind::Hazard if shown == "\\catcode" => "it changes what the bytes after it mean",
        RegionKind::Hazard => "the group after it never closes",
        RegionKind::Conditional => "the conditional has no `\\fi`",
        RegionKind::Math => "the mathematics never closes",
        RegionKind::Verbatim => "the verbatim text never ends",
        RegionKind::InternalMacros => "it has no `\\makeatother`",
        RegionKind::ControlName => "it has no `\\endcsname`",
        RegionKind::Comment | RegionKind::AfterDocument => "the region never closes",
    };
    (format!("`{shown}`"), because)
}

fn block_kind(kind: EntryToken) -> Option<BlockKind> {
    match kind {
        EntryToken::Figure => Some(BlockKind::Figure),
        EntryToken::Table => Some(BlockKind::Table),
        _ => None,
    }
}

fn check_block(
    _sources: &Sources,
    source: SourceId,
    bytes: &[u8],
    block: &crate::blocks::Block,
    resolves: &mut impl FnMut(SourceId, &str) -> bool,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for field in &block.fields {
        let key = &bytes[field.key.start()..field.key.end()];
        if let Value::Percentage(span) = field.value {
            let number = &bytes[span.start()..span.end() - 1];
            if std::str::from_utf8(number)
                .ok()
                .and_then(|n| n.parse::<f64>().ok())
                .is_some_and(|n| !(0.0..=100.0).contains(&n))
            {
                diagnostics.push(Diagnostic {
                    code: "XT1007",
                    entity: EntityClass::Length,
                    name: None,
                    source,
                    span,
                    message: "percentage must be between 0 and 100".to_owned(),
                    related: Vec::new(),
                    severity: Severity::Error,
                    blame: Blame::XtexConstruct,
                });
            }
        }
        if block.kind == BlockKind::Figure && key == b"src" {
            let Value::Str(span) = field.value else {
                continue;
            };
            let raw = &bytes[span.start() + 1..span.end() - 1];
            let Ok(path) = std::str::from_utf8(raw) else {
                continue;
            };
            if !path.contains('\\') && !resolves(source, path) {
                diagnostics.push(Diagnostic {
                    code: "XT1006",
                    entity: EntityClass::Figure,
                    name: Some(path.to_owned()),
                    source,
                    span,
                    message: format!("image file `{path}` does not resolve"),
                    related: Vec::new(),
                    severity: Severity::Error,
                    blame: Blame::XtexConstruct,
                });
            }
        }
    }
}

fn block_error(source: SourceId, kind: BlockKind, error: BlockError, bytes: &[u8]) -> Diagnostic {
    let (span, message, length_error, identifier_error) = match error {
        BlockError::BadIdentifier(span) => (
            span,
            "identifier is empty or contains unsupported bytes — one starts with a letter and continues with letters, digits, `_`, `:`, `.` or `-`".to_owned(),
            false,
            true,
        ),
        BlockError::MissingBody(span) => (span, "block body is required".to_owned(), false, false),
        BlockError::UnclosedBody(span) => {
            (span, "block body is not closed".to_owned(), false, false)
        }
        BlockError::UnknownField { key, reason } => {
            (key, reason.explanation().to_owned(), false, false)
        }
        BlockError::WrongValueKind { key, expected } => {
            let name = bytes.get(key.start()..key.end()).unwrap_or_default();
            (
                key,
                format!("field requires {expected}"),
                matches!(name, b"width" | b"height" | b"trim"),
                false,
            )
        }
        BlockError::MissingEquals(span) => (
            span,
            "field requires `=` and a value".to_owned(),
            false,
            false,
        ),
        BlockError::NotAField(span) => (
            span,
            "a field is expected here: a name of lower-case letters and `_`, then `=` and a value"
                .to_owned(),
            false,
            false,
        ),
        BlockError::BadPlacementByte { at, byte } => (
            at,
            format!(
                "`{}` is not a placement letter; LaTeX accepts h, t, b, p, `!` and the float package's H",
                char::from(byte)
            ),
            false,
            false,
        ),
    };
    Diagnostic {
        code: if identifier_error {
            "XT1002"
        } else if length_error {
            "XT1007"
        } else {
            "XT1008"
        },
        entity: if length_error {
            EntityClass::Length
        } else if kind == BlockKind::Figure {
            EntityClass::Figure
        } else {
            EntityClass::Table
        },
        name: None,
        source,
        span,
        message,
        related: Vec::new(),
        severity: Severity::Error,
        blame: Blame::XtexConstruct,
    }
}

#[cfg(test)]
mod label_tests {
    use super::*;
    use crate::bibliography::{Bibliography, Unavailable};
    use crate::labels::inventory;
    use crate::parse;
    use crate::symbols::SymbolTable;

    fn diagnose(text: &str) -> Vec<String> {
        let mut sources = Sources::new();
        let id = sources.add("a.xtex", text.as_bytes().to_vec());
        let document = parse(&sources, id);
        let mut table = SymbolTable::new();
        table.merge(&sources, &document);
        let labels = inventory(&sources, &document, id);
        check_with_labels(
            &table,
            &Bibliography::Unavailable(Unavailable::NoneDeclared),
            &labels,
        )
        .into_iter()
        .map(|diagnostic| diagnostic.name.unwrap_or_default())
        .collect()
    }

    #[test]
    fn a_reference_to_the_authors_own_label_resolves() {
        // Annotating a document one figure at a time is the on-ramp, and it
        // does not work if referencing an unannotated figure is a hard error
        // on a document LaTeX resolves without complaint.
        assert_eq!(
            diagnose("\\label{fig:old}\nSee @ref(fig:old)."),
            [] as [String; 0]
        );
    }

    #[test]
    fn a_reference_to_a_label_inside_a_display_body_resolves() {
        assert_eq!(
            diagnose("\\begin{align} y &= 2 \\label{eq:b} \\end{align}\nSee @ref(eq:b)."),
            [] as [String; 0]
        );
        assert_eq!(
            diagnose("\\[ w \\label{eq:d} \\] See @ref(eq:d)."),
            [] as [String; 0]
        );
    }

    #[test]
    fn an_id_inside_a_display_body_declares_an_equation_for_its_references() {
        assert_eq!(
            diagnose("\\begin{align} y &= 2 @id(eq:b) \\end{align}\nSee @ref(eq:b)."),
            [] as [String; 0]
        );
        // And the class is known: a figure prefix on it is XT1004.
        assert_eq!(
            diagnose("\\begin{equation} y @id(fig:b) \\end{equation}\nSee @ref(fig:b)."),
            ["fig:b"]
        );
    }

    #[test]
    fn a_reference_to_nothing_still_fails() {
        // The fix widened what resolves. It must not have weakened what fails.
        assert_eq!(
            diagnose("\\label{fig:old}\nSee @ref(fig:ghost)."),
            ["fig:ghost"]
        );
    }

    #[test]
    fn a_label_in_a_macro_body_does_not_resolve_a_reference() {
        assert_eq!(
            diagnose("\\newcommand{\\m}[1]{\\label{fig:inside}}\nSee @ref(fig:inside)."),
            ["fig:inside"]
        );
    }

    #[test]
    fn a_commented_label_does_not_resolve_a_reference() {
        assert_eq!(
            diagnose("% \\label{fig:hidden}\nSee @ref(fig:hidden)."),
            ["fig:hidden"]
        );
    }
}

#[cfg(test)]
mod json_tests {
    use super::*;
    use crate::bibliography::{Bibliography, Unavailable};
    use crate::parse;
    use crate::symbols::SymbolTable;

    /// The JSON was unrendered by any test until the WebAssembly build needed
    /// it. A scripted refactor scrambled the field order and every test still
    #[test]
    fn the_inventory_names_every_declaration_with_its_uses() {
        let mut sources = Sources::new();
        let id = sources.add(
            "j.xtex",
            b"\\section{A}@id(sec:a) then @ref(sec:a) and @ref(sec:a) and @id(fig:b)\n".to_vec(),
        );
        let document = parse(&sources, id);
        let mut table = SymbolTable::new();
        table.merge(&sources, &document);
        let mut json = String::new();
        crate::editor::inventory_to_json(&sources, &table, &mut json);
        assert!(json.starts_with("[{") && json.ends_with("}]"), "{json}");
        // Sorted by name: fig:b before sec:a; counts and class exact.
        let fig = json.find("\"name\":\"fig:b\"").expect("fig:b listed");
        let sec = json.find("\"name\":\"sec:a\"").expect("sec:a listed");
        assert!(fig < sec, "{json}");
        assert!(
            json.contains("\"name\":\"sec:a\",\"class\":\"section\",\"references\":2"),
            "{json}"
        );
        assert!(json.contains("\"references\":0"), "{json}");
        assert!(json.contains("\"span\":{\"file\":\"j.xtex\""), "{json}");
    }

    /// passed, which is how this one came to exist.
    #[test]
    fn the_json_is_well_formed_and_carries_every_field() {
        let mut sources = Sources::new();
        let id = sources.add("j.xtex", b"@id(a) @ref(b)\n".to_vec());
        let document = parse(&sources, id);
        let mut table = SymbolTable::new();
        table.merge(&sources, &document);
        let bibliography = Bibliography::Unavailable(Unavailable::NoneDeclared);
        let diagnostics = check(&table, &bibliography);

        let mut json = String::new();
        to_json(
            &sources,
            &diagnostics,
            document.coverage(),
            &bibliography,
            &mut json,
        );

        assert!(json.starts_with("{\"coverage\":"), "{json}");
        assert!(
            json.contains("\"bibliography\":{\"state\":\"unavailable\",\"reason\":"),
            "{json}"
        );
        assert!(json.ends_with("]}"), "{json}");
        for field in [
            "\"code\":\"XT1003\"",
            "\"severity\":\"error\"",
            "\"blame\":\"xtex-construct\"",
            "\"entity\":",
            "\"name\":\"b\"",
            "\"span\":{\"file\":\"j.xtex\"",
            "\"offset\":",
            "\"length\":",
            "\"line\":1",
            "\"column\":",
            "\"message\":",
            "\"related\":[]",
        ] {
            assert!(json.contains(field), "missing {field} in {json}");
        }
        // Braces balance, which a scrambled render does not.
        assert_eq!(
            json.matches('{').count(),
            json.matches('}').count(),
            "{json}"
        );
    }

    #[test]
    fn a_message_with_a_quote_or_a_newline_is_escaped() {
        let mut out = String::new();
        write_json_string("a \"quoted\" line\nand another", &mut out);
        assert_eq!(out, "\"a \\\"quoted\\\" line\\nand another\"");
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::bibliography::Unavailable;
    use crate::parse;
    use crate::source::Sources;

    fn diagnostics(source: &str, bibliography: &Bibliography) -> Vec<Diagnostic> {
        let mut sources = Sources::new();
        let id = sources.add("main.xtex", source.as_bytes().to_vec());
        let document = parse(&sources, id);
        let mut table = SymbolTable::new();
        table.merge(&sources, &document);
        check(&table, bibliography)
    }

    #[test]
    fn ordinary_latex_with_unresolved_names_has_no_errors() {
        let found = diagnostics(
            "See \\ref{missing} and \\cite{invented}.",
            &Bibliography::Complete(BTreeSet::default()),
        );
        assert_eq!(found, [] as [crate::check::Diagnostic; 0]);
    }

    #[test]
    fn an_unreadable_bibliography_silences_missing_citations() {
        let found = diagnostics(
            "@cite(invented)",
            &Bibliography::Unavailable(Unavailable::Unreadable {
                name: "missing.bib".to_owned(),
            }),
        );
        assert_eq!(found, [] as [crate::check::Diagnostic; 0]);
    }

    /// A `}` that ends a text piece, glued to the next command, closes its
    /// group: the arrow after `\cmidrule(lr){3-4}\cmidrule(lr){5-6}` is the
    /// separator, and the substitution resolves (#209).
    #[test]
    fn an_arrow_after_glued_commands_with_parentheses_separates_the_halves() {
        for text in [
            "A @sub(c4) {\\cmidrule(lr){3-4}\\cmidrule(lr){5-6} b -> z} B",
            "A @sub(c5) {\\foo(lr){3}\\bar(lr){4} b -> z} B",
        ] {
            assert_eq!(document_diagnostics(text), [] as [Diagnostic; 0], "{text}");
            let id = if text.contains("c4") { "c4" } else { "c5" };
            let (accepted, _) =
                crate::review::resolve(text.as_bytes(), id, crate::review::Resolution::Accept)
                    .expect("resolves");
            assert_eq!(String::from_utf8_lossy(&accepted), "A z B", "{text}");
        }
    }

    /// A substitution whose body has no `->`, or more than one at the top
    /// level, says so; "has no body" sent its author after a brace that was
    /// there. An arrow inside a command's argument is content (#173).
    #[test]
    fn a_substitution_names_its_arrow_count() {
        let found = document_diagnostics("A @sub(c1) {no separator at all} B");
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].code, "XT1021");
        assert!(
            found[0].message.starts_with("`@sub` has no `->`"),
            "{}",
            found[0].message
        );
        let found = document_diagnostics("A @sub(c2) {one -> two -> three} B");
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].code, "XT1021");
        assert!(
            found[0].message.starts_with("`@sub` carries 2 `->`"),
            "{}",
            found[0].message
        );
        // The arrow in `\draw[->]` is content: no diagnostic, and the
        // substitution is a construct the final view resolves.
        let text = "A @sub(c3) {\\draw[->] x -> y} B";
        assert_eq!(document_diagnostics(text), [] as [Diagnostic; 0]);
        let mut sources = Sources::new();
        let id = sources.add("main.xtex", text.as_bytes().to_vec());
        let document = parse(&sources, id);
        let mut out = Vec::new();
        crate::emit_view(&sources, &document, crate::RevisionView::Final, &mut out).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "A y B");
        let found = document_diagnostics("A @sub(c4) B");
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].message, "`@sub` has no body — expected `{`");
        // A body that never closes is not an arrow problem.
        let found = document_diagnostics("A @sub(c5) {one -> two");
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(!found[0].message.contains("`->`"), "{}", found[0].message);
    }

    #[test]
    fn an_unterminated_inline_construct_is_a_hard_error_at_its_entry_token() {
        let mut sources = Sources::new();
        let id = sources.add("main.xtex", b"hola @id(x:one\nSee @ref(x:one).".to_vec());
        let document = parse(&sources, id);
        let mut table = SymbolTable::new();
        table.merge(&sources, &document);
        let found = check_documents(&sources, std::slice::from_ref(&document), &table, |_, _| {
            true
        });
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].code, "XT1014");
        assert!(found[0].message.contains("`@id`"));
        // At the entry token on the FIRST line — where the fix belongs —
        // not at the reference that fails as a consequence.
        assert_eq!(found[0].span.start(), 5);
    }

    #[test]
    fn an_unterminated_ref_points_at_the_declaration_it_was_reaching_for() {
        let mut sources = Sources::new();
        let id = sources.add(
            "main.xtex",
            b"start @id(sec:results) then @ref(sec:results\nmore".to_vec(),
        );
        let document = parse(&sources, id);
        let mut table = SymbolTable::new();
        table.merge(&sources, &document);
        let found = check_documents(&sources, std::slice::from_ref(&document), &table, |_, _| {
            true
        });
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].code, "XT1014");
        assert_eq!(found[0].related.len(), 1, "{found:?}");
        assert!(
            found[0].related[0]
                .message
                .contains("`sec:results` is declared here")
        );
    }

    fn document_diagnostics(source: &str) -> Vec<Diagnostic> {
        let mut sources = Sources::new();
        let id = sources.add("main.xtex", source.as_bytes().to_vec());
        let document = parse(&sources, id);
        let mut table = SymbolTable::new();
        table.merge(&sources, &document);
        check_documents(&sources, std::slice::from_ref(&document), &table, |_, _| {
            true
        })
    }

    #[test]
    fn bytes_that_cannot_begin_a_field_are_an_error_and_drop_nothing() {
        // The parser stopped at `12` and dropped `caption` in silence: the
        // block lowered to a figure with no caption, exit 0 (#268).
        let found = document_diagnostics(
            "\\figure(f) {\n  src = \"a.png\"\n  12 stray\n  caption = {C}\n}\n",
        );
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].code, "XT1008");
        assert_eq!(found[0].severity, Severity::Error);
        assert!(
            found[0].message.starts_with("a field is expected here"),
            "{found:?}"
        );
        // A block whose fields all read is untouched.
        let clean = document_diagnostics("\\figure(f) {\n  src = \"a.png\"\n  caption = {C}\n}\n");
        assert!(clean.is_empty(), "{clean:?}");
    }

    #[test]
    fn an_unterminated_reference_command_is_named_as_written() {
        let found = document_diagnostics("see @Cref(sec:a\nmore");
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].code, "XT1014");
        assert!(found[0].message.contains("`@Cref`"), "{}", found[0].message);
    }

    #[test]
    fn a_construct_shaped_word_in_prose_is_an_advisory_naming_the_commands() {
        let found = document_diagnostics("As @eqref(eq:x) shows, and @citeyear(k) too.");
        assert_eq!(found.len(), 2, "{found:?}");
        for diagnostic in &found {
            assert_eq!(diagnostic.code, "XT2002");
            assert_eq!(diagnostic.severity, Severity::Advisory);
            assert_eq!(diagnostic.blame, Blame::Unresolved);
        }
        assert_eq!(found[0].name.as_deref(), Some("eqref"));
        assert!(found[0].message.contains("@cref"), "{}", found[0].message);
        assert!(found[1].message.contains("@citep"), "{}", found[1].message);
        assert_eq!(found[0].span.start(), 3);
        assert_eq!(found[0].span.len(), "@eqref(eq:x)".len());
    }

    #[test]
    fn the_advisory_reaches_captions_and_revision_content() {
        let found = document_diagnostics(
            "\\figure(f) { caption = {see @nameref(x)} }\n@add(c) {and @vref(y)}",
        );
        let names: Vec<_> = found.iter().filter_map(|d| d.name.as_deref()).collect();
        assert_eq!(names, ["nameref", "vref"], "{found:?}");
    }

    #[test]
    fn a_construct_inside_a_data_argument_is_an_error_naming_the_command() {
        // The corpus campaign's largest cause of error records (#219): the
        // label of a subfloat written as `@id`, and nothing said about it.
        let found = document_diagnostics(
            "\\subfloat[@id(tab:x)Statistics @cite(k)]{body}\n\\centerline{\\scalebox{0.5}{@ref(fig:y)}}",
        );
        let said: Vec<_> = found.iter().map(|d| d.message.as_str()).collect();
        assert_eq!(found.len(), 3, "{said:?}");
        for diagnostic in &found {
            assert_eq!(diagnostic.code, "XT1022");
            assert_eq!(diagnostic.severity, Severity::Error);
        }
        assert!(
            said[0].starts_with("`@id(tab:x)` is inside an argument of `\\subfloat`"),
            "{said:?}"
        );
        assert!(
            said[1].starts_with("`@cite(k)` is inside an argument of `\\subfloat`"),
            "{said:?}"
        );
        assert!(
            said[2].starts_with("`@ref(fig:y)` is inside an argument of `\\scalebox`"),
            "{said:?}"
        );
        assert_eq!(found[0].span.start(), "\\subfloat[".len());
    }

    #[test]
    fn a_construct_hidden_inside_an_argument_a_revision_or_a_field_is_an_error() {
        // #287: mathematics hides a construct wherever it stands, including
        // inside the places that are read or are `XT1022`'s.
        let found = document_diagnostics(
            "\\centerline{$@ref(a)$}\n@add(r) {cost $@ref(b)$}\n\\figure(f) { caption = {see $@ref(c)$} }",
        );
        let said: Vec<_> = found
            .iter()
            .map(|d| (d.code, d.severity, d.name.as_deref()))
            .collect();
        assert_eq!(
            said,
            [("XT1023", Severity::Error, Some("ref")); 3],
            "{found:?}"
        );
        assert_eq!(found[0].span.start(), "\\centerline{$".len());
    }

    #[test]
    fn a_construct_in_a_definition_a_code_font_or_a_caption_raises_no_advisory() {
        // A definition's body is not typeset, `\texttt` is how prose shows
        // the token, a comment inside an argument still hides its bytes, and
        // a caption is prose: the construct there is read, not reported.
        let quiet = "\\newcommand{\\see}{@ref(a)}\n\\texttt{@ref(b)}\n\\centerline{x % @ref(c)\n}\n\\caption{see @ref(d)}";
        let found = document_diagnostics(quiet);
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn plain_latex_at_shapes_raise_no_advisory() {
        // The shapes grammar §3 lists as ordinary LaTeX, plus the ones a
        // scan of prose could mistake: an address, a control symbol, a
        // tabular column spec, a bare word, math, a comment, a code font.
        let quiet = "mail name@example.org and \\@ifnextchar(x) and @{} and @ref alone\n\
                     $@eqref(m)$ % @eqref(c)\n\\texttt{@eqref(t)} \\verb|@eqref(v)| @home(x)";
        let found = document_diagnostics(quiet);
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn a_prose_word_contradicting_the_target_is_an_error_at_the_word() {
        let found = diagnostics(
            "\\table(tab:main) { caption = {T} } Figure~@ref(tab:main)",
            &Bibliography::Complete(BTreeSet::default()),
        );
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].code, "XT1020");
        assert_eq!(found[0].severity, Severity::Error);
        assert_eq!(
            found[0].message,
            "prose says `Figure` but `tab:main` is a table"
        );
        assert_eq!(found[0].span.len(), "Figure".len());
        assert_eq!(found[0].related.len(), 1);
        assert!(found[0].related[0].message.contains("table declared here"));
    }

    #[test]
    fn prefix_and_prose_are_two_facts_and_may_both_fire() {
        // `Figure~@ref(fig:main)` on a table: the prefix demands a figure
        // (XT2007) and so does the word (XT1020). Two contradictions, two
        // diagnostics, neither hiding the other.
        let found = diagnostics(
            "\\table(fig:main) { caption = {T} } Figure~@ref(fig:main)",
            &Bibliography::Complete(BTreeSet::default()),
        );
        let codes: Vec<_> = found.iter().map(|d| d.code).collect();
        assert_eq!(codes, ["XT2007", "XT1020"], "{found:?}");
        // The prefix changes nothing on the page and stops no build (#267);
        // the word prints, and does.
        let severities: Vec<_> = found.iter().map(|d| d.severity).collect();
        assert_eq!(severities, [Severity::Advisory, Severity::Error]);
    }

    #[test]
    fn a_typo_reference_names_the_declaration_it_probably_meant() {
        let found = diagnostics(
            "@id(sec:hello) and @ref(sec:helo)",
            &Bibliography::Complete(BTreeSet::default()),
        );
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].code, "XT1003");
        assert!(found[0].message.contains("did you mean `sec:hello`?"));
        assert_eq!(found[0].related.len(), 1);
        assert!(found[0].related[0].message.contains("declared here"));
    }

    #[test]
    fn a_reference_far_from_every_declaration_suggests_nothing() {
        let found = diagnostics(
            "@id(sec:hello) and @ref(fig:results)",
            &Bibliography::Complete(BTreeSet::default()),
        );
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(!found[0].message.contains("did you mean"));
        assert_eq!(found[0].related, [] as [crate::check::Related; 0]);
    }

    #[test]
    fn a_typo_citation_names_the_key_it_probably_meant() {
        let keys: BTreeSet<String> = ["knuth1984".to_owned()].into();
        let found = diagnostics("@cite(knuth1985)", &Bibliography::Complete(keys));
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].code, "XT1005");
        assert!(found[0].message.contains("did you mean `knuth1984`?"));
    }

    #[test]
    fn a_complete_bibliography_substantiates_a_missing_citation() {
        let found = diagnostics(
            "@cite(invented)",
            &Bibliography::Complete(BTreeSet::default()),
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].code, "XT1005");
    }
}

use std::fmt::Write as _;

/// File, one-based line and one-based column of a span.
fn location(
    sources: &Sources,
    source: SourceId,
    span: crate::source::Span,
) -> (&str, usize, usize) {
    let Some(source) = sources.get(source) else {
        return ("<unresolved>", 1, 1);
    };
    let before = &source.bytes()[..span.start().min(source.bytes().len())];
    #[allow(clippy::naive_bytecount)]
    let line = before.iter().filter(|byte| **byte == b'\n').count() + 1;
    let column = before
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(before.len() + 1, |at| before.len() - at);
    (source.name(), line, column)
}

/// Renders diagnostics as the JSON `xtex check --json` prints.
///
/// It returns bytes rather than printing them, because the WebAssembly build
/// has no stdout and the exit criterion of #18 is that its JSON equals the
/// native tool's byte for byte. One implementation makes that true by
/// construction; two would make it a coincidence to be re-checked.
pub fn to_json(
    sources: &Sources,
    diagnostics: &[Diagnostic],
    coverage: f64,
    bibliography: &Bibliography,
    out: &mut String,
) {
    // Six decimals, not the sixteen an f64 prints. The extra digits are false
    // precision on a ratio of byte counts, and they are not reproducible: the
    // WebAssembly build computes `1.0 - opaque/total` on 32-bit `usize` and
    // lands one bit away from the native build, which made the two outputs
    // differ at the sixteenth digit and nowhere else.
    let _ = write!(out, "{{\"coverage\":{coverage:.6},\"bibliography\":");
    match bibliography {
        Bibliography::Complete(keys) => {
            let _ = write!(out, "{{\"state\":\"complete\",\"entries\":{}}}", keys.len());
        }
        Bibliography::Unavailable(unavailable) => {
            out.push_str("{\"state\":\"unavailable\",\"reason\":");
            write_json_string(&unavailable.reason(), out);
            out.push('}');
        }
    }
    out.push_str(",\"diagnostics\":[");
    for (index, diagnostic) in diagnostics.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            "{{\"code\":\"{}\",\"severity\":\"{}\",\"blame\":\"{}\",\"entity\":\"{}\",\"name\":",
            diagnostic.code,
            diagnostic.severity.as_str(),
            diagnostic.blame.as_str(),
            diagnostic.entity.name()
        );
        match &diagnostic.name {
            Some(name) => write_json_string(name, out),
            None => out.push_str("null"),
        }
        write_span(sources, diagnostic.source, diagnostic.span, out);
        out.push_str(",\"message\":");
        write_json_string(&diagnostic.message, out);
        out.push_str(",\"related\":[");
        for (related_index, related) in diagnostic.related.iter().enumerate() {
            if related_index > 0 {
                out.push(',');
            }
            // A related note has a message and a span and no code of its
            // own. The message comes first because `write_span` writes a
            // leading comma on the assumption that a field precedes it — the
            // assumption this loop broke, emitting `{,\"span\":` and handing
            // every consumer of a related-carrying diagnostic malformed
            // JSON. Found by the first real document the web UI checked.
            out.push_str("{\"message\":");
            write_json_string(&related.message, out);
            write_span(sources, related.source, related.span, out);
            out.push('}');
        }
        out.push_str("]}");
    }
    out.push_str("]}");
}

/// Appends `,"span":{...}` for one span. The leading comma is included because
/// every caller has already written a field before it.
pub(crate) fn write_span(
    sources: &Sources,
    source: SourceId,
    span: crate::source::Span,
    out: &mut String,
) {
    let (file, line, column) = location(sources, source, span);
    out.push_str(",\"span\":{\"file\":");
    write_json_string(file, out);
    let _ = write!(
        out,
        ",\"offset\":{},\"length\":{},\"line\":{line},\"column\":{column}}}",
        span.start(),
        span.len()
    );
}

/// Appends `value` as a quoted JSON string.
pub(crate) fn write_json_string(value: &str, out: &mut String) {
    out.push('"');
    for character in value.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            control if control.is_control() => {
                let _ = write!(out, "\\u{:04x}", control as u32);
            }
            other => out.push(other),
        }
    }
    out.push('"');
}

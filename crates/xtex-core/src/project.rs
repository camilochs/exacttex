//! The whole-project pipeline behind `xtex check`.
//!
//! One root, its transitive imports, the author's own `\include`/`\input`
//! edges, the bibliography and the label inventory — assembled through a
//! [`SourceLoader`], so the same pipeline serves the CLI's filesystem and the
//! WebAssembly build's caller-supplied bundle. Moved here from the CLI when
//! issue #69 needed it from both sides of that boundary.

use std::collections::{BTreeMap, BTreeSet};

use crate::bibliography::{Bibliography, Declared, assemble, declared_in};
use crate::check::{Blame, Diagnostic, Severity, check_documents, check_with_labels};
use crate::document::{Document, Node};
use crate::io::{IoError, SourceLoader};
use crate::parse;
use crate::scanner::EntryToken;
use crate::source::{SourceId, Sources};
use crate::symbols::{EntityClass, SymbolTable};

/// Everything one project walk produces — what [`check_project`] returns
/// plus the table and ids the record-aware variant needs.
struct Checked {
    sources: Sources,
    diagnostics: Vec<Diagnostic>,
    coverage: f64,
    bibliography: Bibliography,
    table: SymbolTable,
    root_id: crate::source::SourceId,
    ids: Vec<crate::source::SourceId>,
}

/// Checks one document root, wherever its bytes live.
///
/// This is the whole pipeline behind `xtex check`, host-independent: the
/// loader answers every question about the outside world. The CLI hands it a
/// filesystem; the WebAssembly build hands it the bundle a browser supplied.
///
/// # Errors
///
/// Returns [`IoError`] when the root itself cannot be loaded, or an import
/// fails for a reason other than not existing.
pub fn check_project(
    loader: &impl SourceLoader,
    root: &str,
    prefixes: crate::symbols::PrefixMap,
) -> Result<(Sources, Vec<Diagnostic>, f64, Bibliography), IoError> {
    let checked = check_project_inner(loader, root, prefixes)?;
    Ok((
        checked.sources,
        checked.diagnostics,
        checked.coverage,
        checked.bibliography,
    ))
}

/// The record's half of a [`check_project_with_record`] call, all supplied
/// by the caller: the raw record bytes, the caller's clock, the window.
pub struct RecordInput<'a> {
    /// The `.xtexverified` bytes, unparsed.
    pub record: &'a [u8],
    /// Today, RFC 3339 — the caller's clock, never this crate's.
    pub now: &'a str,
    /// The freshness window, in days.
    pub max_age_days: i64,
}

/// [`check_project`], with the verification record's dated findings
/// appended. An unreadable record is itself an advisory — never a silent
/// skip, never a hard failure: verification is opt-in and its record must
/// not be able to break a build by rotting.
///
/// # Errors
///
/// Exactly [`check_project`]'s: the record can add findings, never an error.
pub fn check_project_with_record(
    loader: &impl SourceLoader,
    root: &str,
    prefixes: crate::symbols::PrefixMap,
    record: Option<RecordInput<'_>>,
) -> Result<(Sources, Vec<Diagnostic>, f64, Bibliography), IoError> {
    let mut checked = check_project_inner(loader, root, prefixes)?;
    if let Some(input) = record {
        match crate::verification::parse_record(input.record) {
            Err(error) => checked.diagnostics.push(Diagnostic {
                code: "XT1015",
                entity: EntityClass::UnknownOpen,
                name: None,
                source: checked.root_id,
                span: crate::source::Span::new(0, 0),
                message: format!("the verification record is unreadable: {}", error.message),
                related: Vec::new(),
                severity: Severity::Advisory,
                blame: Blame::Unresolved,
            }),
            Ok(parsed) => {
                let claims = crate::claims::collect(
                    &mut checked.sources,
                    loader,
                    checked.root_id,
                    &checked.ids,
                );
                checked
                    .diagnostics
                    .extend(crate::verification::check_against_record(
                        &crate::verification::RecordCheck {
                            record: &parsed,
                            claims: &claims,
                            table: &checked.table,
                            now: input.now,
                            max_age_days: input.max_age_days,
                        },
                    ));
            }
        }
    }
    Ok((
        checked.sources,
        checked.diagnostics,
        checked.coverage,
        checked.bibliography,
    ))
}

/// [`check_project_with_record`], run on the original view: every file the
/// check reads is read with every proposal rejected — an `@add` and a `@note`
/// contribute nothing, a `@del` its text, a `@sub` its left side (#294).
///
/// The check of the source reads the final view, so a declaration that only
/// a pending `@add` supplies satisfied it while the original view, built by
/// `xtex build --original`, had no such declaration. Here the view is the
/// document checked, and each diagnostic is reported at the bytes of the
/// source it came from: the returned [`Sources`] hold the files as written.
///
/// # Errors
///
/// Exactly [`check_project`]'s.
pub fn check_original_view(
    loader: &impl SourceLoader,
    root: &str,
    prefixes: crate::symbols::PrefixMap,
    record: Option<RecordInput<'_>>,
) -> Result<(Sources, Vec<Diagnostic>, f64, Bibliography), IoError> {
    let viewed = OriginalView {
        inner: loader,
        written: std::cell::RefCell::new(Sources::new()),
        offsets: std::cell::RefCell::new(Vec::new()),
    };
    let (_, mut diagnostics, coverage, bibliography) =
        check_project_with_record(&viewed, root, prefixes, record)?;
    let offsets = viewed.offsets.into_inner();
    // A span of the view covers the source from where its first byte stood to
    // just after where its last byte stood.
    let at = |source: SourceId, span: crate::source::Span| {
        let map = &offsets[source.index()];
        let start = map[span.start()];
        let end = if span.is_empty() {
            start
        } else {
            map[span.end() - 1] + 1
        };
        crate::source::Span::new(
            u32::try_from(start).unwrap_or(u32::MAX),
            u32::try_from(end).unwrap_or(u32::MAX),
        )
    };
    for diagnostic in &mut diagnostics {
        diagnostic.span = at(diagnostic.source, diagnostic.span);
        for related in &mut diagnostic.related {
            related.span = at(related.source, related.span);
        }
    }
    Ok((
        viewed.written.into_inner(),
        diagnostics,
        coverage,
        bibliography,
    ))
}

/// A loader that hands the check the original view of every file.
///
/// `written` loads the same names in the same order as the check's arena, so
/// a [`SourceId`] names the same file in both: the check reads the view, the
/// report reads the file as written, and `offsets[id]` maps one to the other.
struct OriginalView<'a, L> {
    inner: &'a L,
    written: std::cell::RefCell<Sources>,
    offsets: std::cell::RefCell<Vec<Vec<usize>>>,
}

impl<L: SourceLoader> SourceLoader for OriginalView<'_, L> {
    fn load(
        &self,
        name: &str,
        relative_to: Option<SourceId>,
        sources: &mut Sources,
    ) -> Result<SourceId, IoError> {
        let mut written = self.written.borrow_mut();
        let id = self.inner.load(name, relative_to, &mut written)?;
        let source = written
            .get(id)
            .expect("the loader returned an absent source");
        let (view, offsets) =
            crate::review::view_with_offsets(source.bytes(), crate::RevisionView::Original);
        self.offsets.borrow_mut().push(offsets);
        let viewed = sources.add(source.name().to_owned(), view);
        debug_assert_eq!(viewed, id, "the two arenas load in step");
        Ok(viewed)
    }

    fn canonical(&self, name: &str) -> String {
        self.inner.canonical(name)
    }

    fn read_aux(&self, beside: &str, name: &str) -> Option<Vec<u8>> {
        self.inner
            .read_aux(beside, name)
            .map(|bytes| crate::review::view_bytes(&bytes, crate::RevisionView::Original))
    }

    fn file_exists(&self, relative_to: &str, name: &str) -> bool {
        self.inner.file_exists(relative_to, name)
    }
}

fn check_project_inner(
    loader: &impl SourceLoader,
    root: &str,
    prefixes: crate::symbols::PrefixMap,
) -> Result<Checked, IoError> {
    let mut sources = Sources::new();
    let root_id = loader.load(root, None, &mut sources)?;
    let mut table = SymbolTable::with_prefixes(prefixes);
    let mut documents = Vec::new();
    let mut pending = vec![root_id];
    let mut merged = BTreeSet::new();
    let mut import_diagnostics = Vec::new();
    let mut declared = Declared::default();
    // One inventory for the whole root, merged like the symbol table: a
    // `\label` in an imported file declares its name for the root, exactly as
    // an `@id` there does.
    let mut labels: BTreeMap<String, crate::source::Span> = BTreeMap::new();
    let mut labels_unavailable = None;
    let mut by_input = BTreeSet::new();

    while let Some(id) = pending.pop() {
        let name = sources
            .get(id)
            .map(|s| s.name().to_owned())
            .unwrap_or_default();
        let canonical = loader.canonical(&name);
        if !merged.insert(canonical) {
            continue;
        }
        let document = parse(&sources, id);
        match crate::labels::inventory(&sources, &document, id) {
            crate::labels::Inventory::Complete(found) => labels.extend(found),
            // One file that went dark makes the root's inventory a subset, and
            // a subset that looks complete turns every name it missed into a
            // false "not declared".
            crate::labels::Inventory::Unavailable(reason) => labels_unavailable = Some(reason),
        }
        merge_declared(&mut declared, declared_in(&sources, id));
        follow_latex_edges(
            loader,
            id,
            &mut sources,
            (&mut pending, &mut by_input),
            &mut labels_unavailable,
        )?;
        let mut imports = Vec::new();
        document.walk(|node| {
            if let Node::Construct {
                kind: EntryToken::Import,
                span,
                ..
            } = node
                && let Some(path) = literal_import(&sources, id, *span)
            {
                imports.push((*span, path));
            }
        });
        for (span, path) in imports {
            match loader.load(&path, Some(id), &mut sources) {
                Ok(imported) => pending.push(imported),
                Err(IoError::NotFound { .. } | IoError::Unresolvable { .. }) => {
                    labels_unavailable = Some(crate::labels::Unavailable::UnreadableEdge);
                    import_diagnostics.push(Diagnostic {
                        code: "XT1009",
                        entity: EntityClass::UnknownOpen,
                        name: Some(path.clone()),
                        source: id,
                        span,
                        message: format!("import path `{path}` does not resolve"),
                        related: Vec::new(),
                        severity: Severity::Error,
                        blame: Blame::XtexConstruct,
                    });
                }
                Err(error) => return Err(error),
            }
        }
        documents.push(document);
    }

    merge_all(&mut table, &sources, &documents);

    let bibliography = bibliography_of(&mut declared, root, loader, &documents);
    // The author's own `\label` commands resolve `@ref` too, so annotating a
    // document one figure at a time does not report the unannotated ones as
    // missing. Merged across the root, like every other declaration.
    let inventory = root_inventory(labels, labels_unavailable);
    let mut diagnostics = check_with_labels(&table, &bibliography, &inventory);
    let read = (&sources, &documents[..], &declared, &bibliography);
    soften(&mut diagnostics, loader, root, read);
    diagnostics.extend(bibliography_advisory(&table, &bibliography));
    diagnostics.extend(check_documents(
        &sources,
        &documents,
        &table,
        |source, name| {
            let beside = sources
                .get(source)
                .map(|s| s.name().to_owned())
                .unwrap_or_default();
            // Beside its own file first, then from the ROOT. TeX searches
            // for an image from the main document's directory, whatever file
            // the command sits in, so a path that resolves from the root is
            // correct even when it does not resolve beside the file that
            // wrote it. Checking only beside reported a missing image on a
            // document that compiles, the moment a figure block moved into a
            // subdirectory — and made moving one there impossible (#198).
            // Accepting both can only accept more, never less.
            loader.file_exists(&beside, name) || loader.file_exists(root, name)
        },
    ));
    diagnostics.extend(import_diagnostics);
    unlowered_files(&sources, &documents, &by_input, &mut diagnostics);
    let coverage = root_coverage(&sources, &documents);
    Ok(Checked {
        ids: documents.iter().map(Document::source).collect(),
        sources,
        diagnostics,
        coverage,
        bibliography,
        table,
        root_id,
    })
}

/// Checks citations against the `.bbl` beside the root when a declared
/// `.bib` is not there to read.
///
/// A source bundle often ships the `.bbl` and not the `.bib` it was made
/// from. LaTeX reads the `.bbl` and nothing else, so its entries are the
/// bibliography of that document as it builds: a key cited and absent from
/// it prints "[?]". They join the entries written in the document, which
/// LaTeX matches the same way, and the `.bib` that cannot be read is no
/// longer asked for. A document that declares no bibliography where the
/// scanner reads is treated the same way. A bundle with neither file stays
/// unavailable.
fn read_the_bbl_where_the_bib_is_absent(
    declared: &mut Declared,
    root: &str,
    loader: &impl SourceLoader,
) {
    let read = |name: &str| loader.read_aux(root, name);
    let absent: Vec<bool> = declared
        .resources
        .iter()
        .map(|resource| declared.resource(resource, read).is_none())
        .collect();
    // No bibliography declared where the scanner reads is the same case: a
    // `\\addbibresource` inside a conditional, with the `.bbl` shipped.
    let none = declared.resources.is_empty()
        && declared.inline_keys.is_empty()
        && declared.computed.is_none();
    if !absent.contains(&true) && !none {
        return;
    }
    let file = std::path::Path::new(root).with_extension("bbl");
    let Some(bytes) = file
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(read)
    else {
        return;
    };
    let printed = crate::bibliography::keys_in_bbl(&bytes);
    if printed.is_empty() {
        return;
    }
    let mut absent = absent.into_iter();
    declared
        .resources
        .retain(|_| !absent.next().unwrap_or(false));
    declared.inline_keys.extend(printed);
}

/// The bibliography the citations are checked against.
fn bibliography_of(
    declared: &mut Declared,
    root: &str,
    loader: &impl SourceLoader,
    documents: &[crate::document::Document],
) -> Bibliography {
    // Entries written in the document are read region by region. Where
    // recognition stopped before the end of a file they are a subset, and a
    // subset that looks complete turns every entry it missed into a false
    // "not in the bibliography": 49 of them in one paper of the final batch
    // (arXiv 2412.18030, #261). The label inventory has always said so.
    let stopped = documents.iter().any(|document| {
        document.iter().any(|node| {
            matches!(node, crate::document::Node::Opaque { confidence, .. }
                if *confidence == crate::document::ParseConfidence::OpaqueToEof)
        })
    });
    if stopped && !declared.inline_keys.is_empty() {
        return Bibliography::Unavailable(crate::bibliography::Unavailable::Quarantined);
    }
    read_the_bbl_where_the_bib_is_absent(declared, root, loader);
    assemble(declared, |name| loader.read_aux(root, name))
}

/// The reports the check softens because it cannot judge them: each rule
/// turns an error into an advisory that says what the check could not read.
fn soften(
    diagnostics: &mut Vec<Diagnostic>,
    loader: &impl SourceLoader,
    root: &str,
    (sources, documents, declared, bibliography): (
        &Sources,
        &[crate::document::Document],
        &Declared,
        &Bibliography,
    ),
) {
    soften_keys_the_bbl_defines(diagnostics, root, |name| loader.read_aux(root, name));
    soften_names_another_command_carries(diagnostics, sources, documents);
    soften_keys_bibtex_matches(diagnostics, declared, bibliography);
    resolve_names_an_external_document_declares(diagnostics, loader, root, sources, documents);
}

/// Resolves a name another document declares, and softens what cannot be
/// told when that document's `.aux` is not among the files.
///
/// `xr`, `xr-hyper` and `zref-xr` import the labels of another document from
/// its `.aux`: see [`crate::labels::external_documents`]. A name that file
/// declares is declared, with the unknown type, and its XT1003 is dropped.
/// It takes no part in the check for a second declaration. When a named
/// `.aux` cannot be read, the inventory may be incomplete for any name, and
/// an inventory that may be incomplete calls no name absent: XT1003 becomes
/// advisory XT2006 (final batch of the corpus campaign, 13 records in one
/// paper, #262).
fn resolve_names_an_external_document_declares(
    diagnostics: &mut Vec<Diagnostic>,
    loader: &impl SourceLoader,
    root: &str,
    sources: &Sources,
    documents: &[crate::document::Document],
) {
    if !diagnostics.iter().any(|d| d.code == "XT1003") {
        return;
    }
    let mut declared = BTreeSet::new();
    let mut unread = None;
    for document in documents {
        let Some(source) = sources.get(document.source()) else {
            continue;
        };
        for (prefix, file) in crate::labels::external_documents(source.bytes()) {
            let stem = file.strip_suffix(".tex").unwrap_or(&file);
            match loader.read_aux(root, &format!("{stem}.aux")) {
                Some(aux) => declared.extend(
                    crate::labels::labels_in_aux(&aux)
                        .into_iter()
                        .map(|name| format!("{prefix}{name}")),
                ),
                None => unread = Some(file),
            }
        }
    }
    diagnostics.retain(|d| {
        d.code != "XT1003"
            || !d
                .name
                .as_deref()
                .is_some_and(|name| declared.contains(name))
    });
    let Some(file) = unread else {
        return;
    };
    for diagnostic in diagnostics.iter_mut().filter(|d| d.code == "XT1003") {
        let name = diagnostic.name.clone().unwrap_or_default();
        diagnostic.message = format!(
            "identifier `{name}` is declared by no `\\label`; the document imports labels from `{file}`, whose `.aux` is not among the files, and the check cannot tell"
        );
        diagnostic.code = "XT2006";
        diagnostic.severity = Severity::Advisory;
    }
}

/// Turns XT1005 into advisory XT2003 for a key the `.bbl` beside the root
/// defines.
///
/// A document can ship a `.bib` and the `.bbl` BibTeX once made from a
/// fuller one. LaTeX reads the `.bbl`, so the citation prints; the `.bib` no
/// longer regenerates it. That is worth saying and is not a reason to refuse
/// a document that builds with every citation resolved (corpus campaign,
/// five records in four papers; decided by the maintainer, #223). A key in
/// neither file stays the error it was. The `.bbl` is read only when a key
/// is missing, and a host that does not supply it changes nothing.
fn soften_keys_the_bbl_defines(
    diagnostics: &mut [Diagnostic],
    root: &str,
    read: impl FnOnce(&str) -> Option<Vec<u8>>,
) {
    if !diagnostics.iter().any(|d| d.code == "XT1005") {
        return;
    }
    let file = std::path::Path::new(root).with_extension("bbl");
    let Some(name) = file.file_name().and_then(|name| name.to_str()) else {
        return;
    };
    let Some(bytes) = read(name) else {
        return;
    };
    let printed = crate::bibliography::keys_in_bbl(&bytes);
    for diagnostic in diagnostics.iter_mut().filter(|d| d.code == "XT1005") {
        let Some(key) = diagnostic
            .name
            .as_deref()
            .filter(|key| printed.contains(*key))
        else {
            continue;
        };
        diagnostic.message = format!(
            "citation key `{key}` is in no `.bib` this document declares, and `{name}` defines it: the citation prints until BibTeX runs again"
        );
        diagnostic.code = "XT2003";
        diagnostic.severity = Severity::Advisory;
    }
}

/// Turns XT1005 into advisory XT2005 for a key that equals a declared one
/// except for letter case, in a document whose processor is BibTeX.
///
/// BibTeX matches keys without regard to case, so the citation resolves and
/// the build is not to be refused; Biber compares exactly, so with
/// `\\addbibresource` the report stays the error it was. Round 3 of the
/// corpus campaign: the one compiler false positive in two hundred
/// never-seen papers (arXiv 2410.14383, #245).
fn soften_keys_bibtex_matches(
    diagnostics: &mut [Diagnostic],
    declared: &Declared,
    bibliography: &Bibliography,
) {
    let Bibliography::Complete(keys) = bibliography else {
        return;
    };
    if declared.biblatex {
        return;
    }
    for diagnostic in diagnostics.iter_mut().filter(|d| d.code == "XT1005") {
        let Some(cited) = diagnostic.name.as_deref() else {
            continue;
        };
        // Only a key of a `.bib` database: BibTeX writes the entry under the
        // spelling that was cited. An entry written by hand in the document
        // (`\\bibitem{lounesto}`) is matched by LaTeX itself, exactly, and
        // `\\cite{Lounesto}` prints "[?]" (arXiv 2201.02246, a real defect).
        let Some(defined) = keys
            .iter()
            .find(|key| key.eq_ignore_ascii_case(cited) && !declared.inline_keys.contains(*key))
        else {
            continue;
        };
        diagnostic.message = format!(
            "citation key `{cited}` is defined as `{defined}`: BibTeX matches the two, and Biber would not"
        );
        diagnostic.code = "XT2005";
        diagnostic.severity = Severity::Advisory;
    }
}

/// Turns XT1003 into advisory XT2004 for a name the document hands to
/// another command as its braced argument.
///
/// A label can be declared by a command other than `\\label`: an author's
/// alias (`\\def\\Label{\\label}`, then `\\Label{S2}`), algorithm2e's
/// `\\nllabel{line}`, a preamble macro. The inventory reads `\\label` only, and
/// an inventory that may be incomplete calls no name absent: a name that is
/// the argument of some command that is neither a reference nor a citation
/// is evidence that it may be incomplete for that name. Round 2 of the
/// corpus campaign: about 270 false XT1003 in six of two hundred never-seen
/// papers (decided by the maintainer, #235). A name found nowhere else stays
/// the error it was.
fn soften_names_another_command_carries(
    diagnostics: &mut [Diagnostic],
    sources: &Sources,
    documents: &[crate::document::Document],
) {
    if !diagnostics.iter().any(|d| d.code == "XT1003") {
        return;
    }
    // Read once, whatever the number of reports: a paper of the corpus
    // campaign raised a hundred of them over thirty files.
    let read: Vec<(SourceId, &[u8])> = documents
        .iter()
        .filter_map(|document| {
            let id = document.source();
            Some((id, sources.get(id)?.bytes()))
        })
        .collect();
    let live: Vec<_> = read
        .iter()
        .map(|(_, bytes)| crate::labels::live_content(sources, bytes))
        .collect();
    let searchable: Vec<_> = read
        .iter()
        .map(|(_, bytes)| where_a_name_may_be_written(sources, bytes))
        .collect();
    for diagnostic in diagnostics.iter_mut().filter(|d| d.code == "XT1003") {
        let Some(name) = diagnostic.name.clone() else {
            continue;
        };
        let carrier = read.iter().zip(&live).find_map(|((id, bytes), spans)| {
            spans
                .iter()
                .find_map(|span| carrier_in(bytes, span.start(), span.end(), name.as_bytes()))
                .map(|(command, at)| (*id, command, at))
        });
        let written = || {
            read.iter()
                .zip(&searchable)
                .find_map(|((id, bytes), spans)| {
                    spans.iter().find_map(|span| {
                        let at = span.start()
                            + mention_in(&bytes[span.start()..span.end()], name.as_bytes())?;
                        Some((
                            *id,
                            crate::source::Span::new(
                                u32::try_from(at).unwrap_or(u32::MAX),
                                u32::try_from(at + name.len()).unwrap_or(u32::MAX),
                            ),
                        ))
                    })
                })
        };
        // A listing can escape to LaTeX inside its body (`escapechar`,
        // `escapeinside`), and authors label lines of code that way:
        // `x = 1 @\\label{line:a}@`. Whether that `\\label` runs depends on
        // settings the compiler does not evaluate (#237).
        let escaped = || {
            documents.iter().find_map(|document| {
                let id = document.source();
                let bytes = sources.get(id)?.bytes();
                label_in_a_listing_body(bytes, name.as_bytes()).map(|at| (id, at))
            })
        };
        let (source, at, message, note) = if let Some((source, command, at)) = carrier {
            (
                source,
                at,
                format!(
                    "identifier `{name}` is declared by no `\\label`; `{command}{{{name}}}` may declare it, and the check cannot tell"
                ),
                format!("`{name}` is an argument of `{command}` here"),
            )
        } else if let Some((source, at)) = escaped() {
            (
                source,
                at,
                format!(
                    "identifier `{name}` is declared by no `\\label` the check reads; a `\\label{{{name}}}` sits in a listing body, where it declares the name only if the listing escapes to LaTeX"
                ),
                format!("`\\label{{{name}}}` in a listing body here"),
            )
        } else if let Some((source, at)) = written() {
            (
                source,
                at,
                format!(
                    "identifier `{name}` is declared by no `\\label` the check reads; the name is written elsewhere in the source, where something the check does not read may declare it"
                ),
                format!("`{name}` is written here"),
            )
        } else {
            continue;
        };
        diagnostic.message = message;
        diagnostic.related = vec![crate::check::Related {
            source,
            span: at,
            message: note,
        }];
        diagnostic.code = "XT2004";
        diagnostic.severity = Severity::Advisory;
    }
}

/// The spans of `bytes` where a name written is evidence that something
/// declares it: text, the arguments of commands and mathematics.
///
/// A name written somewhere else than its references is declared there by
/// something the check does not read: an alias of `\label`, an option such
/// as `label={x}` or `legend to name=x`, the argument of a class's own float
/// macro. Five batches of two hundred papers: of 426 undeclared-name reports
/// that two readers called no defect, 425 had the name written elsewhere; of
/// the 7 they called defects, none had (#265). A conditional's branches
/// count, since one of them is typeset. Left out: comments and the other
/// regions LaTeX does not typeset, and [`crate::labels::dead_regions`].
fn where_a_name_may_be_written(sources: &Sources, bytes: &[u8]) -> Vec<crate::source::Span> {
    use crate::scanner::Piece;
    let dead = crate::labels::dead_regions(sources, bytes);
    // What a reader of labels searches, and the arguments it leaves out: a
    // definition's body, where `\\newcommand{\\mark}{\\label{x}}` writes the name.
    let arguments = crate::scanner::scan(bytes)
        .into_iter()
        .filter_map(|piece| match piece {
            Piece::Arguments(span) => Some(span),
            _ => None,
        });
    crate::scanner::readable_content(bytes)
        .into_iter()
        .chain(arguments)
        .chain(crate::scanner::undecided_branches(bytes))
        .filter(|span| {
            !dead
                .iter()
                .any(|gone| gone.start() <= span.start() && span.end() <= gone.end())
        })
        .collect()
}

/// The first place `name` stands in `region` as a whole name and not as the
/// argument of a reference or citation command.
fn mention_in(region: &[u8], name: &[u8]) -> Option<usize> {
    let part_of_a_name =
        |byte: &u8| byte.is_ascii_alphanumeric() || matches!(byte, b':' | b'_' | b'.' | b'-');
    let mut from = 0usize;
    while let Some(hit) = region[from..]
        .windows(name.len())
        .position(|window| window == name)
        .map(|at| from + at)
    {
        from = hit + 1;
        let whole = !hit
            .checked_sub(1)
            .is_some_and(|i| part_of_a_name(&region[i]))
            && !region.get(hit + name.len()).is_some_and(part_of_a_name);
        if whole && !commented(region, hit) && !in_a_reference(region, hit) {
            return Some(hit);
        }
    }
    None
}

/// Whether the byte at `at` is in a comment: an unescaped `%` stands before
/// it on its line. An argument and a conditional's branch reach the search
/// with their comments in them.
fn commented(region: &[u8], at: usize) -> bool {
    let mut i = region[..at]
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |newline| newline + 1);
    while i < at {
        match region[i] {
            b'\\' => i += 2,
            b'%' => return true,
            _ => i += 1,
        }
    }
    false
}

/// Whether the byte at `at` lies in an argument of a reference or citation
/// command: the innermost `{…}` or `[…]` around it belongs to a control word
/// that ends in `ref` or holds `cite`.
fn in_a_reference(region: &[u8], at: usize) -> bool {
    let (mut braces, mut brackets) = (0usize, 0usize);
    let mut open = None;
    for i in (0..at).rev() {
        match region[i] {
            b'}' => braces += 1,
            b']' => brackets += 1,
            b'{' if braces > 0 => braces -= 1,
            b'[' if brackets > 0 => brackets -= 1,
            b'{' | b'[' => {
                open = Some(i);
                break;
            }
            b'\n' if region.get(i + 1) == Some(&b'\n') => break,
            _ => {}
        }
    }
    let Some(command) = open.and_then(|open| command_before(region, open)) else {
        return false;
    };
    let lower = command.to_ascii_lowercase();
    lower.ends_with(b"ref") || lower.windows(4).any(|w| w == b"cite")
}

/// Where `\\label{name}` sits inside the body of a listing environment that
/// can escape to LaTeX. `verbatim` and `comment` bodies cannot, and a
/// `\\label` there declares nothing.
fn label_in_a_listing_body(bytes: &[u8], name: &[u8]) -> Option<crate::source::Span> {
    const ESCAPING: &[&[u8]] = &[b"lstlisting", b"minted", b"Verbatim"];
    let needle = [b"\\label{".as_slice(), name, b"}"].concat();
    crate::scanner::scan(bytes).into_iter().find_map(|piece| {
        let crate::scanner::Piece::Excluded(span) = piece else {
            return None;
        };
        let region = &bytes[span.start()..span.end()];
        let environment = region.strip_prefix(b"\\begin{")?;
        if !ESCAPING.iter().any(|known| {
            environment.starts_with(known) && environment.get(known.len()) == Some(&b'}')
        }) {
            return None;
        }
        let at = region
            .windows(needle.len())
            .position(|window| window == needle)?;
        Some(crate::source::Span::new(
            u32::try_from(span.start() + at).unwrap_or(u32::MAX),
            u32::try_from(span.start() + at + needle.len()).unwrap_or(u32::MAX),
        ))
    })
}

/// The command that takes `{name}` as an argument in `bytes[start..end]`,
/// with the span of that argument, unless it is a reference or citation
/// command: `\\ref{x}` and `\\cite{x}` use a name and declare nothing.
fn carrier_in(
    bytes: &[u8],
    start: usize,
    end: usize,
    name: &[u8],
) -> Option<(String, crate::source::Span)> {
    let region = &bytes[start..end];
    let mut from = 0usize;
    while let Some(hit) = region[from..]
        .windows(name.len() + 2)
        .position(|w| w[0] == b'{' && w[w.len() - 1] == b'}' && &w[1..w.len() - 1] == name)
        .map(|at| from + at)
    {
        from = hit + 1;
        let Some(command) = command_before(region, hit) else {
            continue;
        };
        let lower = command.to_ascii_lowercase();
        if lower.ends_with(b"ref") || lower.windows(4).any(|w| w == b"cite") {
            continue;
        }
        return Some((
            format!("\\{}", String::from_utf8_lossy(command)),
            crate::source::Span::new(
                u32::try_from(start + hit).unwrap_or(u32::MAX),
                u32::try_from(start + hit + name.len() + 2).unwrap_or(u32::MAX),
            ),
        ));
    }
    None
}

/// The control word whose argument list holds the group opening at `open`:
/// walks back over the earlier `{…}` and `[…]` arguments of the same call.
fn command_before(region: &[u8], open: usize) -> Option<&[u8]> {
    let mut at = open;
    for _ in 0..8 {
        while at > 0 && matches!(region[at - 1], b' ' | b'\t') {
            at -= 1;
        }
        let (close, opener) = match region.get(at.checked_sub(1)?)? {
            b'}' => (b'}', b'{'),
            b']' => (b']', b'['),
            _ => break,
        };
        let mut depth = 0usize;
        let mut cursor = at;
        loop {
            cursor = cursor.checked_sub(1)?;
            if region[cursor] == close {
                depth += 1;
            } else if region[cursor] == opener {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
        }
        at = cursor;
    }
    let word_end = at;
    while at > 0 && region[at - 1].is_ascii_alphabetic() {
        at -= 1;
    }
    (at < word_end && at > 0 && region[at - 1] == b'\\').then(|| &region[at..word_end])
}

fn root_coverage(sources: &Sources, documents: &[crate::document::Document]) -> f64 {
    let mut total = 0.0;
    let mut checked = 0.0;
    for document in documents {
        let Some(source) = sources.get(document.source()) else {
            continue;
        };
        let bytes =
            f64::from(u32::try_from(source.bytes().len()).expect("source exceeds u32 addressing"));
        total += bytes;
        checked += document.coverage() * bytes;
    }
    if total == 0.0 { 1.0 } else { checked / total }
}

/// XT1023 for the constructs of every `.tex` file reached only through
/// `\input` or `\include`. `xtex build` lowers the root and what an
/// `@import` names, and copies such a file as it stands, constructs and all.
fn unlowered_files(
    sources: &Sources,
    documents: &[crate::document::Document],
    by_input: &BTreeSet<SourceId>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for document in documents {
        let tex = sources.get(document.source()).is_some_and(|file| {
            std::path::Path::new(file.name())
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("tex"))
        });
        if tex && by_input.contains(&document.source()) {
            crate::check::unlowered_file_diagnostics(sources, document, diagnostics);
        }
    }
}

/// Loads the files `id` reaches through `\input` and `\include`, pushing
/// each onto `pending` and recording it in `by_input`.
fn follow_latex_edges(
    loader: &impl SourceLoader,
    id: SourceId,
    sources: &mut Sources,
    (pending, by_input): (&mut Vec<SourceId>, &mut BTreeSet<SourceId>),
    unavailable: &mut Option<crate::labels::Unavailable>,
) -> Result<(), IoError> {
    let (edges, computed) = sources
        .get(id)
        .map(|source| latex_inventory_edges(source.bytes()))
        .unwrap_or_default();
    if computed {
        *unavailable = Some(crate::labels::Unavailable::UnreadableEdge);
    }
    for path in edges {
        match load_latex_edge(loader, &path, id, sources) {
            Ok(included) => {
                by_input.insert(included);
                pending.push(included);
            }
            Err(error @ IoError::TooLarge { .. }) => return Err(error),
            Err(_) => *unavailable = Some(crate::labels::Unavailable::UnreadableEdge),
        }
    }
    Ok(())
}

/// Loads a `\include`/`\input` target, trying `.tex` then `.xtex`.
///
/// # Errors
///
/// Returns [`IoError`] when neither spelling can be loaded.
pub fn load_latex_edge(
    loader: &impl SourceLoader,
    path: &str,
    relative_to: SourceId,
    sources: &mut Sources,
) -> Result<SourceId, IoError> {
    // An extension is a dot in the final component. `Path` semantics are a
    // host notion; names here are logical.
    let final_component = path.rsplit('/').next().unwrap_or(path);
    if final_component.contains('.') {
        return loader.load(path, Some(relative_to), sources);
    }
    match loader.load(&format!("{path}.tex"), Some(relative_to), sources) {
        Ok(id) => Ok(id),
        Err(IoError::NotFound { .. }) => {
            loader.load(&format!("{path}.xtex"), Some(relative_to), sources)
        }
        Err(error) => Err(error),
    }
}

fn latex_inventory_edges(bytes: &[u8]) -> (Vec<String>, bool) {
    let mut edges = Vec::new();
    let mut computed = false;
    for span in crate::scanner::readable_for(bytes, &["include", "input"]) {
        let region = &bytes[span.start()..span.end()];
        computed |= collect_latex_edges(region, &mut edges);
    }
    (edges, computed)
}

fn collect_latex_edges(mut region: &[u8], edges: &mut Vec<String>) -> bool {
    let mut computed = false;
    while let Some(at) = region.windows(2).position(|window| window == b"\\i") {
        region = &region[at..];
        let command_len = if region.starts_with(b"\\include") {
            b"\\include".len()
        } else if region.starts_with(b"\\input") {
            b"\\input".len()
        } else {
            region = &region[2..];
            continue;
        };
        if region
            .get(command_len)
            .is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'@')
        {
            region = &region[command_len..];
            continue;
        }
        let rest = &region[command_len..];
        let whitespace = rest
            .iter()
            .position(|byte| !byte.is_ascii_whitespace())
            .unwrap_or(rest.len());
        let rest = &rest[whitespace..];
        let Some(body) = rest.strip_prefix(b"{") else {
            computed = true;
            region = rest;
            continue;
        };
        let Some(close) = body.iter().position(|byte| *byte == b'}') else {
            return true;
        };
        let path = &body[..close];
        if path
            .iter()
            .any(|byte| matches!(byte, b'\\' | b'{' | b'}' | b'#'))
        {
            computed = true;
        } else if let Ok(path) = std::str::from_utf8(path) {
            let path = path.trim();
            if path.is_empty() {
                computed = true;
            } else {
                edges.push(path.to_owned());
            }
        } else {
            computed = true;
        }
        region = &body[close + 1..];
    }
    computed
}

/// The literal path inside an `@import`, when it is one.
#[must_use]
pub fn literal_import(
    sources: &Sources,
    source: SourceId,
    span: crate::source::Span,
) -> Option<String> {
    let bytes = sources.get(source)?.slice(span)?;
    let first = bytes.iter().position(|byte| *byte == b'"')?;
    let last = bytes.iter().rposition(|byte| *byte == b'"')?;
    (last > first)
        .then(|| String::from_utf8(bytes[first + 1..last].to_vec()).ok())
        .flatten()
}

/// Merges every document into one table, after all are loaded: a file
/// imported after `\appendix` begins in the appendices, and only its
/// importer can say so.
fn merge_all(table: &mut SymbolTable, sources: &Sources, documents: &[crate::document::Document]) {
    let in_appendix = appendix_flags(sources, documents);
    for document in documents {
        table.merge_from(sources, document, in_appendix.contains(&document.source()));
    }
}

/// The documents that begin inside the appendices: those imported after
/// `\appendix` in their importer, or by a document that itself began there.
///
/// `documents` are in load order, importer before imported, so one pass
/// settles every file. An import is matched to its document by the
/// root-relative name the loader gave it — the importer's directory joined
/// with the literal path — and a path that matches nothing (a computed one,
/// or one that failed to load) marks nothing.
#[must_use]
pub fn appendix_flags(
    sources: &Sources,
    documents: &[crate::document::Document],
) -> BTreeSet<SourceId> {
    let mut flagged = BTreeSet::new();
    for document in documents {
        let id = document.source();
        let Some(source) = sources.get(id) else {
            continue;
        };
        let switch = if flagged.contains(&id) {
            Some(0)
        } else {
            crate::symbols::appendix_switch_at(source.bytes())
        };
        let Some(switch) = switch else {
            continue;
        };
        let directory = source
            .name()
            .rfind('/')
            .map_or("", |slash| &source.name()[..=slash]);
        let mut after = Vec::new();
        document.walk(|node| {
            if let Node::Construct {
                kind: EntryToken::Import,
                span,
                ..
            } = node
                && span.start() > switch
                && let Some(path) = literal_import(sources, id, *span)
            {
                after.push(format!("{directory}{path}"));
            }
        });
        for name in after {
            if let Some(imported) = sources.iter().find(|s| s.name() == name) {
                flagged.insert(imported.id());
            }
        }
    }
    flagged
}

fn merge_declared(target: &mut Declared, found: Declared) {
    target.resources.extend(found.resources);
    target.inline_keys.extend(found.inline_keys);
    target.computed = target.computed.or(found.computed);
    target.embedded.extend(found.embedded);
    target.biblatex |= found.biblatex;
}

pub(crate) fn bibliography_advisory(
    table: &SymbolTable,
    bibliography: &Bibliography,
) -> Option<Diagnostic> {
    let Bibliography::Unavailable(reason) = bibliography else {
        return None;
    };
    let (_, citation) = table.citations().next()?;
    Some(Diagnostic {
        code: "XT2001",
        entity: EntityClass::Citation,
        name: None,
        source: citation.payload.source,
        span: citation.payload.span,
        message: format!("citation checking unavailable: {}", reason.reason()),
        related: Vec::new(),
        severity: Severity::Advisory,
        blame: Blame::Unresolved,
    })
}

/// One inventory for a whole document root.
///
/// Complete or unavailable, never partial: a subset that looks complete turns
/// every name it missed into a false "not declared", which is the failure this
/// whole inventory exists to prevent.
fn root_inventory(
    labels: BTreeMap<String, crate::source::Span>,
    unavailable: Option<crate::labels::Unavailable>,
) -> crate::labels::Inventory {
    match unavailable {
        Some(reason) => crate::labels::Inventory::Unavailable(reason),
        None => crate::labels::Inventory::Complete(labels),
    }
}

/// Loads a root and its transitive `@import`s, keeping each parsed document.
///
/// This is the traversal `xtex rename` has always used — imports only, not
/// the author's `\include` edges, because a rename rewrites `.xtex`
/// constructs and transported LaTeX is never rewritten. Returns each
/// source's resolved name beside its id, because a caller that writes files
/// must write to the name that actually resolved, not the one requested.
///
/// # Errors
///
/// Returns [`IoError`] when the root or any import cannot be loaded.
#[allow(clippy::type_complexity)]
pub fn load_imports(
    loader: &impl SourceLoader,
    root: &str,
) -> Result<
    (
        Sources,
        Vec<crate::document::Document>,
        Vec<(SourceId, String)>,
    ),
    IoError,
> {
    let mut sources = Sources::new();
    let mut documents = Vec::new();
    let mut names = Vec::new();
    let mut pending = vec![(root.to_owned(), None)];
    let mut seen = BTreeSet::new();
    while let Some((name, parent)) = pending.pop() {
        if !seen.insert(name.clone()) {
            continue;
        }
        let id = loader.load(&name, parent, &mut sources)?;
        let document = parse(&sources, id);
        let mut imports = Vec::new();
        document.walk(|node| {
            if let Node::Construct {
                kind: EntryToken::Import,
                span,
                ..
            } = node
                && let Some(path) = literal_import(&sources, id, *span)
            {
                imports.push(path);
            }
        });
        for path in imports {
            pending.push((path, Some(id)));
        }
        let resolved = sources
            .get(id)
            .map_or_else(|| name.clone(), |source| source.name().to_owned());
        names.push((id, resolved));
        documents.push(document);
    }
    Ok((sources, documents, names))
}

/// A project loaded for positional queries: hover, completion, definition.
pub struct Analysed {
    /// Every reachable source.
    pub sources: Sources,
    /// Every parsed document, root first.
    pub documents: Vec<crate::document::Document>,
    /// Resolved name beside each id, in traversal order, root first.
    pub names: Vec<(SourceId, String)>,
    /// One table merged across the whole project, because a name declared in
    /// an imported file answers a query made in the root.
    pub table: SymbolTable,
}

/// Loads a root and its imports and merges one symbol table over them.
///
/// # Errors
///
/// Returns [`IoError`] when the root or any import cannot be loaded.
pub fn analyse(loader: &impl SourceLoader, root: &str) -> Result<Analysed, IoError> {
    let (sources, documents, names) = load_imports(loader, root)?;
    let mut table = SymbolTable::new();
    merge_all(&mut table, &sources, &documents);
    Ok(Analysed {
        sources,
        documents,
        names,
        table,
    })
}

#[cfg(test)]
mod appendix_tests {
    use super::*;
    use crate::io::Memory;

    fn codes(files: &[(&str, &str)]) -> Vec<String> {
        let mut store = Memory::new();
        for (name, text) in files {
            store = store.with_input(*name, text.as_bytes().to_vec());
        }
        let (_, diagnostics, _, _) =
            check_project(&store, "main.xtex", crate::symbols::PrefixMap::default())
                .expect("loads");
        diagnostics
            .iter()
            .map(|d| format!("{} {}", d.code, d.name.as_deref().unwrap_or("-")))
            .collect()
    }

    #[test]
    fn a_figure_resolves_its_image_from_the_root_as_tex_does() {
        // A figure in an imported file naming its image the way the root
        // does. TeX searches from the main document's directory, whatever
        // file the command sits in, so this compiles — and the check used to
        // report the image missing, because it only looked beside the file
        // that wrote it. That made moving a figure block into a
        // subdirectory impossible (#198).
        let found = codes(&[
            (
                "main.xtex",
                "\\documentclass{article}\n\\begin{document}\n@import(\"sections/body.xtex\")\n\\end{document}\n",
            ),
            (
                "sections/body.xtex",
                "\\figure(fig:x) {\n  src = \"figures/x.pdf\"\n  caption = {A}\n}\n",
            ),
            ("figures/x.pdf", ""),
        ]);
        assert!(
            !found.iter().any(|code| code.starts_with("XT1006")),
            "the image resolves from the root: {found:?}"
        );
    }

    #[test]
    fn a_key_only_the_shipped_bbl_defines_is_an_advisory_and_one_in_neither_stays_an_error() {
        // arXiv 2101.00027: `bibliotik` is in the-pile.bbl and not in the
        // .bib. LaTeX prints it; the check refused the build (#223).
        let main = "\\documentclass{article}\n\\begin{document}\n@cite(present) @cite(onlybbl) @cite(nowhere)\n\\bibliography{refs}\n\\end{document}\n";
        let bib = "@article{present, title={A}, author={B}, year={2020}}\n";
        let bbl = "\\begin{thebibliography}{1}\n\\bibitem{present} B.\n\\bibitem[{Presser(2020)}]{onlybbl} P.\n\\end{thebibliography}\n";
        let with = codes(&[("main.xtex", main), ("refs.bib", bib), ("main.bbl", bbl)]);
        assert_eq!(with, ["XT2003 onlybbl", "XT1005 nowhere"], "{with:?}");

        // Without the .bbl there is no evidence the key prints.
        let without = codes(&[("main.xtex", main), ("refs.bib", bib)]);
        assert_eq!(without, ["XT1005 onlybbl", "XT1005 nowhere"], "{without:?}");
    }

    #[test]
    fn an_id_that_collides_with_a_source_label_is_an_error_at_the_id() {
        // Grammar §4. LaTeX warns that the label is multiply defined and
        // picks one; the `@id` asked for the name to be unique (#227).
        let collide = "\\documentclass{article}\n\\begin{document}\n\\section{A}@id(sec:a)\n\\section{B}\\label{sec:a}\nSee @ref(sec:a).\n\\end{document}\n";
        assert_eq!(codes(&[("main.xtex", collide)]), ["XT1001 sec:a"]);

        // A different name, or the same name only as a plain label, is no collision.
        let apart = "\\documentclass{article}\n\\begin{document}\n\\section{A}@id(sec:a)\n\\section{B}\\label{sec:b}\n\\section{C}\\label{sec:c}\n\\section{D}\\label{sec:c}\nSee @ref(sec:a), @ref(sec:b) and @ref(sec:c).\n\\end{document}\n";
        assert_eq!(codes(&[("main.xtex", apart)]), [] as [String; 0]);
    }

    #[test]
    fn a_name_another_command_carries_is_an_advisory_and_one_found_nowhere_stays_an_error() {
        // Round 2: `\\Label` as an alias of `\\label` (arXiv 2302.06905),
        // algorithm2e's `\\nllabel` (arXiv 1710.05368), and a macro that takes
        // the name second (#235). `ghost` is only ever referred to and cited.
        let main = "\\documentclass{article}\n\\def\\Label{\\label}\n\\begin{document}\n\\section{Setting}\\Label{S2}\n\\begin{enumerate}\\item x \\nllabel{l1} \\item[\\tagged{H}{h1}] y\\end{enumerate}\nSee @ref(S2), @ref(l1), @ref(h1), @ref(ghost), \\ref{ghost}, \\cite{ghost}.\n\\end{document}\n";
        assert_eq!(
            codes(&[("main.xtex", main)]),
            ["XT2004 S2", "XT2004 l1", "XT2004 h1", "XT1003 ghost"]
        );
    }

    #[test]
    fn a_label_escaped_in_a_listing_body_is_an_advisory_and_one_in_a_comment_body_is_not() {
        // arXiv 1909.02852 labels lines of code under `escapechar=@` (#237).
        // A `comment` or `verbatim` body cannot escape: `ghost` stays an error.
        let main = "\\documentclass{article}\n\\begin{document}\nLine @ref(line:a) and @ref(ghost).\n\\begin{lstlisting}\nx = 1 @\\label{line:a}@\n\\end{lstlisting}\n\\begin{comment}\n\\label{ghost}\n\\end{comment}\n\\begin{verbatim}\n\\label{ghost}\n\\end{verbatim}\n\\end{document}\n";
        assert_eq!(
            codes(&[("main.xtex", main)]),
            ["XT2004 line:a", "XT1003 ghost"]
        );
    }

    #[test]
    fn a_renamed_float_name_silences_the_prose_word_for_that_class_only() {
        // arXiv 1505.06440 (#242): figures renamed "Supplemental Table".
        let body = "\\begin{document}\n\\begin{figure}\\caption{S}@id(suptab1)\\end{figure}\n\\begin{table}\\caption{T}@id(tab:t)\\end{table}\nSupplemental Table~@ref(suptab1) and Figure~@ref(tab:t).\n\\end{document}\n";
        let renamed = format!(
            "\\documentclass{{article}}\n\\renewcommand{{\\figurename}}{{Supplemental Table}}\n{body}"
        );
        assert_eq!(codes(&[("main.xtex", renamed.as_str())]), ["XT1020 tab:t"]);

        // The vocabulary's own word, or a redefinition in a comment, renames nothing.
        let own = format!(
            "\\documentclass{{article}}\n\\renewcommand{{\\figurename}}{{Fig.}}\n% \\renewcommand{{\\figurename}}{{Scheme}}\n{body}"
        );
        assert_eq!(
            codes(&[("main.xtex", own.as_str())]),
            ["XT1020 suptab1", "XT1020 tab:t"]
        );
    }

    #[test]
    fn a_key_that_differs_in_case_is_an_advisory_under_bibtex_and_an_error_under_biblatex() {
        // arXiv 2410.14383 (#245). BibTeX prints the citation; Biber does not.
        let bib = "@article{keyMultirobot2023, title={A}, author={B}, year={2023}}\n";
        let bibtex = "\\documentclass{article}\n\\begin{document}\n@cite(keyMultiRobot2023) @cite(nowhere)\n\\bibliography{refs}\n\\end{document}\n";
        assert_eq!(
            codes(&[("main.xtex", bibtex), ("refs.bib", bib)]),
            ["XT2005 keyMultiRobot2023", "XT1005 nowhere"]
        );
        // Entries written in the document are matched by LaTeX, exactly.
        let by_hand = "\\documentclass{article}\n\\begin{document}\n@cite(Lounesto)\n\\begin{thebibliography}{1}\n\\bibitem{lounesto} P.\n\\end{thebibliography}\n\\end{document}\n";
        assert_eq!(codes(&[("main.xtex", by_hand)]), ["XT1005 Lounesto"]);
        let biblatex = "\\documentclass{article}\n\\addbibresource{refs.bib}\n\\begin{document}\n@cite(keyMultiRobot2023)\n\\end{document}\n";
        assert_eq!(
            codes(&[("main.xtex", biblatex), ("refs.bib", bib)]),
            ["XT1005 keyMultiRobot2023"]
        );
    }

    #[test]
    fn a_revision_is_checked_as_the_final_view_carries_it() {
        let check = |text: &str| codes(&[("main.xtex", text)]);
        let none: [String; 0] = [];
        // What the final view drops declares nothing: LaTeX would print "??".
        assert_eq!(
            check("@del(c1) {\\section{Old}@id(sec:gone) text}\nSection~@ref(sec:gone)\n"),
            ["XT1003 sec:gone"]
        );
        assert_eq!(
            check("@sub(c1) {\\section{A}@id(sec:a) -> \\section{B}}\nSection~@ref(sec:a)\n"),
            ["XT1003 sec:a"]
        );
        assert_eq!(
            check("@del(c1) {\\section{Old}\\label{sec:gone}}\nSection~@ref(sec:gone)\n"),
            ["XT1003 sec:gone"]
        );
        // A name on both halves, and a section moved, are declared once.
        assert_eq!(
            check(
                "@sub(c1) {\\section{Old}@id(sec:a) -> \\section{New}@id(sec:a)}\nSection~@ref(sec:a)\n"
            ),
            none
        );
        assert_eq!(
            check(
                "@del(c1) {\\section{M}@id(sec:m)}\nText.\n@add(c2) {\\section{M}@id(sec:m)}\nSection~@ref(sec:m)\n"
            ),
            none
        );
        // What the final view drops demands nothing.
        assert_eq!(check("@del(c1) {see Section~@ref(sec:nowhere)}\n"), none);
        assert_eq!(
            check("Text @add(c1) {more}.\n@note(n1, on = c1) {compare @ref(sec:nowhere)}\n"),
            none
        );
        // What it keeps is read as the text around it, a `\\label` included.
        assert_eq!(
            check("@add(c1) {\\section{New}\\label{sec:new} text}\nSection~@ref(sec:new)\n"),
            none
        );
        assert_eq!(
            check(
                "@sub(c1) {\\section{A}\\label{sec:a} -> \\section{A2}\\label{sec:a}}\nSection~@ref(sec:a)\n"
            ),
            none
        );
        assert_eq!(
            check("@add(c1) {see Section~@ref(sec:nowhere)}\n"),
            ["XT1003 sec:nowhere"]
        );
    }

    #[test]
    fn a_field_of_a_typed_block_is_read_as_the_float_it_lowers_to() {
        let check = |text: &str| codes(&[("main.xtex", text), ("a.png", "PNG")]);
        let none: [String; 0] = [];
        // A `\\label` in the caption declares its name, as in `\\caption{…}`.
        assert_eq!(
            check(
                "\\figure(fig:f) { src = \"a.png\" caption = {A plot \\label{fig:y}} }\nFigure~@ref(fig:y)\n"
            ),
            none
        );
        // An `@id` there is in a figure, written as a block or as the float.
        assert_eq!(
            check("\\figure(fig:f) { src = \"a.png\" caption = {A plot @id(y)} }\nTable~@ref(y)\n"),
            ["XT1020 y"]
        );
        assert_eq!(
            check("\\begin{figure}\\caption{A plot @id(y)}\\end{figure}\nTable~@ref(y)\n"),
            ["XT1020 y"]
        );
        assert_eq!(
            check(
                "\\figure(fig:f) { src = \"a.png\" caption = {A plot @id(y)} }\nFigure~@ref(y)\n"
            ),
            none
        );
    }

    #[test]
    fn a_bundle_with_the_bbl_and_no_bib_is_checked_against_the_bbl() {
        let main = "\\documentclass{article}\n\\begin{document}\n@cite(knuth1984) @cite(ghost) @cite(Lamport1994)\n\\bibliography{refs}\n\\end{document}\n";
        let bbl = "\\begin{thebibliography}{2}\n\\bibitem{knuth1984} D. Knuth.\n\\bibitem[Lamport(1994)]{lamport1994} L. Lamport.\n\\end{thebibliography}\n";
        // The `.bbl` is the bibliography of the document as it builds. LaTeX
        // matches its keys exactly, so a difference of case is a miss too.
        assert_eq!(
            codes(&[("main.xtex", main), ("main.bbl", bbl)]),
            ["XT1005 ghost", "XT1005 Lamport1994"]
        );
        // A label may hold a `]` inside braces, and the key may stand on the
        // line after a `%`: ACM's style writes both.
        let acm = "\\begin{thebibliography}{1}\n\\bibitem[\\protect\\citeauthoryear{Abowd}{Abowd}{[n.\n  d.]}]%\n        {knuth1984}\nD. Knuth.\n\\bibitem[Lamport(1994)]%\n        {lamport1994}\nL. Lamport.\n\\end{thebibliography}\n";
        assert_eq!(
            codes(&[("main.xtex", main), ("main.bbl", acm)]),
            ["XT1005 ghost", "XT1005 Lamport1994"]
        );
        // The same list pasted into the document is read the same way.
        let pasted = main.replace("\\bibliography{refs}\n", acm);
        assert_eq!(
            codes(&[("main.xtex", &pasted)]),
            ["XT1005 ghost", "XT1005 Lamport1994"]
        );
        // No declaration the scanner reads, and the `.bbl` shipped.
        let undeclared = main.replace(
            "\\bibliography{refs}\n",
            "\\iffalse\\bibliography{refs}\\fi\n",
        );
        assert_eq!(
            codes(&[("main.xtex", &undeclared), ("main.bbl", bbl)]),
            ["XT1005 ghost", "XT1005 Lamport1994"]
        );
        // With neither file nothing can be judged, as before.
        let judged: Vec<String> = codes(&[("main.xtex", main)])
            .into_iter()
            .filter(|code| code.starts_with("XT1005"))
            .collect();
        assert_eq!(judged, [] as [String; 0]);
        // With the `.bib` there, the `.bbl` only softens, as before (#223).
        let bib = "@book{knuth1984, title={T}}\n";
        assert_eq!(
            codes(&[("main.xtex", main), ("refs.bib", bib), ("main.bbl", bbl)]),
            ["XT1005 ghost", "XT1005 Lamport1994"]
        );
    }

    #[test]
    fn a_construct_in_a_tex_file_reached_by_input_is_an_error() {
        // #287: `xtex build` lowers the root and what `@import` names, and
        // copies a file reached through `\\input` as it stands. The check read
        // its constructs, resolved them, and the page printed them as text.
        let main = "\\section{S}@id(sec:s)\n\\input{part}\n@import(\"other.xtex\")\n";
        let files = [
            ("main.xtex", main),
            ("part.tex", "See @ref(sec:s), and $@ref(sec:t)$.\n"),
            ("other.xtex", "See @ref(sec:s).\n"),
        ];
        assert_eq!(codes(&files), ["XT1023 ref", "XT1023 ref"]);
    }

    #[test]
    fn recognition_stopping_is_reported_where_a_construct_asked_for_a_check() {
        // PHILOSOPHY.md §6: with no construct, it is an observation about
        // plain LaTeX nobody asked for; with one, the inventory that check
        // reads stops at the same byte (#287).
        let plain = "\\catcode`\\~=13\nText \\label{x}.\n";
        let quiet = codes(&[("main.xtex", plain)]);
        assert!(quiet.is_empty(), "{quiet:?}");
        let annotated = "\\section{S}@id(sec:s)\n\\catcode`\\~=13\nText.\n";
        assert_eq!(codes(&[("main.xtex", annotated)]), ["XT2008 -"]);
    }

    #[test]
    fn a_percent_sign_in_a_url_is_not_a_comment() {
        // arXiv 2412.18030 (#261): entry two holds `%20` in the address of an
        // `\href`, and the entries after it were not read.
        let main = concat!(
            "\\documentclass{article}\n\\begin{document}\n",
            "@cite(one) @cite(three) @cite(four) @cite(ghost)\n\\section{S}@id(sec:s)\n",
            "\\begin{thebibliography}{9}\n\\bibitem{one} A.\n",
            "\\bibitem{two} B, \\href{https://example.org/A%20B.pdf}{\\em Title}.\n%\n",
            "\\bibitem{three} C, \\url{https://example.org/C%20D}.\n\\bibitem{four} D.\n",
            "\\end{thebibliography}\n",
            "Section~@ref(sec:s) and Section~@ref(sec:after).\n",
            "\\section{After}\\label{sec:after}\n\\end{document}\n",
        );
        assert_eq!(codes(&[("main.xtex", main)]), ["XT1005 ghost"]);
    }

    #[test]
    fn entries_written_in_a_file_that_was_not_read_to_its_end_are_not_a_bibliography() {
        // A group that never closes sends the rest of the file to quarantine.
        // The entries before it are a subset: no key is called missing.
        let main = "\\documentclass{article}\n\\begin{document}\n@cite(one) @cite(later)\n\\begin{thebibliography}{9}\n\\bibitem{one} A.\n\\mbox{never closed\n\\bibitem{later} B.\n\\end{thebibliography}\n\\end{document}\n";
        let found = codes(&[("main.xtex", main)]);
        assert!(
            !found.iter().any(|code| code.starts_with("XT1005")),
            "{found:?}"
        );
        assert!(
            found.iter().any(|code| code.starts_with("XT2001")),
            "{found:?}"
        );
    }

    #[test]
    fn a_name_an_external_document_declares_is_declared() {
        // arXiv 2305.00349 (#262): a paper and its web appendix, joined by xr.
        let aux = "\\relax \n\\newlabel{sec:proofs}{{A}{1}}\n\\newlabel{eq:bound}{{3}{2}}\n";
        let main = concat!(
            "\\documentclass{article}\n\\usepackage{xr}\n\\externaldocument{appendix}\n",
            "\\begin{document}\n\\section{S}@id(sec:s)\n",
            "Section~@ref(sec:proofs), @ref(eq:bound), Section~@ref(sec:s), @ref(sec:nowhere).\n",
            "\\end{document}\n",
        );
        assert_eq!(
            codes(&[("main.xtex", main), ("appendix.aux", aux)]),
            ["XT1003 sec:nowhere"]
        );
        // The prefix of the declaration is part of the name.
        let prefixed = main
            .replace(
                "\\externaldocument{appendix}",
                "\\externaldocument[A-]{appendix}",
            )
            .replace("@ref(sec:proofs)", "@ref(A-sec:proofs)");
        assert_eq!(
            codes(&[("main.xtex", &prefixed), ("appendix.aux", aux)]),
            ["XT1003 eq:bound", "XT1003 sec:nowhere"]
        );
        // Without the `.aux` nothing can be called absent.
        assert_eq!(
            codes(&[("main.xtex", main)]),
            ["XT2006 sec:proofs", "XT2006 eq:bound", "XT2006 sec:nowhere"]
        );
        // A local name that the other document also holds is declared once.
        let twice = "\\newlabel{sec:s}{{1}{1}}\n\\newlabel{sec:proofs}{{A}{1}}\n\\newlabel{eq:bound}{{3}{2}}\n";
        assert_eq!(
            codes(&[("main.xtex", main), ("appendix.aux", twice)]),
            ["XT1003 sec:nowhere"]
        );
    }

    #[test]
    fn an_annotated_reference_an_unavailable_inventory_leaves_unchecked_is_reported() {
        // #323: an `\\input` the check cannot open makes the label inventory
        // unavailable, and a `@ref` to a name no `@id` declares used to pass
        // with nothing said. It is reported as unchecked, and the exit code
        // stays 0.
        let main = concat!(
            "\\begin{document}\n\\section{S}@id(sec:s)\n",
            "\\input{missing}\n",
            "Section~@ref(sec:s) and Section~@ref(sec:elsewhere).\n",
            "\\end{document}\n",
        );
        assert_eq!(codes(&[("main.xtex", main)]), ["XT2009 sec:elsewhere"]);
        // With the file present the inventory is complete, and a name declared
        // nowhere is the error it always was.
        assert_eq!(
            codes(&[("main.xtex", main), ("missing.tex", "Text.\n")]),
            ["XT1003 sec:elsewhere"]
        );
        // A name the included file declares with `\\label` is declared.
        assert_eq!(
            codes(&[
                ("main.xtex", main),
                ("missing.tex", "\\section{E}\\label{sec:elsewhere}\n")
            ]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_label_in_the_argument_of_a_macro_that_discards_it_declares_nothing() {
        // arXiv 2212.14779 and 2006.01958 (#263): a passage switched off with
        // a macro whose body is empty still holds the label of the live one.
        let with = |definition: &str, call: &str| {
            [
                "\\documentclass{article}\n",
                definition,
                "\n\\begin{document}\n\\section{Live}@id(sec:live)\n",
                call,
                "{\\section{Old}\\label{sec:live} \\label{sec:only-there}}\n",
                "Section~@ref(sec:live) and Section~@ref(sec:only-there).\n\\end{document}\n",
            ]
            .concat()
        };
        for definition in [
            "\\newcommand{\\hide}[1]{}",
            "\\newcommand\\hide[1]{\\ignorespaces}",
            "\\long\\def\\hide#1{}",
        ] {
            assert_eq!(
                codes(&[("main.xtex", &with(definition, "\\hide"))]),
                ["XT1003 sec:only-there"],
                "{definition}"
            );
        }
        // A macro that uses its argument, and one the document does not
        // define, typeset it: the label is a second declaration.
        for definition in ["\\newcommand{\\hide}[1]{#1}", "\\newcommand{\\other}[1]{}"] {
            assert_eq!(
                codes(&[("main.xtex", &with(definition, "\\hide"))]),
                ["XT1001 sec:live"],
                "{definition}"
            );
        }
    }

    #[test]
    fn an_undeclared_name_is_an_error_only_when_it_is_written_nowhere_else() {
        let doc = |body: &str| {
            [
                "\\documentclass{article}\n\\begin{document}\n",
                body,
                "\n\\end{document}\n",
            ]
            .concat()
        };
        let check = |body: &str| codes(&[("main.xtex", &doc(body))]);
        // Declared by something the check does not read: each is a
        // construct one paper of the confirmation batch used (#265).
        for body in [
            "\\floatconts\n  {fig:x}\n  {\\caption{A}}\n  {\\includegraphics{a}}\nFigure~@ref(fig:x)",
            "\\lstinputlisting[caption=Solver, label={fig:x}]{solver.py}\nListing~@ref(fig:x)",
            "\\begin{axis}[legend to name=fig:x, xlabel=t]\\end{axis}\n@ref(fig:x)",
            "\\newcommand{\\mark}{\\label{fig:x}}\n\\section{S}\\mark\n@ref(fig:x)",
        ] {
            assert_eq!(check(body), ["XT2004 fig:x"], "{body}");
        }
        // Declared in a branch of a conditional the check does not decide
        // (arXiv 2212.04008 declares one table in each branch).
        for body in [
            "\\ifjournal\\begin{table}\\caption{A}\\label{fig:x}\\end{table}\\else\\begin{table*}\\caption{A}\\label{fig:x}\\end{table*}\\fi\n@ref(fig:x)",
            "\\iffalse old \\else\\section{S}\\label{fig:x}\\fi\n@ref(fig:x)",
        ] {
            assert_eq!(check(body), ["XT2004 fig:x"], "{body}");
        }
        // Written nowhere else: a typo, a label that was deleted or
        // commented out, a name only other references carry, a name that
        // is part of a longer one.
        for body in [
            "\\begin{table}\\caption{A}\\label{tab:tbl15}\\end{table}\nTable~@ref(tab:tab15)",
            "% \\label{sec:gone}\nSection~@ref(sec:gone)",
            "\\iffalse\\section{S}\\label{sec:gone}\\fi\nSection~@ref(sec:gone)",
            "\\ifjournal Long % \\label{sec:gone}\n\\else Short\\fi\nSection~@ref(sec:gone)",
            "See \\ref{sec:gone}, \\cref{sec:a,sec:gone} and \\hyperref[sec:gone]{there}; @ref(sec:gone)",
            "\\section{I}\\label{sec:gone-too}\n@ref(sec:gone)",
        ] {
            let found = check(body);
            assert_eq!(found.len(), 1, "{body}: {found:?}");
            assert!(found[0].starts_with("XT1003 "), "{body}: {found:?}");
        }
    }

    #[test]
    fn an_environment_that_takes_the_counter_hides_the_float_around_it() {
        let check = |body: &str| {
            codes(&[(
                "main.xtex",
                &[
                    "\\documentclass{article}\n\\begin{document}\n",
                    body,
                    "\n\\end{document}\n",
                ]
                .concat(),
            )])
        };
        let none: [String; 0] = [];
        // arXiv 2011.14965 (#266): an algorithm set inside a figure.
        let algorithm = "\\begin{figure}\\begin{algorithm2e}\\caption{A}@id(a:t)\\end{algorithm2e}\\end{figure}\n";
        assert_eq!(check(&[algorithm, "Algorithm~@ref(a:t)"].concat()), none);
        assert_eq!(
            check(&[algorithm, "Figure~@ref(a:t)"].concat()),
            ["XT1020 a:t"]
        );
        // arXiv 2011.10616: `floatrow` sets a table beside a figure in one
        // `figure`. An environment the list does not know gives no class.
        let row =
            "\\begin{figure}\\begin{floatrow}\\caption{T}@id(t)\\end{floatrow}\\end{figure}\n";
        assert_eq!(check(&[row, "Table~@ref(t)"].concat()), none);
        // The environments that leave the float's counter in charge.
        for inner in ["subfigure", "center", "minipage"] {
            let nested = format!(
                "\\begin{{figure}}\\begin{{{inner}}}\\caption{{F}}@id(f)\\end{{{inner}}}\\end{{figure}}\nTable~@ref(f)"
            );
            assert_eq!(check(&nested), ["XT1020 f"], "{inner}");
        }
    }

    #[test]
    fn an_environment_in_a_block_field_is_read_as_in_the_float_it_lowers_to() {
        let check = |body: &str| {
            codes(&[(
                "main.xtex",
                &[
                    "\\documentclass{article}\n\\begin{document}\n",
                    body,
                    "\n\\end{document}\n",
                ]
                .concat(),
            )])
        };
        let none: [String; 0] = [];
        // #279: the block, and the `table` float it lowers to with the
        // `@id` kept, give `a:one` one class.
        let block = "\\table(tab:t) { caption = {T} body = {\\begin{algorithm}[H]\\caption{A}@id(a:one)\\end{algorithm}} }\n";
        let written = "\\begin{table}\\centering\\caption{T}\\begin{algorithm}[H]\\caption{A}@id(a:one)\\end{algorithm}\\label{tab:t}\\end{table}\n";
        for float in [block, written] {
            assert_eq!(
                check(&[float, "Algorithm~@ref(a:one)"].concat()),
                none,
                "{float}"
            );
            assert_eq!(
                check(&[float, "Table~@ref(a:one)"].concat()),
                ["XT1020 a:one"],
                "{float}"
            );
        }
        // A transparent environment leaves the block's class; one the rule
        // does not know gives the unknown type.
        let through = "\\table(tab:t) { caption = {T} body = {\\begin{center}x @id(t:in)\\end{center}} }\nFigure~@ref(t:in)";
        assert_eq!(check(through), ["XT1020 t:in"]);
        let unknown = "\\table(tab:t) { caption = {T} body = {\\begin{floatrow}\\caption{L}@id(t:in)\\end{floatrow}} }\nFigure~@ref(t:in)";
        assert_eq!(check(unknown), none);
    }

    #[test]
    fn an_environment_the_document_switches_off_declares_and_demands_nothing() {
        // arXiv 2104.13795 (#269): the long version's citation and label sit
        // in an environment `\excludeversion` switches off.
        let doc = |preamble: &str, body: &str| {
            [
                "\\documentclass{article}\n",
                preamble,
                "\n\\begin{document}\n",
                body,
                "\n\\bibliography{refs}\n\\end{document}\n",
            ]
            .concat()
        };
        let check = |preamble: &str, body: &str| {
            codes(&[
                ("main.xtex", &doc(preamble, body)),
                ("refs.bib", "@article{kept, title={T}}\n"),
            ])
        };
        let none: [String; 0] = [];
        let long = "\\begin{LONG}\nSee @cite(gone) and \\section{Proofs}@id(sec:proofs)\n\\end{LONG}\n@cite(kept)";
        for switch in ["\\excludeversion{LONG}", "\\excludecomment{LONG}"] {
            assert_eq!(check(switch, long), none, "{switch}");
            // What the switched-off body declares is declared nowhere.
            let found = check(switch, &[long, " Section~@ref(sec:proofs)"].concat());
            assert_eq!(found, ["XT1003 sec:proofs"], "{switch}");
        }
        // Not switched off, or switched on as well: read as content.
        for switch in ["", "\\excludeversion{LONG}\\includeversion{LONG}"] {
            assert_eq!(check(switch, long), ["XT1005 gone"], "{switch}");
        }
    }

    #[test]
    fn a_label_after_an_id_in_one_display_is_read() {
        // #270: the piece after the `@id` carries no opening delimiter, and
        // the `\label` in it was not read. Annotating one name of two made
        // the check refuse a document it accepted before.
        let check = |display: &str| {
            codes(&[(
                "main.xtex",
                &[
                    "\\documentclass{article}\n\\begin{document}\n",
                    display,
                    "\nSee @ref(eq:c) and @ref(eq:d).\n\\end{document}\n",
                ]
                .concat(),
            )])
        };
        let none: [String; 0] = [];
        for display in [
            "\\[ c @id(eq:c) + d \\label{eq:d} \\]",
            "$$ c @id(eq:c) + d \\label{eq:d} $$",
            "\\[ c \\label{eq:c} + d @id(eq:d) \\]",
            "\\[ a @id(eq:m) + c \\label{eq:c} @id(eq:n) + d \\label{eq:d} \\]",
        ] {
            assert_eq!(check(display), none, "{display}");
        }
        // The walk ends where the display does: a comment after it is not
        // part of the body.
        let found = check("$$ c @id(eq:c) $$ text\n% \\label{eq:d}");
        assert_eq!(found, ["XT1003 eq:d"]);
    }

    #[test]
    fn a_figure_whose_image_is_nowhere_still_reports_it() {
        // The fix accepts more, never everything: a name that resolves from
        // neither place is still the missing file it always was.
        let found = codes(&[
            (
                "main.xtex",
                "\\documentclass{article}\n\\begin{document}\n@import(\"sections/body.xtex\")\n\\end{document}\n",
            ),
            (
                "sections/body.xtex",
                "\\figure(fig:x) {\n  src = \"figures/ghost.pdf\"\n  caption = {A}\n}\n",
            ),
            ("figures/x.pdf", ""),
        ]);
        assert!(
            found.iter().any(|code| code.starts_with("XT1006")),
            "a genuinely missing image is still reported: {found:?}"
        );
    }

    #[test]
    fn a_file_imported_after_the_appendix_switch_declares_appendices() {
        // The corpus shape: `\appendix` in the root, the appendices in their
        // own files, `app:` labels on their sections. Correct, and it must
        // check clean.
        let after = codes(&[
            (
                "main.xtex",
                "\\section{A}@id(sec:a)\n\\appendix\n@import(\"back/app.xtex\")\n@ref(app:b) @ref(app:c)\n",
            ),
            (
                "back/app.xtex",
                "\\section{B}@id(app:b)\n@import(\"more.xtex\")\n",
            ),
            ("back/more.xtex", "\\subsection{C}@id(app:c)\n"),
        ]);
        assert!(after.is_empty(), "{after:?}");

        // The classes are what the switch says, which the figure prefix
        // shows: it contradicts an appendix after the switch and a section
        // before it alike, while `app:` on either is one family.
        let classes = codes(&[
            (
                "main.xtex",
                "@import(\"front/b.xtex\")\n\\appendix\n@import(\"back/a.xtex\")\n@ref(fig:b) @ref(fig:a)\n",
            ),
            ("front/b.xtex", "\\section{B}@id(fig:b)\n"),
            ("back/a.xtex", "\\section{A}@id(fig:a)\n"),
        ]);
        assert_eq!(classes, ["XT2007 fig:b", "XT2007 fig:a"]);
    }
}

#[cfg(test)]
mod bibliography_advisory_tests {
    use super::*;
    use crate::bibliography::Unavailable;
    use crate::check::to_json;

    fn table(text: &str) -> (Sources, SymbolTable) {
        let mut sources = Sources::new();
        let id = sources.add("main.xtex", text.as_bytes().to_vec());
        let document = parse(&sources, id);
        let mut table = SymbolTable::new();
        table.merge(&sources, &document);
        (sources, table)
    }

    #[test]
    fn unreadable_bibliography_with_a_citation_is_an_advisory_in_json() {
        let (sources, table) = table("See @cite(knuth1984).");
        let bibliography = Bibliography::Unavailable(Unavailable::Unreadable {
            name: "refs.bib".to_owned(),
        });
        let advisory = bibliography_advisory(&table, &bibliography)
            .expect("the explicit citation requests bibliography checking");

        assert_eq!(advisory.severity, Severity::Advisory);
        assert_eq!(advisory.blame, Blame::Unresolved);
        assert_eq!(advisory.name, None, "the advisory is not about a key");
        let mut json = String::new();
        to_json(&sources, &[advisory], 1.0, &bibliography, &mut json);
        assert!(json.contains("\"severity\":\"advisory\""), "{json}");
        assert!(
            json.contains("citation checking unavailable: `refs.bib` could not be read"),
            "{json}"
        );
    }

    #[test]
    fn no_advisory_message_carries_a_derived_debug_spelling() {
        // The reader of this line is the author, not the compiler. Field names
        // and byte offsets belong in neither output form.
        let (_, table) = table("See @cite(knuth1984).");
        for reason in [
            Unavailable::NoneDeclared,
            Unavailable::ComputedPath {
                span: crate::source::Span::new(0, 1),
            },
            Unavailable::Unreadable {
                name: "refs.bib".to_owned(),
            },
            Unavailable::UnparsableEntry {
                name: "refs.bib".to_owned(),
                detail: "a value opened at line 3 is never closed".to_owned(),
            },
        ] {
            let message = bibliography_advisory(&table, &Bibliography::Unavailable(reason.clone()))
                .expect("the explicit citation requests bibliography checking")
                .message;
            for tell in ["{", "}", "Span", "start:", "name:"] {
                assert!(
                    !message.contains(tell),
                    "`{tell}` leaked into `{message}` from `{reason:?}`"
                );
            }
        }
    }

    #[test]
    fn unreadable_bibliography_without_a_citation_says_nothing() {
        // Declarations, references and a plain LaTeX `\cite` — every kind of
        // construct except the one that asks about a bibliography. Anchoring on
        // any of them would report an unreadable file at a document that never
        // asked, which is the invariant in `AGENTS.md` §4.
        let (_, table) = table(
            "@id(intro) here, @ref(intro) and @ref(absent).\n\\cite{knuth1984}\n\\bibliography{refs}",
        );
        let bibliography = Bibliography::Unavailable(Unavailable::Unreadable {
            name: "refs.bib".to_owned(),
        });

        assert!(bibliography_advisory(&table, &bibliography).is_none());
    }

    #[test]
    fn complete_bibliography_says_nothing() {
        let (_, table) = table("See @cite(knuth1984).");
        let bibliography = Bibliography::Complete(BTreeSet::from(["knuth1984".to_owned()]));

        assert!(bibliography_advisory(&table, &bibliography).is_none());
    }
}

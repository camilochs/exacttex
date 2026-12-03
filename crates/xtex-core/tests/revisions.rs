//! Revision views and identity behavior against the handwritten artifacts.

use std::fmt::Write;
use std::fs;
use std::path::Path;

use xtex_core::review::{
    Resolution, parse_sidecar, prune_sidecar, resolve, resolve_sidecar, validate,
};
use xtex_core::source::Sources;
use xtex_core::{RevisionView, emit_view, parse};

fn fixture(name: &str, file: &str) -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("tests/fixtures/revisions")
            .join(name)
            .join(file),
    )
    .unwrap()
}

#[test]
fn handwritten_revision_views_are_derived_exactly() {
    for name in [
        "01-inline-between-words-and-before-punctuation",
        "03-nested-constructs-inside-a-revision",
        "04-construct-inside-a-command-argument-in-a-revision",
        "05-substitution-with-arrows-at-depth",
        "08-properly-nested-revisions",
        "09-a-declaration-only-a-pending-addition-supplies",
        "10-a-declaration-a-pending-deletion-withdraws",
    ] {
        let input = fixture(name, "input.xtex");
        let mut sources = Sources::new();
        let id = sources.add("paper.xtex", input);
        let document = parse(&sources, id);
        for (view, expected) in [
            (RevisionView::Original, "original.tex"),
            (RevisionView::Final, "final.tex"),
        ] {
            let mut output = Vec::new();
            emit_view(&sources, &document, view, &mut output).unwrap();
            assert_eq!(output, fixture(name, expected), "{name} {view:?}");
        }
    }
}

#[test]
fn resolving_changes_preserves_the_bytes_around_them() {
    let input = b"before @sub(change:x) {old -> new} after";
    assert_eq!(
        resolve(input, "change:x", Resolution::Accept).unwrap().0,
        b"before new after"
    );
    assert_eq!(
        resolve(input, "change:x", Resolution::Reject).unwrap().0,
        b"before old after"
    );
}

#[test]
fn sidecar_identity_is_asymmetric() {
    let source = b"@add(change:x) {new}";
    let sidecar = parse_sidecar(b"version = 1\ndocument = \"paper.xtex\"\n").unwrap();
    assert_eq!(validate(source, &sidecar).unwrap().len(), 1);
    let orphan = parse_sidecar(b"version = 1\ndocument = \"paper.xtex\"\n[[revision]]\nid=\"gone\"\nkind=\"add\"\nauthor=\"r\"\nat=\"2026-08-29T00:00:00Z\"\n").unwrap();
    assert_eq!(validate(source, &orphan).unwrap_err().code, "XT1012");
}

#[test]
fn rejection_moves_attribution_and_removed_text_to_history() {
    let sidecar = b"version = 1\ndocument = \"paper.xtex\"\n\n[[revision]]\nid = \"change:x\"\nkind = \"add\"\nauthor = \"r\"\nat = \"2026-08-28T00:00:00Z\"\nmessage = \"Say \\\"why\\\".\"\n";
    let history = resolve_sidecar(
        sidecar,
        "change:x",
        Resolution::Reject,
        "editor",
        "2026-08-29T00:00:00Z",
        b"discarded",
    )
    .unwrap();
    // The record whole, then the decision under names of its own (#311).
    assert_eq!(
        String::from_utf8(history).unwrap(),
        "version = 1\ndocument = \"paper.xtex\"\n\n\n[[history]]\nid = \"change:x\"\nkind = \"add\"\nauthor = \"r\"\nat = \"2026-08-28T00:00:00Z\"\nmessage = \"Say \\\"why\\\".\"\nresolution = \"rejected\"\ndecided_by = \"editor\"\ndecided_at = \"2026-08-29T00:00:00Z\"\nremoved = \"discarded\"\n"
    );
}

#[test]
fn a_note_in_the_history_keeps_what_it_is_about() {
    let sidecar = b"version = 1\ndocument = \"paper.xtex\"\n[[revision]]\nid = \"n1\"\nkind = \"note\"\non = \"c1\"\nauthor = \"r\"\nat = \"2026-08-28T00:00:00Z\"\n";
    let history = resolve_sidecar(
        sidecar,
        "n1",
        Resolution::Accept,
        "editor",
        "2026-08-29T00:00:00Z",
        b"why",
    )
    .unwrap();
    assert!(String::from_utf8(history).unwrap().ends_with(
        "[[history]]\nid = \"n1\"\nkind = \"note\"\non = \"c1\"\nauthor = \"r\"\nat = \"2026-08-28T00:00:00Z\"\nresolution = \"accepted\"\ndecided_by = \"editor\"\ndecided_at = \"2026-08-29T00:00:00Z\"\nremoved = \"why\"\n"
    ));
}

/// After any decision the records match the source one to one: no record
/// without its construct, on which `xtex build` stops (XT1012), and no
/// construct without its record (#313).
#[test]
fn after_any_decision_every_record_has_its_construct_and_every_construct_its_record() {
    let source: &[u8] = b"A@add(c1) { b}@note(n1, on = c1) {why}@note(n2, on = n1) {so}. @del(c2) {x}@note(n3, on = c2) {y}";
    let mut records = String::from("version = 1\ndocument = \"paper.xtex\"\n");
    for (id, kind, on) in [
        ("c1", "add", ""),
        ("n1", "note", "c1"),
        ("n2", "note", "n1"),
        ("c2", "del", ""),
        ("n3", "note", "c2"),
    ] {
        write!(records, "[[revision]]\nid = \"{id}\"\nkind = \"{kind}\"\nauthor = \"r\"\nat = \"2026-08-28T00:00:00Z\"\n").unwrap();
        if !on.is_empty() {
            writeln!(records, "on = \"{on}\"").unwrap();
        }
    }
    let records = records.into_bytes();
    assert_eq!(
        validate(source, &parse_sidecar(&records).unwrap()),
        Ok(vec![])
    );
    for id in xtex_core::review::revision_ids(source) {
        for resolution in [Resolution::Accept, Resolution::Reject] {
            let (after, removed) = resolve(source, &id, resolution).unwrap();
            let decided = resolve_sidecar(
                &records,
                &id,
                resolution,
                "editor",
                "2026-08-29T00:00:00Z",
                &removed,
            )
            .unwrap();
            assert_eq!(
                validate(&after, &parse_sidecar(&decided).unwrap()),
                Ok(vec![]),
                "{id} {resolution:?}"
            );
        }
    }
}

#[test]
fn the_reader_skips_history_blocks_of_either_shape() {
    // Before #311 the decision was written as `by` and `at`.
    let sidecar = b"version = 1\ndocument = \"paper.xtex\"\n\n[[history]]\nid = \"c0\"\nkind = \"add\"\nresolution = \"accepted\"\nby = \"r\"\nat = \"2026-08-28T00:00:00Z\"\nremoved = \"\"\n\n[[history]]\nid = \"c1\"\nkind = \"note\"\non = \"c0\"\nauthor = \"r\"\nat = \"2026-08-28T00:00:00Z\"\nresolution = \"rejected\"\ndecided_by = \"e\"\ndecided_at = \"2026-08-29T00:00:00Z\"\nremoved = \"x\"\n\n[[revision]]\nid = \"c2\"\nkind = \"add\"\nauthor = \"r\"\nat = \"2026-08-28T00:00:00Z\"\n";
    let parsed = parse_sidecar(sidecar).unwrap();
    let ids: Vec<&str> = parsed.revisions.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["c2"]);
    assert_eq!(validate(b"@add(c2) {x}", &parsed).unwrap(), []);
}

#[test]
fn marked_packages_follow_the_document_class() {
    let mut sources = Sources::new();
    let id = sources.add(
        "paper.xtex",
        b"\\documentclass{article}\n\\begin{document}@add(c) {new}\\end{document}".as_slice(),
    );
    let document = parse(&sources, id);
    let mut output = Vec::new();
    emit_view(&sources, &document, RevisionView::Marked, &mut output).unwrap();
    assert!(output.starts_with(
        b"\\documentclass{article}\n\\usepackage{xcolor}\n\\usepackage[normalem]{ulem}\n"
    ));
}

#[test]
fn pruning_moves_only_orphan_records_to_history() {
    let sidecar = b"version=1\ndocument=\"paper.xtex\"\n[[revision]]\nid=\"gone\"\nkind=\"add\"\nauthor=\"r\"\nat=\"2026-08-28T00:00:00Z\"\n";
    let output = prune_sidecar(sidecar, b"plain", "editor", "2026-08-29T00:00:00Z").unwrap();
    let text = String::from_utf8(output).unwrap();
    assert!(!text.contains("[[revision]]"));
    assert!(
        text.contains("author = \"r\"\nat = \"2026-08-28T00:00:00Z\"\nresolution = \"pruned\""),
        "{text}"
    );
}

#[test]
fn marked_imports_target_the_distinct_marked_artifact() {
    let mut sources = Sources::new();
    let id = sources.add("paper.xtex", b"@import(\"part.xtex\")".as_slice());
    let document = parse(&sources, id);
    let mut output = Vec::new();
    emit_view(&sources, &document, RevisionView::Marked, &mut output).unwrap();
    assert!(output.ends_with(b"\\input{part.marked.tex}"));
}

#[test]
fn a_revision_inside_a_command_argument_is_a_real_revision() {
    // Found on a real book of a little over a hundred pages, 2026-08-31: a deletion proposed
    // on an author name
    // inside `\\author{…}` showed in the margin and could never be accepted —
    // `xtex revise` answered XT1012 "sidecar record has no construct", because
    // only the top level was scanned. Arguments are document content (see
    // `Piece::Arguments`), so a revision written there is a real revision.
    // The same reasoning fixed rename in #83.
    let text = b"\\author{@del(change:gabriela) {Gabriela Ochoa}, Camilo}\n".to_vec();

    let (rewritten, removed) =
        resolve(&text, "change:gabriela", Resolution::Accept).expect("the construct is found");
    assert_eq!(
        String::from_utf8_lossy(&rewritten),
        "\\author{, Camilo}\n",
        "accepting a deletion removes the payload where it stands"
    );
    assert_eq!(String::from_utf8_lossy(&removed), "Gabriela Ochoa");
}

#[test]
fn recognition_and_emission_agree_about_where_a_document_carries_text() {
    // One rule decides both: `TEXT_MANDATORY_COMMANDS`. When the two paths
    // disagreed, a proposed deletion of an author name could be accepted in
    // the margin AND printed into the PDF as `@del(change:…)` — the author
    // saw both on 2026-08-31.
    let prose: [(&str, &[u8], &[u8]); 6] = [
        (
            "prosa suelta",
            b"Texto @del(a:one) {fuera} normal.\n",
            b"Texto  normal.\n",
        ),
        (
            "el titulo",
            b"\\title{Redes @del(a:two) {que sobran} de busqueda}\n",
            b"\\title{Redes  de busqueda}\n",
        ),
        (
            "los autores",
            b"\\author{Gabriela, @del(a:three) {Christian}}\n",
            b"\\author{Gabriela, }\n",
        ),
        (
            "un pie de figura",
            b"\\caption{Pie @del(a:four) {con sobra} claro}\n",
            b"\\caption{Pie  claro}\n",
        ),
        (
            "el resumen",
            b"\\abstract{Uno. @sub(a:six) {Dos -> Tres} cuatro.}\n",
            b"\\abstract{Uno. Tres cuatro.}\n",
        ),
        (
            "anidado",
            b"\\textbf{\\footnote{@del(a:five) {al fondo}}}\n",
            b"\\textbf{\\footnote{}}\n",
        ),
    ];
    for (what, source, expected_final) in prose {
        let ids = xtex_core::review::revision_ids(source);
        assert_eq!(
            ids.len(),
            1,
            "{what}: la revision debe reconocerse, se vio {ids:?}"
        );
        resolve(source, &ids[0], Resolution::Accept)
            .unwrap_or_else(|error| panic!("{what}: no se pudo aceptar: {error:?}"));

        let mut sources = Sources::new();
        let id = sources.add("t.xtex", source.to_vec());
        let document = parse(&sources, id);
        let mut out = Vec::new();
        emit_view(&sources, &document, RevisionView::Final, &mut out).expect("emits");
        assert_eq!(
            String::from_utf8_lossy(&out),
            String::from_utf8_lossy(expected_final),
            "{what}: la vista Final debe borrar el constructo, no imprimirlo"
        );

        let mut marked = Vec::new();
        emit_view(&sources, &document, RevisionView::Marked, &mut marked).expect("emits");
        let marked = String::from_utf8_lossy(&marked);
        assert!(
            !marked.contains("@del("),
            "{what}: la vista Marked tampoco imprime el constructo: {marked}"
        );
    }

    // And where the document carries no text, nothing is a revision — in
    // recognition and in emission alike.
    let blind: [(&str, &[u8]); 3] = [
        ("comentario", b"% @del(a:six) {en un comentario}\nTexto.\n"),
        (
            "verbatim",
            b"\\begin{verbatim}\n@del(a:seven) {literal}\n\\end{verbatim}\n",
        ),
        (
            "cuerpo de una definicion",
            b"\\newcommand{\\x}{@del(a:eight) {no ha pasado nada aun}}\n",
        ),
    ];
    for (what, source) in blind {
        assert!(
            xtex_core::review::revision_ids(source).is_empty(),
            "{what}: no es contenido del documento y no debe contar como revision"
        );
        let mut sources = Sources::new();
        let id = sources.add("t.xtex", source.to_vec());
        let document = parse(&sources, id);
        let mut out = Vec::new();
        emit_view(&sources, &document, RevisionView::Final, &mut out).expect("emits");
        assert_eq!(out, source, "{what}: los bytes se transportan intactos");
    }
}

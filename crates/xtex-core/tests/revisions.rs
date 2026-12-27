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
    assert!(
        output.starts_with(
            b"\\documentclass{article}\n\\makeatletter\\protected\\def\\xtextextcolor{"
        )
    );
}

/// `text` without the two lines that the marked view adds, and where they stood.
fn without_marked_packages(text: &str) -> (String, usize) {
    let at = text
        .find("\\makeatletter\\protected\\def\\xtextextcolor")
        .unwrap();
    let end = at + text[at..].match_indices('\n').nth(1).unwrap().0 + 1;
    assert!(text[at..end].ends_with("\\makeatother\n"), "{text}");
    (format!("{}{}", &text[..at], &text[end..]), at)
}

#[test]
fn marked_packages_stand_after_the_class_that_tex_obeys() {
    // The author's own lines stay as they are: what is missing is added when
    // they have all been read (#336, #342).
    for (before, class) in [
        ("", "\\documentclass{a}\n"),
        (
            "% options go on the \\documentclass line\n",
            "\\documentclass[x]{a}\n",
        ),
        (
            "\\begin{filecontents}{b.tex}\n\\documentclass{b}\n\\begin{document}\n\\end{document}\n\\end{filecontents}\n",
            "\\documentclass{a}\n",
        ),
    ] {
        let rest = "\\usepackage[table]{xcolor}\n\\begin{document}\n\\end{document}\n";
        let (text, at) = without_marked_packages(&marked(&format!("{before}{class}{rest}")));
        assert_eq!(text, format!("{before}{class}{rest}"));
        assert_eq!(at, before.len() + class.len());
    }
}

#[test]
fn a_document_inside_a_written_file_ends_nothing() {
    // #342: the first \\end{document} belongs to the file that LaTeX writes.
    let written = "\\begin{filecontents*}{b.tex}\n\\begin{document}\nb\n\\end{document}\n\\end{filecontents*}\n\\documentclass{a}\n";
    let (text, _) = without_marked_packages(&marked(&format!(
        "{written}@add(p) {{\\usepackage{{c}}}}\n\\begin{{document}}\n@add(q) {{new}}\n\\end{{document}}\n@add(r) {{after}}\n"
    )));
    assert_eq!(
        text,
        format!(
            "{written}\\usepackage{{c}}\n\\begin{{document}}\n\\textcolor{{blue}}{{new}}\n\\end{{document}}\n@add(r) {{after}}\n"
        )
    );
}

#[test]
fn a_marked_half_closes_its_citation_and_colours_its_notes() {
    for (source, expected) in [
        // #343: `revtex4-1` looks past a citation for the full stop.
        (
            r"@add(a) {as \cite{q}.}",
            r"\textcolor{blue}{as \cite{q}.{}}",
        ),
        (r"@add(a) {as \cite{q} }", r"\textcolor{blue}{as \cite{q} }"),
        (
            r"@add(a) {as \cites{q}{r}}",
            r"\textcolor{blue}{as \cites{q}{r}}",
        ),
        (
            r"@add(a) {as \cite{q} in \ref{s}}",
            r"\textcolor{blue}{as \cite{q} in \ref{s}}",
        ),
        (
            r"@del(a) {as \cite<see>[p.~3]{q}}",
            r"\textcolor{red}{\xtexsout{as \mbox{\cite<see>[p.~3]{q}{}}}}",
        ),
        (
            "@add(a) {One.\n\nTwo @cite(q)}",
            "\\xtexon{blue}One.\n\nTwo \\cite{q}{}\\xtexoff{}",
        ),
        // #344: a note does not take the colour of the text around it.
        (
            r"@add(a) {new\footnote[2]{n}}",
            r"\textcolor{blue}{new\footnote[2]{\color{blue}n}}",
        ),
        (
            "@add(a) {\\verb|\\footnote{n}| % \\footnote{n}\n\\footnotemark[2]}",
            "\\xtexon{blue}\\verb|\\footnote{n}| % \\footnote{n}\n\\footnotemark[2]\\xtexoff{}",
        ),
    ] {
        assert_eq!(marked(source), expected);
    }
}

#[test]
fn an_environment_that_a_half_leaves_open_stands_between_its_colours() {
    // #345: the colour set before \\begin{table} went on after \\end{table}.
    for (source, expected) in [
        (
            r"@add(a) {as \begin{table}[t]\caption{N}}",
            r"\xtexon{blue}as \xtexoff{}\begin{table}[t]\xtexon{blue}\caption{\color{blue}N}\xtexoff{}",
        ),
        (
            r"@del(a) {b\end{itemize} c}",
            r"\textcolor{red}{\xtexsout{b}}\end{itemize} \textcolor{red}{\xtexsout{c}}",
        ),
        (
            r"@add(a) {\begin{tabular}{ll}1 & 2 \\}",
            r"\begin{tabular}{ll}\textcolor{blue}{1} & \textcolor{blue}{2} \\",
        ),
        // The kept text ends one table, so one of the two halves can be read.
        (
            r"@sub(a) {\begin{table}Old -> \begin{table}New}",
            r"\begin{table}\xtexon{blue}New\xtexoff{}",
        ),
        // A comment before the first item, and `[t]` after a space.
        (
            "@add(a) {\\begin{itemize} % why\n\\item}",
            "\\begin{itemize} % why\n\\xtexon{blue}\\item\\xtexoff{}",
        ),
        (
            r"@add(a) {\begin{table} [t]\centering}",
            r"\begin{table} [t]\xtexon{blue}\centering\xtexoff{}",
        ),
        // Code opens nothing.
        (
            r"@add(a) {a \verb|\begin{quote}| b}",
            r"\xtexon{blue}a \verb|\begin{quote}| b\xtexoff{}",
        ),
        (
            "@add(a) {\\begin{verbatim}\n\\end{quote}\n\\end{verbatim}}",
            "\\xtexon{blue}\\begin{verbatim}\n\\end{quote}\n\\end{verbatim}\\xtexoff ",
        ),
        // The new caption has the number of the old one.
        (
            r"@sub(a) {\caption{Old} -> \caption{New}}",
            r"\begingroup\color{red}\xtexcount\caption{\color{red}Old}\xtexuncount{}\endgroup{}\xtexon{blue}\caption{\color{blue}New}\xtexoff{}",
        ),
        // `\\color` drops the space after it.
        (
            r"a@add(a) { b \verb|x|}",
            r"a \xtexon{blue}b \verb|x|\xtexoff{}",
        ),
        // A figure does not take the colour around it.
        (
            r"@add(a) {\begin{figure*}[t]\caption{N}\end{figure*}}",
            r"\xtexon{blue}\begin{figure*}[t]\color{blue}\caption{\color{blue}N}\end{figure*}\xtexoff ",
        ),
    ] {
        assert_eq!(marked(source), expected);
    }
}

#[test]
fn a_struck_deletion_stops_at_a_note_and_boxes_a_citation() {
    // #337: \\sout reads its argument word by word and holds neither.
    for (deleted, expected) in [
        (
            "see\\footnote{n} it",
            r"\textcolor{red}{\xtexsout{see}\footnote{\textcolor{red}{\xtexsout{n}}}\xtexsout{ it}}",
        ),
        (
            r"a\footnote[3]{b}\footnotemark[4] c",
            r"\textcolor{red}{\xtexsout{a}\footnote[3]{\textcolor{red}{\xtexsout{b}}}\footnotemark[4]\xtexsout{ c}}",
        ),
        (
            r"see \citep[see][p.~3]{q} and @cref(s)",
            r"\textcolor{red}{\xtexsout{see \mbox{\citep[see][p.~3]{q}{}} and \mbox{\cref{s}}}}",
        ),
        (
            r"\emph{as \citet*{q}} in \ref{s}",
            r"\textcolor{red}{\xtexsout{\emph{as \mbox{\citet*{q}{}}} in \ref{s}}}",
        ),
        (
            "a % \\footnote{no\nb",
            "\\textcolor{red}{\\xtexsout{a % \\footnote{no\nb}}",
        ),
        // Three entries break their line, so they stand between two strikes.
        (
            r"see \citep{a,b,c} now",
            r"\textcolor{red}{\xtexsout{see} \citep{a,b,c}\xtexsout{ now}}",
        ),
        (
            r"a\footnotemark and \autocite{q}",
            r"\textcolor{red}{\xtexsout{a}\footnotemark\xtexsout{and} \autocite{q}{}}",
        ),
        // A box has no place in a formula, whatever the command's name.
        (
            r"with $\xref{k}$ in \SI{3}{m}",
            r"\textcolor{red}{\xtexsout{with $\xref{k}$ in \mbox{\SI{3}{m}}}}",
        ),
        // The strike cannot stop inside a group or a formula.
        (
            r"\emph{see\footnote{n}}",
            r"\begingroup\color{red}\emph{see\footnote{\color{red}n}}\endgroup{}",
        ),
        (
            r"$x\footnotemark$",
            r"\begingroup\color{red}$x\footnotemark$\endgroup{}",
        ),
        (
            r"so \[x\] it",
            r"\begingroup\color{red}so \[x\] it\endgroup{}",
        ),
        (
            "a % why\n\\footnote{n}",
            "\\textcolor{red}{\\xtexsout{a % why\n}\\footnote{\\textcolor{red}{\\xtexsout{n}}}}",
        ),
        // LaTeX drops the space after an environment, and after a group too.
        (
            "so\n\\begin{equation}x\\end{equation}% 5\\% more\n",
            "\\begingroup\\color{red}so\n\\begin{equation}x\\end{equation}% 5\\% more\n\\endgroup",
        ),
        (
            "so\n\\begin{equation}x\\end{equation}",
            "\\begingroup\\color{red}so\n\\begin{equation}x\\end{equation}\\endgroup",
        ),
        // No argument holds \verb.
        (
            r"see \verb|x|",
            r"\begingroup\color{red}see \verb|x|\endgroup{}",
        ),
    ] {
        assert_eq!(marked(&format!("@del(a) {{{deleted}}}")), expected);
    }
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

#[test]
fn the_marked_view_colours_a_table_row_cell_by_cell() {
    // A group around a row hides its `&` and `\\` from TeX: the rows after it
    // printed on one line, or the run stopped (#335).
    for (source, expected) in [
        (
            r"@add(r) {c & 3 \\}",
            r"\textcolor{blue}{c} & \textcolor{blue}{3} \\",
        ),
        (
            r"@del(r) {c & 3 \\[2pt]}",
            r"\textcolor{red}{\xtexsout{c}} & \textcolor{red}{\xtexsout{3}} \\[2pt]",
        ),
        // One column, and a row written after the end of the last one.
        (r"@add(r) {c \\}", r"\textcolor{blue}{c} \\"),
        (r"g @add(r) {\\ c}", r"g \\ \textcolor{blue}{c}"),
        // An empty cell stays empty, and `\&` is a character.
        (r"@add(r) { & R\&D \\}", r" & \textcolor{blue}{R\&D} \\"),
        // What stands between rows, and a cell that spans columns, come first.
        (
            r"@add(r) {\cmidrule(lr){1-2} \multicolumn{2}{c}{Head}$^*$ \\ \midrule}",
            r"\cmidrule(lr){1-2} \multicolumn{2}{c}{\textcolor{blue}{Head}}\textcolor{blue}{$^*$} \\ \midrule",
        ),
        (
            r"@add(r) {\caption[S]{Long} \\ \arrayrulecolor{gray}\hline}",
            r"\caption[S]{\textcolor{blue}{Long}} \\ \arrayrulecolor{gray}\hline",
        ),
        // A separator in a comment, a group or an inner table is not the row's.
        (
            "@add(r) {c % a & b \\\\\n & \\makecell{y\\\\z} \\\\}",
            "\\textcolor{blue}{c} % a & b \\\\\n & \\textcolor{blue}{\\makecell{y\\\\z}} \\\\",
        ),
        (
            r"@add(r) {\begin{tabular}{l}x & y\end{tabular} & 3 \\}",
            r"\leavevmode\xtexon{blue}\begin{tabular}{l}x & y\end{tabular}\xtexoff{} & \textcolor{blue}{3} \\",
        ),
        // `\sout` cannot hold a cell of several lines.
        (
            r"@del(r) {c & \makecell{y\\z} \\}",
            r"\textcolor{red}{\xtexsout{c}} & \textcolor{red}{\makecell{y\\z}} \\",
        ),
        // The deleted copy defines nothing.
        (
            r"@del(r) {c\label{a} & 3 \\}",
            r"\textcolor{red}{\xtexsout{c}} & \textcolor{red}{\xtexsout{3}} \\",
        ),
        // Constructs in a cell are still read, and a proposal that divides the
        // row takes its own colour.
        (
            r"@add(r) {@cite(k) & @ref(x) \\}",
            r"\textcolor{blue}{\cite{k}{}} & \textcolor{blue}{\ref{x}} \\",
        ),
        (
            r"@add(r) {a & @del(q) {b & c} \\}",
            r"\textcolor{blue}{a} & \textcolor{red}{\xtexsout{b}} & \textcolor{red}{\xtexsout{c}} \\",
        ),
        // A note prints nothing, so it cannot begin a row.
        (
            r"@add(r) {a & b \\ @note(n, on = r) {why}\midrule}",
            r"\textcolor{blue}{a} & \textcolor{blue}{b} \\ \midrule",
        ),
    ] {
        assert_eq!(marked_in_table(source), expected, "{source}");
    }
    // The rows of a file that a table reads in.
    assert_eq!(
        marked(r"@add(r) {c & 3 \\}"),
        r"\textcolor{blue}{c} & \textcolor{blue}{3} \\"
    );
}

#[test]
fn a_substitution_in_a_table_keeps_the_columns_of_the_new_text() {
    for (source, expected) in [
        // Whole rows: the old one stands above the new one.
        (
            r"@sub(r) {c & 3 \\ -> c & 4 \\}",
            "\\textcolor{red}{c} & \\textcolor{red}{3} \\\\\n\\textcolor{blue}{c} & \\textcolor{blue}{4} \\\\",
        ),
        (r"@sub(r) {\hline -> \midrule}", "\\hline\n\\midrule"),
        // Part of a row, compared by cell.
        (
            r"@sub(r) {c & 3 -> c & 4} \\",
            r"c & \textcolor{red}{3}\textcolor{blue}{4} \\",
        ),
        (
            r"@sub(r) {\multicolumn{2}{c}{A}$^*$ -> \multicolumn{2}{c}{B}} & 1 \\",
            r"\multicolumn{2}{c}{\textcolor{red}{A}\textcolor{blue}{B}}\textcolor{red}{$^*$} & 1 \\",
        ),
        // The cells changed: the old text stands in the first new one.
        (
            r"a & @sub(r) {5 -> \multicolumn{1}{r}{7}} & t \\",
            r"a & \multicolumn{1}{r}{\textcolor{red}{5}\textcolor{blue}{7}} & t \\",
        ),
        (
            r"a & @sub(r) {\multicolumn{2}{c}{n} -> 5 & 6} \\",
            r"a & \textcolor{red}{n}\textcolor{blue}{5} & \textcolor{blue}{6} \\",
        ),
        (
            r"@sub(r) {c & 3 -> c \\ d & 4} \\",
            r"\textcolor{red}{c} \textcolor{red}{3}\textcolor{blue}{c} \\ \textcolor{blue}{d} & \textcolor{blue}{4} \\",
        ),
        (
            r"k & @sub(r) {5 & 1 \\ m & 2 -> 7} & 3 \\",
            r"k & \textcolor{red}{5} \textcolor{red}{1} \textcolor{red}{m} \textcolor{red}{2}\textcolor{blue}{7} & 3 \\",
        ),
        // A comment does not reach the brace that closes the colour, and a
        // proposal inside the old text is part of it.
        (
            "k & @sub(r) {5 % old\n -> 7 & 8} \\\\",
            "k & \\textcolor{red}{5}\\textcolor{blue}{7} & \\textcolor{blue}{8} \\\\",
        ),
        (
            r"@sub(r) {p & @add(q) {q & r} -> s & t} \\",
            r"\textcolor{red}{p} \textcolor{red}{q} \textcolor{red}{r}\textcolor{blue}{s} & \textcolor{blue}{t} \\",
        ),
    ] {
        assert_eq!(marked_in_table(source), expected, "{source}");
    }
}

#[test]
fn text_that_is_not_a_table_row_is_marked_whole() {
    for (source, expected) in [
        // Prose breaks lines too, and a declaration reaches the next one.
        (
            r"@add(r) {\Large one \\ two \\}",
            r"\textcolor{blue}{\Large one \\ two \\}",
        ),
        (
            r"@sub(r) {here -> there \\} on",
            r"\textcolor{red}{here}\textcolor{blue}{there \\} on",
        ),
        (r"@del(r) {R\&D}", r"\textcolor{red}{\xtexsout{R\&D}}"),
        // A whole table is one group.
        (
            r"@add(r) {\begin{tabular}{l}x & y \\\end{tabular}}",
            r"\xtexon{blue}\begin{tabular}{l}x & y \\\end{tabular}\xtexoff{}",
        ),
        // A list inside a cell, and a table that a comment opens.
        (
            r"\begin{tabular}{l}\begin{itemize}\item @add(r) {a \\ b}",
            r"\begin{tabular}{l}\begin{itemize}\item \textcolor{blue}{a \\ b}",
        ),
        (
            "% \\begin{tabular}{l}\n@add(r) {a \\\\ b}",
            "% \\begin{tabular}{l}\n\\textcolor{blue}{a \\\\ b}",
        ),
    ] {
        assert_eq!(marked(source), expected, "{source}");
    }
}

fn marked_in_table(source: &str) -> String {
    let open = "\\begin{tabular}{lr}\n";
    let table = marked(&format!("{open}{source}"));
    table.strip_prefix(open).unwrap().to_owned()
}

fn marked(source: &str) -> String {
    let mut sources = Sources::new();
    let id = sources.add("t.xtex", source.as_bytes());
    let document = parse(&sources, id);
    let mut out = Vec::new();
    emit_view(&sources, &document, RevisionView::Marked, &mut out).expect("emits");
    String::from_utf8(out).unwrap()
}

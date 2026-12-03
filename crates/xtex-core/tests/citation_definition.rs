//! A citation's definition is the key's own line in the declared `.bib`.

use xtex_core::editor::citation_definition_site;
use xtex_core::io::{Memory, SourceLoader};
use xtex_core::parse;
use xtex_core::source::Sources;

const DOC: &str = "\\documentclass{article}\n\\begin{document}\nSee @cite(knuth1984).\n\\bibliography{refs}\n\\end{document}\n";
const BIB: &str = "% typesetting classics\n@book{lamport1994, title={LaTeX}}\n@book{knuth1984, title={The TeXbook}}\n";

fn project() -> (
    Memory,
    Sources,
    xtex_core::document::Document,
    xtex_core::source::SourceId,
) {
    let memory = Memory::new()
        .with_input("main.xtex", DOC.as_bytes().to_vec())
        .with_input("refs.bib", BIB.as_bytes().to_vec());
    let mut sources = Sources::new();
    let id = memory
        .load("main.xtex", None, &mut sources)
        .expect("root loads");
    let document = parse(&sources, id);
    (memory, sources, document, id)
}

#[test]
fn a_cite_lands_on_its_bib_entry() {
    let (memory, mut sources, document, id) = project();
    let offset = DOC.find("@cite").expect("cite is in the doc") + 7;
    let (bib, span) = citation_definition_site(&mut sources, &memory, &document, id, offset)
        .expect("the key is declared in refs.bib");
    let bytes = sources.get(bib).expect("bib interned").bytes();
    assert_eq!(
        &bytes[span.start()..span.end()],
        b"knuth1984",
        "the span is the key's own token"
    );
    let before = &BIB[..BIB.find("knuth1984").expect("key in bib")];
    assert_eq!(
        span.start(),
        before.len(),
        "and it sits at the right offset"
    );
}

#[test]
fn a_position_outside_a_cite_stays_silent() {
    let (memory, mut sources, document, id) = project();
    let offset = DOC.find("See").expect("prose is in the doc");
    assert!(citation_definition_site(&mut sources, &memory, &document, id, offset).is_none());
}

/// A project whose root is the author's plain LaTeX: `\cite`, not `@cite`.
fn plain_project(
    doc: &str,
) -> (
    Memory,
    Sources,
    xtex_core::document::Document,
    xtex_core::source::SourceId,
) {
    let memory = Memory::new()
        .with_input("paper.tex", doc.as_bytes().to_vec())
        .with_input("refs.bib", BIB.as_bytes().to_vec());
    let mut sources = Sources::new();
    let id = memory
        .load("paper.tex", None, &mut sources)
        .expect("root loads");
    let document = parse(&sources, id);
    (memory, sources, document, id)
}

const PLAIN: &str = "\\documentclass{article}\n\\begin{document}\nSee \\cite{knuth1984}.\n\\bibliography{refs}\n\\end{document}\n";

#[test]
fn a_plain_latex_cite_lands_on_the_same_bib_entry() {
    let (memory, mut sources, document, id) = plain_project(PLAIN);
    let offset = PLAIN.find("knuth1984").expect("key is in the doc");
    let (bib, span) = citation_definition_site(&mut sources, &memory, &document, id, offset)
        .expect("a plain \\cite navigates like an @cite");
    let bytes = sources.get(bib).expect("bib interned").bytes();
    assert_eq!(&bytes[span.start()..span.end()], b"knuth1984");
}

#[test]
fn a_multi_key_cite_answers_the_key_under_the_cursor() {
    let doc = PLAIN.replace(
        "\\cite{knuth1984}",
        "\\citep*[see][p.~5]{lamport1994, knuth1984}",
    );
    let (memory, mut sources, document, id) = plain_project(&doc);
    let offset = doc.find("knuth1984").expect("key is in the doc") + 3;
    let (bib, span) = citation_definition_site(&mut sources, &memory, &document, id, offset)
        .expect("the second key answers for a cursor on it");
    let bytes = sources.get(bib).expect("bib interned").bytes();
    assert_eq!(
        &bytes[span.start()..span.end()],
        b"knuth1984",
        "the answer is the key under the cursor, not the first in the list"
    );
}

#[test]
fn a_cursor_on_the_command_name_stays_silent() {
    let (memory, mut sources, document, id) = plain_project(PLAIN);
    let offset = PLAIN.find("\\cite").expect("cite is in the doc") + 2;
    assert!(citation_definition_site(&mut sources, &memory, &document, id, offset).is_none());
}

#[test]
fn a_non_citation_command_stays_silent() {
    let doc = PLAIN.replace("\\cite{knuth1984}", "\\textbf{knuth1984}");
    let (memory, mut sources, document, id) = plain_project(&doc);
    let offset = doc.find("knuth1984").expect("key is in the doc");
    assert!(
        citation_definition_site(&mut sources, &memory, &document, id, offset).is_none(),
        "a brace group is only a citation when a citation command owns it"
    );
}

#[test]
fn a_commented_out_cite_stays_silent() {
    let doc = PLAIN.replace("See \\cite{knuth1984}.", "% \\cite{knuth1984}");
    let (memory, mut sources, document, id) = plain_project(&doc);
    let offset = doc.find("knuth1984").expect("key is in the doc");
    assert!(
        citation_definition_site(&mut sources, &memory, &document, id, offset).is_none(),
        "a commented citation is the author's note, not a usage"
    );
}

#[test]
fn an_unknown_key_stays_silent() {
    let (memory, sources, document, id) = project();
    let doc2 = DOC.replace("knuth1984", "knuth1985");
    let memory2 = Memory::new()
        .with_input("main.xtex", doc2.as_bytes().to_vec())
        .with_input("refs.bib", BIB.as_bytes().to_vec());
    let mut sources2 = Sources::new();
    let id2 = memory2
        .load("main.xtex", None, &mut sources2)
        .expect("root loads");
    let document2 = parse(&sources2, id2);
    let offset = doc2.find("@cite").expect("cite is in the doc") + 7;
    assert!(citation_definition_site(&mut sources2, &memory2, &document2, id2, offset).is_none());
    let _ = (memory, sources, document, id);
}

/// A paper with its references inline: natbib, `thebibliography`, no `.bib`.
const INLINE: &str = "\\documentclass{article}\n\\usepackage{natbib}\n\\begin{document}\n\
See \\citet{weiner2021} and \\citep{altarelli2015, knuth1984}.\n\
\\begin{thebibliography}{99}\n\
% \\bibitem{weiner2021} an old draft of the entry\n\
\\bibitem[Altarelli et al.(2015)]{altarelli2015}\nF.~Altarelli. Message passing.\n\n\
\\bibitem[{Weiner et al.(2021)}]%\n  {weiner2021}\nJ.~Weiner. Lagrangian PSO.\n\n\
\\bibitem {knuth1984} D.~Knuth. The TeXbook.\n\
\\end{thebibliography}\n\\end{document}\n";

fn inline_project(
    doc: &str,
) -> (
    Memory,
    Sources,
    xtex_core::document::Document,
    xtex_core::source::SourceId,
) {
    let memory = Memory::new().with_input("paper.tex", doc.as_bytes().to_vec());
    let mut sources = Sources::new();
    let id = memory
        .load("paper.tex", None, &mut sources)
        .expect("root loads");
    let document = parse(&sources, id);
    (memory, sources, document, id)
}

/// The key a definition lands on, and the line it sits on.
fn landing(doc: &str, cursor: usize) -> Option<(String, String)> {
    let (memory, mut sources, document, id) = inline_project(doc);
    let (source, span) = citation_definition_site(&mut sources, &memory, &document, id, cursor)?;
    let bytes = sources.get(source).expect("source interned").bytes();
    let key = String::from_utf8_lossy(&bytes[span.start()..span.end()]).into_owned();
    let line_start = bytes[..span.start()]
        .iter()
        .rposition(|b| *b == b'\n')
        .map_or(0, |at| at + 1);
    let line_end = bytes[span.start()..]
        .iter()
        .position(|b| *b == b'\n')
        .map_or(bytes.len(), |at| span.start() + at);
    let line = String::from_utf8_lossy(&bytes[line_start..line_end]).into_owned();
    Some((key, line))
}

#[test]
fn a_cite_without_a_bib_lands_on_its_bibitem() {
    let cursor = INLINE.find("altarelli2015").expect("key is cited") + 2;
    assert_eq!(
        landing(INLINE, cursor),
        Some((
            "altarelli2015".to_owned(),
            "\\bibitem[Altarelli et al.(2015)]{altarelli2015}".to_owned()
        ))
    );
}

#[test]
fn a_bibitem_key_after_a_commented_line_end_is_found() {
    // ACM's style: `\bibitem[label]%` with the key on the next line. The
    // commented `\bibitem{weiner2021}` at the top of the list is not the entry.
    let cursor = INLINE.find("weiner2021").expect("key is cited") + 1;
    assert_eq!(
        landing(INLINE, cursor),
        Some(("weiner2021".to_owned(), "  {weiner2021}".to_owned()))
    );
}

#[test]
fn a_bibitem_with_a_space_before_its_key_is_found() {
    let cursor = INLINE.find("knuth1984").expect("key is cited");
    assert_eq!(
        landing(INLINE, cursor).map(|(key, _)| key),
        Some("knuth1984".to_owned())
    );
}

#[test]
fn a_key_no_bibitem_holds_stays_silent() {
    let doc = INLINE.replace("{knuth1984}", "{knuth1986}");
    let cursor = doc.find("knuth1984").expect("key is cited");
    assert_eq!(landing(&doc, cursor), None);
}

#[test]
fn a_harvarditem_key_is_found() {
    // `harvard`'s entry form: the key is the third argument.
    let doc = INLINE.replace(
        "\\bibitem {knuth1984} D.~Knuth.",
        "\\harvarditem[Knuth]{Knuth}{1984}{knuth1984} D.~Knuth.",
    );
    let cursor = doc.find("knuth1984").expect("key is cited");
    assert_eq!(
        landing(&doc, cursor),
        Some((
            "knuth1984".to_owned(),
            "\\harvarditem[Knuth]{Knuth}{1984}{knuth1984} D.~Knuth. The TeXbook.".to_owned()
        ))
    );
}

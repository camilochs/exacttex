//! The `\label` commands the author already wrote.
//!
//! An author does not migrate a document in one sitting. They rename a `.tex`,
//! annotate a figure, and reference it — and the next figure is still carrying
//! a plain `\label`. If `@ref` only saw `@id`, referencing that second figure
//! would be a hard error on a document LaTeX resolves without complaint, and
//! partial annotation — the whole on-ramp — would not work.
//!
//! So `@ref(x)` resolves against this inventory as well. What it does *not*
//! get is a class: a `\label` says a name exists and nothing about what it
//! names, so the entity is `?O` and a class comparison against it stays
//! silent rather than guessing from the prefix.
//!
//! # Complete or unavailable, never partial
//!
//! The same rule as the bibliography, for the same reason. A partial inventory
//! looks complete and turns every name it missed into a false "not declared".
//! So a document whose recognition stopped has no inventory at all, and
//! nothing is reported absent from it.

use std::collections::BTreeMap;

use crate::document::{Document, Node, ParseConfidence};

use crate::source::{SourceId, Sources, Span};

/// Why an inventory could not be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Unavailable {
    /// Recognition stopped before the end of the file.
    ///
    /// A `\label` after that point cannot be seen, so the ones before it are a
    /// subset rather than a set.
    Quarantined,
    /// A listing header's `label` option could not be read literally.
    ///
    /// A computed value, or an option list that never closes. What could not
    /// be read might declare a label, so nothing may be called absent.
    UnreadableLabelOption,
    /// A literal LaTeX project edge did not resolve or could not be read.
    UnreadableEdge,
}

/// What a document's own `\label` commands amount to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inventory {
    /// Every `\label` in the document, with where it is.
    Complete(BTreeMap<String, Span>),
    /// Nothing may be called absent.
    Unavailable(Unavailable),
}

impl Inventory {
    /// Where `name` is labelled, when the inventory is known to be complete.
    #[must_use]
    pub fn declaration(&self, name: &str) -> Option<Span> {
        match self {
            Self::Complete(labels) => labels.get(name).copied(),
            Self::Unavailable(_) => None,
        }
    }

    /// Whether `name` is labelled.
    ///
    /// `false` under [`Inventory::Unavailable`], which is what keeps a
    /// document that went dark from reporting every name as missing.
    #[must_use]
    pub fn contains(&self, name: &str) -> bool {
        self.declaration(name).is_some()
    }
}

/// The environment names `bytes` hands to one of `commands`:
/// `\excludeversion{SHORT}` gives `SHORT`. Only a declaration the scanner
/// reads as a command counts, so one in a comment or a macro body names
/// nothing.
fn environments_named_by(bytes: &[u8], commands: &[&str]) -> Vec<Vec<u8>> {
    crate::scanner::scan(bytes)
        .into_iter()
        .filter_map(|piece| {
            let crate::scanner::Piece::Arguments(span) = piece else {
                return None;
            };
            let region = bytes[span.start()..span.end()].strip_prefix(b"\\")?;
            let rest = commands
                .iter()
                .find_map(|command| region.strip_prefix(command.as_bytes()))?
                .strip_prefix(b"{")?;
            let close = rest.iter().position(|byte| *byte == b'}')?;
            Some(rest[..close].trim_ascii().to_vec())
        })
        .collect()
}

/// The bodies in `bytes` of the environments the sources switch off.
///
/// `\excludeversion{SHORT}` of the `version` package and
/// `\excludecomment{SHORT}` of `comment` make LaTeX skip everything between
/// `\begin{SHORT}` and `\end{SHORT}`. Read as content, a citation there was
/// demanded of a bibliography that rightly lacks its key (confirmation batch
/// of the corpus campaign: arXiv 2104.13795, #269). A name the sources also
/// switch on, with `\includeversion` or `\includecomment`, is left alone:
/// which of the two wins depends on the order TeX meets them in, and the
/// check does not follow it.
#[must_use]
pub fn switched_off(sources: &Sources, bytes: &[u8]) -> Vec<Span> {
    let named = |commands: &[&str]| -> Vec<Vec<u8>> {
        sources
            .iter()
            .flat_map(|source| environments_named_by(source.bytes(), commands))
            .collect()
    };
    let off = named(&["excludeversion", "excludecomment"]);
    if off.is_empty() {
        return Vec::new();
    }
    let on = named(&["includeversion", "includecomment"]);
    crate::scanner::closed_environments(bytes)
        .into_iter()
        .filter(|(name, _)| {
            let name = &bytes[name.start()..name.end()];
            off.iter().any(|known| known == name) && !on.iter().any(|known| known == name)
        })
        .map(|(_, body)| body)
        .collect()
}

/// What LaTeX never typesets in `bytes` although the scanner reads it as
/// content: the calls of macros the document defines to throw their
/// arguments away, and the bodies of the environments it switches off.
///
/// `\newcommand{\hide}[1]{}` switches a passage off, and LaTeX never sees a
/// `\label` in `\hide{…}`. Read as content it made a second declaration of a
/// name the live passage declares (three records in two papers of the
/// corpus campaign, #263). The definitions are taken from every source read
/// so far, the root's preamble first, as TeX meets them.
#[must_use]
pub fn dead_regions(sources: &Sources, bytes: &[u8]) -> Vec<Span> {
    let discarding: Vec<Vec<u8>> = sources
        .iter()
        .flat_map(|source| crate::scanner::discarding_macros(source.bytes()))
        .collect();
    let mut dead = crate::scanner::calls_of(bytes, &discarding);
    dead.extend(switched_off(sources, bytes));
    dead
}

/// The content of `bytes` a reader of labels may search: what
/// [`crate::scanner::readable_content`] gives, less [`dead_regions`].
#[must_use]
pub fn live_content(sources: &Sources, bytes: &[u8]) -> Vec<Span> {
    let dead = dead_regions(sources, bytes);
    crate::scanner::readable_content(bytes)
        .into_iter()
        .filter(|span| {
            !dead
                .iter()
                .any(|gone| gone.start() <= span.start() && span.end() <= gone.end())
        })
        .collect()
}

/// Reads the `\label` commands `document` declares.
#[must_use]
pub fn inventory(sources: &Sources, document: &Document, id: SourceId) -> Inventory {
    // Recognition stopping is what makes the set a subset. `grammar.md` §4
    // names this as the condition, and it is the same shape as an unreadable
    // `.bib` making every citation key unjudgeable.
    if document.iter().any(|node| {
        matches!(node, Node::Opaque { confidence, .. } if *confidence == ParseConfidence::OpaqueToEof)
    }) {
        return Inventory::Unavailable(Unavailable::Quarantined);
    }

    let mut labels = BTreeMap::new();
    let Some(source) = sources.get(id) else {
        return Inventory::Complete(labels);
    };
    let bytes = source.bytes();

    // Only prose: a `\label` inside a comment, a verbatim block, a macro body
    // or an inactive branch is not a declaration, and the scanner has already
    // separated those out.
    for span in live_content(sources, bytes) {
        collect(&bytes[span.start()..span.end()], span.start(), &mut labels);
    }
    // A listing may declare its label as a package option in its header,
    // with no `\label` anywhere. Grammar §4; decided in issue #82.
    match crate::scanner::listing_header_labels(bytes) {
        Ok(found) => {
            for (name, span) in found {
                labels.entry(name).or_insert(span);
            }
        }
        Err(_) => return Inventory::Unavailable(Unavailable::UnreadableLabelOption),
    }
    Inventory::Complete(labels)
}

/// The external documents a file imports labels from: the prefix each
/// declaration gives and the file it names.
///
/// `\externaldocument[prefix]{file}` of `xr` and `xr-hyper`, and
/// `\zexternaldocument` of `zref-xr`, read `file.aux` and define each label
/// it holds with the prefix in front. A paper and its supplement written as
/// two documents refer to each other this way (final batch of the corpus
/// campaign: arXiv 2305.00349, #262). Only a declaration the scanner reads
/// as a command counts, so one in a comment or a macro body imports nothing.
#[must_use]
pub fn external_documents(bytes: &[u8]) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for span in crate::scanner::readable_for(bytes, &["externaldocument", "zexternaldocument"]) {
        let region = &bytes[span.start()..span.end()];
        for keyword in [b"\\externaldocument".as_slice(), b"\\zexternaldocument"] {
            let Some(mut at) = region
                .windows(keyword.len())
                .position(|window| window == keyword)
                .map(|hit| hit + keyword.len())
            else {
                continue;
            };
            // Optional arguments first: the prefix, then what `xr-hyper` adds.
            let mut prefix = String::new();
            let mut first = true;
            while region.get(at) == Some(&b'[') {
                let Some(close) = region[at..].iter().position(|byte| *byte == b']') else {
                    break;
                };
                if first {
                    prefix = String::from_utf8_lossy(&region[at + 1..at + close]).into_owned();
                    first = false;
                }
                at += close + 1;
            }
            if region.get(at) != Some(&b'{') {
                continue;
            }
            if let Some(close) = region[at..].iter().position(|byte| *byte == b'}') {
                let file = String::from_utf8_lossy(&region[at + 1..at + close]);
                found.push((prefix, file.trim().to_owned()));
            }
        }
    }
    found
}

/// The names a LaTeX `.aux` file declares: one per `\newlabel{name}`.
#[must_use]
pub fn labels_in_aux(bytes: &[u8]) -> Vec<String> {
    let keyword = b"\\newlabel{";
    let mut names = Vec::new();
    let mut at = 0usize;
    while let Some(hit) = bytes[at..]
        .windows(keyword.len())
        .position(|window| window == keyword)
    {
        let start = at + hit + keyword.len();
        let Some(close) = bytes[start..].iter().position(|byte| *byte == b'}') else {
            break;
        };
        names.push(String::from_utf8_lossy(&bytes[start..start + close]).into_owned());
        at = start + close;
    }
    names
}

/// Finds `\label{name}` and `\label[opt]{name}` in one region.
fn collect(region: &[u8], base: usize, labels: &mut BTreeMap<String, Span>) {
    let keyword = b"\\label";
    let mut at = 0usize;
    while let Some(hit) = find(region, at, keyword) {
        let mut cursor = hit + keyword.len();
        // A display body and a command's argument reach here whole, comments
        // included; prose never carries one. A `\label` after an unescaped
        // `%` on its line is not a declaration (#228).
        if commented_out(region, hit) {
            at = cursor;
            continue;
        }
        // `\label` is `o m`: an optional argument may precede the name.
        if region.get(cursor) == Some(&b'[') {
            let Some(close) = region[cursor..].iter().position(|byte| *byte == b']') else {
                at = cursor;
                continue;
            };
            cursor += close + 1;
        }
        if region.get(cursor) != Some(&b'{') {
            at = cursor;
            continue;
        }
        let open = cursor + 1;
        let Some(close) = region[open..].iter().position(|byte| *byte == b'}') else {
            at = open;
            continue;
        };
        let end = open + close;
        if let Ok(name) = std::str::from_utf8(&region[open..end]) {
            let name = name.trim();
            if !name.is_empty() {
                labels.entry(name.to_owned()).or_insert_with(|| {
                    Span::new(
                        u32::try_from(base + open).unwrap_or(u32::MAX),
                        u32::try_from(base + end).unwrap_or(u32::MAX),
                    )
                });
            }
        }
        at = end;
    }
}

/// Whether the byte at `at` follows an unescaped `%` on its own line.
fn commented_out(region: &[u8], at: usize) -> bool {
    let line = region[..at]
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |newline| newline + 1);
    (line..at).any(|i| {
        region[i] == b'%'
            && region[line..i]
                .iter()
                .rev()
                .take_while(|byte| **byte == b'\\')
                .count()
                % 2
                == 0
    })
}

fn find(haystack: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    haystack
        .get(from..)?
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|at| from + at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    fn built(text: &str) -> Inventory {
        let mut sources = Sources::new();
        let id = sources.add("a.xtex", text.as_bytes().to_vec());
        let document = parse(&sources, id);
        inventory(&sources, &document, id)
    }

    #[test]
    fn a_listing_header_label_is_a_declaration() {
        // The Phase 0a paper's exact shape: options across three lines with a
        // `%` comment inside, and the braced label form. No `\label` exists
        // anywhere in this input.
        let text = "\\begin{lstlisting}[language=Python, style=pythonstyle, % <-- estilo\n    caption=Python function.,\n    label={lst:runs_decomposition}]\nbody\n\\end{lstlisting}";
        assert!(built(text).contains("lst:runs_decomposition"));

        // The unbraced form occurs in the wild too.
        assert!(
            built("\\begin{lstlisting}[label=lst:plain]\nx\n\\end{lstlisting}")
                .contains("lst:plain")
        );
    }

    #[test]
    fn labels_inside_display_bodies_and_captions_are_declarations() {
        // Where equations and floats are actually labelled: before
        // `\end{align}`, inside `\[ \]`, inside the caption, in the float
        // body. Corpus E2 found 17 references to such labels reported as
        // undeclared across 6 papers.
        let text = "\\begin{equation} x = 1 \\label{eq:a} \\end{equation}\n\
                    \\begin{align} y &= 2 \\label{eq:b} \\\\ z &= 3 \\label{eq:c} \\end{align}\n\
                    \\[ w = 4 \\label{eq:d} \\]\n\
                    \\begin{figure}\\caption{A figure \\label{fig:in}}\\label{fig:out}\\end{figure}\n";
        let found = built(text);
        for name in ["eq:a", "eq:b", "eq:c", "eq:d", "fig:in", "fig:out"] {
            assert!(found.contains(name), "{name} missing from {found:?}");
        }
    }

    #[test]
    fn labels_inside_comments_verbatim_and_definitions_declare_nothing() {
        let text = "% \\label{c}\n\\begin{verbatim}\n\\label{v}\n\\end{verbatim}\n\\newcommand{\\x}{\\label{d}}\n";
        let found = built(text);
        for name in ["c", "v", "d"] {
            assert!(!found.contains(name), "{name} declared by {found:?}");
        }
    }

    #[test]
    fn a_label_inside_inline_math_is_a_declaration() {
        // LaTeX defines a label wherever it is expanded: pdflatex resolves
        // `\\ref{m}` to the item of `\\item $x \\gets y\\label{m}$`. arXiv
        // 2304.09850 labels a line of an algorithm this way (#238).
        let found = built("\\item $x \\gets y\\label{m}$ and $\\alpha$ \\label{p}\n");
        for name in ["m", "p"] {
            assert!(found.contains(name), "{name} missing from {found:?}");
        }
    }

    #[test]
    fn a_label_inside_a_listing_caption_is_a_declaration() {
        // The shape the corpus carries (arXiv 2212.14779), unbraced and
        // braced. pdflatex resolves both references: `listings` typesets the
        // caption, where the `\label` runs (#213).
        let text = "\\begin{lstlisting}[caption=\\texttt{Math.abs} Implementation\\label{lst:math-abs}]\nx\n\\end{lstlisting}\n\
                    \\begin{lstlisting}[language=Java, caption={Braced \\label{lst:braced}}]\ny\n\\end{lstlisting}";
        let found = built(text);
        for name in ["lst:math-abs", "lst:braced"] {
            assert!(found.contains(name), "{name} missing from {found:?}");
        }
    }

    #[test]
    fn a_label_in_a_commented_header_option_declares_nothing() {
        let found = built(
            "\\begin{lstlisting}[label={lst:kept}, caption=Kept % \\label{lst:commented}\n]\nx\n\\end{lstlisting}",
        );
        assert!(found.contains("lst:kept"));
        assert!(!found.contains("lst:commented"));
    }

    #[test]
    fn a_computed_label_in_a_listing_caption_makes_the_inventory_unavailable() {
        let found = built("\\begin{lstlisting}[caption=X\\label{\\jobname}]\nx\n\\end{lstlisting}");
        assert_eq!(
            found,
            Inventory::Unavailable(Unavailable::UnreadableLabelOption)
        );
    }

    #[test]
    fn a_computed_label_option_makes_the_inventory_unavailable() {
        // What cannot be read might declare a label, so nothing may be called
        // absent. The same all-or-nothing rule as the bibliography.
        let found = built("\\begin{lstlisting}[label=\\jobname]\nx\n\\end{lstlisting}");
        assert_eq!(
            found,
            Inventory::Unavailable(Unavailable::UnreadableLabelOption)
        );
    }

    #[test]
    fn a_label_in_a_listing_body_or_inside_another_value_declares_nothing() {
        // The body is raw bytes; `label=` there is code being displayed. And
        // `label` as a substring of another option's value is prose about the
        // syntax, not a use of it. Both fixtures contain exactly the bytes a
        // wrong implementation would read.
        let body = built("\\begin{lstlisting}\nlabel={lst:in-body}\n\\end{lstlisting}");
        assert!(!body.contains("lst:in-body"));

        let value = built(
            "\\begin{lstlisting}[caption={the label={lst:in-value} syntax}]\nx\n\\end{lstlisting}",
        );
        assert!(!value.contains("lst:in-value"));
    }

    #[test]
    fn a_lstlisting_inside_a_comment_or_verbatim_body_is_not_a_header() {
        // Only regions the scanner itself opened are read. Both inputs carry
        // a well-formed header a scan of raw bytes would find.
        let comment = built("% \\begin{lstlisting}[label={lst:commented}]\ntext\n");
        assert!(!comment.contains("lst:commented"));

        let nested =
            built("\\begin{verbatim}\n\\begin{lstlisting}[label={lst:shown}]\n\\end{verbatim}\n");
        assert!(!nested.contains("lst:shown"));
    }

    #[test]
    fn a_label_after_end_document_declares_nothing() {
        // pdflatex reports a reference to it as undefined (#221).
        let found = built("\\label{sec:a}\n\\end{document}\n\\label{sec:late}\n");
        assert!(found.contains("sec:a"));
        assert!(!found.contains("sec:late"), "{found:?}");
    }

    #[test]
    fn a_label_between_two_sweave_blocks_is_a_declaration() {
        // arXiv 1803.08424: each block carries one `$` of R code. Read as
        // prose the two paired up as inline math around the figure (#217).
        let found = built(
            "\\begin{Sinput}\nmodel <- fit$par\n\\end{Sinput}\n\
             \\begin{figure}\\caption{C}\\label{fig:x}\\end{figure}\n\
             \\begin{Sinput}\nplot(d$price)\n\\end{Sinput}\n",
        );
        assert!(found.contains("fig:x"), "{found:?}");
    }

    #[test]
    fn a_label_beside_an_id_in_one_display_is_a_declaration() {
        // One equation of an `align` annotated, its neighbours left as they
        // were: before, between and after the constructs (#225).
        let found = built(
            "\\begin{align}\na &= 1 \\label{eq:a} \\\nb &= 2 @id(eq:b) \\\nc &= 3 \\label{eq:c} \\\nd &= 4 @id(eq:d) \\\ne &= 5 \\label{eq:e}\n\\end{align}\n",
        );
        for name in ["eq:a", "eq:c", "eq:e"] {
            assert!(found.contains(name), "{name} missing from {found:?}");
        }
    }

    #[test]
    fn a_label_in_a_comment_before_an_id_declares_nothing() {
        // The bytes a rule that read every excluded piece next to an `@id`
        // would take: a comment directly before the construct, with a
        // display body after it.
        let found =
            built("% \\label{c}\n@id(x)$$a$$\n% \\label{d}\n\\begin{align}@id(y) a\\end{align}\n");
        for name in ["c", "d"] {
            assert!(!found.contains(name), "{name} declared by {found:?}");
        }
    }

    #[test]
    fn a_commented_label_in_a_display_body_or_an_argument_declares_nothing() {
        // arXiv 1504.00715: `\\begin{gather*}%\\label{eqn1}`. The comment is
        // part of the piece there, where in prose it is a piece of its own.
        // An escaped `\\%` comments nothing out.
        let found = built(
            "\\begin{gather}%\\label{eq:gone}\na = 1 \\label{eq:kept}\n\\end{gather}\n\
             \\centerline{x % \\label{eq:arg}\n}\n\
             \\begin{equation}50\\% \\label{eq:percent}\\end{equation}\n",
        );
        for name in ["eq:kept", "eq:percent"] {
            assert!(found.contains(name), "{name} missing from {found:?}");
        }
        for name in ["eq:gone", "eq:arg"] {
            assert!(!found.contains(name), "{name} declared by {found:?}");
        }
    }

    #[test]
    fn an_ordinary_label_is_found() {
        assert!(built("\\label{fig:x}").contains("fig:x"));
    }

    #[test]
    fn the_optional_argument_is_skipped() {
        assert!(built("\\label[eq]{eq:one}").contains("eq:one"));
    }

    #[test]
    fn a_label_in_a_comment_declares_nothing() {
        let found = built("% \\label{fig:hidden}\n\\label{fig:real}");
        assert!(found.contains("fig:real"));
        assert!(!found.contains("fig:hidden"));
    }

    #[test]
    fn a_label_in_a_macro_body_declares_nothing() {
        // The body is opaque, so what is written there is not a declaration —
        // the same reason `checking.md` forbids scanning opaque regions.
        let found = built("\\newcommand{\\mine}[1]{\\label{fig:inside}}\n\\label{fig:real}");
        assert!(found.contains("fig:real"));
        assert!(!found.contains("fig:inside"));
    }

    #[test]
    fn a_label_in_verbatim_declares_nothing() {
        let found =
            built("\\begin{verbatim}\n\\label{fig:shown}\n\\end{verbatim}\n\\label{fig:real}");
        assert!(found.contains("fig:real"));
        assert!(!found.contains("fig:shown"));
    }

    #[test]
    fn a_label_inside_a_caption_is_a_declaration() {
        // The case this whole module exists for. A command's argument is
        // excluded from *construct recognition*, but it is still content, and
        // a `\\label` there is as real as one in prose. Treating it like a
        // macro body reported a false "not declared" on a document LaTeX
        // resolves without complaint.
        assert!(built("\\caption{\\label{fig:x} A caption}").contains("fig:x"));
    }

    #[test]
    fn a_document_that_went_dark_has_no_inventory_at_all() {
        // The labels before the quarantine are a subset, and a subset that
        // looks complete turns every name after it into a false "not declared".
        let found = built("\\label{fig:before}\n\\catcode`\\@=11\n\\label{fig:after}");
        assert!(matches!(found, Inventory::Unavailable(_)), "{found:?}");
        assert!(!found.contains("fig:before"));
    }
}

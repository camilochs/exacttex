//! `xtex revise` writes no decision that adds an error to the document (#301).
#![cfg(unix)]

use std::fmt::Write;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(0);

/// One document and its sidecar in a fresh directory.
struct Project(PathBuf);

impl Project {
    /// `records` are the `(id, kind)` of the sidecar's revisions.
    fn new(body: &str, records: &[(&str, &str)]) -> Self {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("xtex-revise-{}-{id}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("paper.xtex"),
            format!("\\documentclass{{article}}\n\\begin{{document}}\n{body}\n\\end{{document}}\n"),
        )
        .unwrap();
        let mut sidecar = String::from("version = 1\ndocument = \"paper.xtex\"\n");
        for (id, kind) in records {
            write!(
                sidecar,
                "\n[[revision]]\nid = \"{id}\"\nkind = \"{kind}\"\nauthor = \"reviewer\"\nat = \"2026-12-01T00:00:00Z\"\n"
            )
            .unwrap();
        }
        fs::write(root.join("paper.xtexrev"), sidecar).unwrap();
        Self(root)
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_xtex"))
            .args(args)
            .current_dir(&self.0)
            .env("XTEX_AUTHOR", "camilochs")
            .env("XTEX_AT", "2026-12-03T00:00:00Z")
            .output()
            .unwrap()
    }

    /// The source and the sidecar, byte for byte.
    fn state(&self) -> (Vec<u8>, Vec<u8>) {
        (
            fs::read(self.0.join("paper.xtex")).unwrap(),
            fs::read(self.0.join("paper.xtexrev")).unwrap(),
        )
    }

    fn passes(&self) -> bool {
        self.run(&["check", "paper.xtex"]).status.success()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn said(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

const TWO_PROPOSALS: &str = "\\section{Method}@del(c2) {@id(sec:method)}\nText.\n@del(c1) {As Section~@ref(sec:method) shows, it works.}";

/// Each decision is harmless in the state it was proposed in. Accepting `c2`
/// withdraws the name `c1` refers to; rejecting `c1` afterwards would keep the
/// reference with nothing to declare it.
#[test]
fn a_decision_that_adds_an_error_writes_nothing() {
    let project = Project::new(TWO_PROPOSALS, &[("c1", "del"), ("c2", "del")]);
    assert!(project.passes());

    let accepted = project.run(&["revise", "paper.xtex", "--accept", "c2"]);
    assert!(accepted.status.success(), "{}", said(&accepted));
    assert!(project.passes());

    let before = project.state();
    let rejected = project.run(&["revise", "paper.xtex", "--reject", "c1"]);
    assert_eq!(rejected.status.code(), Some(1), "{}", said(&rejected));
    assert!(
        said(&rejected).contains("error[XT1003]: identifier `sec:method` is not declared"),
        "{}",
        said(&rejected)
    );
    assert!(
        said(&rejected).ends_with(
            "error: rejecting c1 would leave paper.xtex with 1 error it does not have now (above); nothing was written\n"
        ),
        "{}",
        said(&rejected)
    );
    assert_eq!(project.state(), before, "source or sidecar changed");
    assert!(project.passes());
}

/// A document that already fails can still be repaired, one decision at a
/// time, by decisions that add no error.
#[test]
fn a_decision_on_a_rejected_document_that_adds_no_error_is_written() {
    let project = Project::new(
        "See Section~@ref(sec:nowhere).\n@add(c1) {An added sentence.}\n@add(c2) {And Section~@ref(sec:gone) too.}",
        &[("c1", "add"), ("c2", "add")],
    );
    let checked = project.run(&["check", "paper.xtex"]);
    assert!(said(&checked).contains("sec:nowhere") && said(&checked).contains("sec:gone"));

    for decision in [&["--accept", "c1"][..], &["--reject", "c2"]] {
        let before = project.state();
        let decided = project.run(&[&["revise", "paper.xtex"][..], decision].concat());
        assert!(decided.status.success(), "{decision:?}: {}", said(&decided));
        assert_ne!(project.state(), before, "{decision:?} wrote nothing");
    }
    let checked = project.run(&["check", "paper.xtex"]);
    assert!(said(&checked).contains("sec:nowhere"), "{}", said(&checked));
    assert!(!said(&checked).contains("sec:gone"), "{}", said(&checked));
}

/// `--accept-all` is one decision, and its state is the one `xtex check`
/// reads, so on a document the check accepts it is written.
#[test]
fn accepting_every_revision_of_a_document_the_check_accepts_is_written() {
    let project = Project::new(TWO_PROPOSALS, &[("c1", "del"), ("c2", "del")]);
    assert!(project.passes());
    let accepted = project.run(&["revise", "paper.xtex", "--accept-all"]);
    assert!(accepted.status.success(), "{}", said(&accepted));
    assert!(!String::from_utf8_lossy(&project.state().0).contains("@del"));
    assert!(project.passes());

    // And on every revision fixture the check accepts.
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/revisions");
    let mut written = 0;
    for fixture in fs::read_dir(fixtures).unwrap().flatten() {
        let project = Project::new("", &[]);
        fs::copy(
            fixture.path().join("input.xtex"),
            project.0.join("paper.xtex"),
        )
        .unwrap();
        fs::remove_file(project.0.join("paper.xtexrev")).unwrap();
        if !project.passes() {
            continue;
        }
        let accepted = project.run(&["revise", "paper.xtex", "--accept-all"]);
        assert!(
            accepted.status.success(),
            "{}: {}",
            fixture.path().display(),
            said(&accepted)
        );
        written += 1;
    }
    assert!(written >= 3, "only {written} fixtures pass the check");
}

const WORKED_EXAMPLE: &str = "\\begin{table}[h]\n\\caption{Runs}@id(tab:runs)\n\\begin{tabular}{l}x\\end{tabular}\n\\end{table}\nThe method converges@add(c1) {, as Figure~@ref(tab:runs) shows}.";

const WORKED_RECORDS: &str = "version = 1\ndocument = \"paper.xtex\"\n\n[[revision]]\nid = \"c1\"\nkind = \"add\"\nauthor = \"assistant\"\nat = \"2026-12-03T12:00:00Z\"\nmessage = \"Point to the table of runs.\"\n";

/// A decision keeps who proposed the change, when and why, beside who decided
/// it and when (#311).
#[test]
fn the_history_keeps_the_proposal_beside_the_decision() {
    for (option, resolution, removed) in [
        ("--reject", "rejected", ", as Figure~@ref(tab:runs) shows"),
        ("--accept", "accepted", ""),
    ] {
        let project = Project::new(WORKED_EXAMPLE, &[]);
        fs::write(project.0.join("paper.xtexrev"), WORKED_RECORDS).unwrap();
        let decided = project.run(&["revise", "paper.xtex", option, "c1"]);
        assert!(decided.status.success(), "{option}: {}", said(&decided));
        assert_eq!(
            String::from_utf8(project.state().1).unwrap(),
            format!(
                "version = 1\ndocument = \"paper.xtex\"\n\n\n[[history]]\nid = \"c1\"\nkind = \"add\"\nauthor = \"assistant\"\nat = \"2026-12-03T12:00:00Z\"\nmessage = \"Point to the table of runs.\"\nresolution = \"{resolution}\"\ndecided_by = \"camilochs\"\ndecided_at = \"2026-12-03T00:00:00Z\"\nremoved = \"{removed}\"\n"
            ),
            "{option}"
        );
    }
}

const NOTE_ON_A_CHANGE: &str = "A@add(c1) { b}@note(n1, on = c1) {why}.";

const NOTE_RECORDS: &str = "version = 1\ndocument = \"paper.xtex\"\n\n[[revision]]\nid = \"c1\"\nkind = \"add\"\nauthor = \"assistant\"\nat = \"2026-12-03T12:00:00Z\"\n\n[[revision]]\nid = \"n1\"\nkind = \"note\"\non = \"c1\"\nauthor = \"camilochs\"\nat = \"2026-12-03T12:30:00Z\"\nmessage = \"Asked why.\"\n";

/// Deciding a change takes the notes on it out of the source, and their
/// records go to the history with it: the build after the decision passes as
/// the check does, instead of stopping on a record with no construct (#313).
#[test]
fn a_note_leaves_with_its_change_and_the_build_still_writes() {
    for (decision, resolution) in [
        (&["--accept", "c1"][..], "accepted"),
        (&["--reject", "c1"], "rejected"),
        (&["--accept-all"], "accepted"),
    ] {
        let project = Project::new(NOTE_ON_A_CHANGE, &[]);
        fs::write(project.0.join("paper.xtexrev"), NOTE_RECORDS).unwrap();
        let decided = project.run(&[&["revise", "paper.xtex"][..], decision].concat());
        assert!(decided.status.success(), "{decision:?}: {}", said(&decided));
        assert!(project.passes(), "{decision:?}");
        let built = project.run(&["build", "paper.xtex"]);
        assert!(built.status.success(), "{decision:?}: {}", said(&built));
        let sidecar = String::from_utf8(project.state().1).unwrap();
        assert!(!sidecar.contains("[[revision]]"), "{decision:?}: {sidecar}");
        assert!(
            sidecar.contains(&format!(
                "[[history]]\nid = \"c1\"\nkind = \"add\"\nauthor = \"assistant\"\nat = \"2026-12-03T12:00:00Z\"\nresolution = \"{resolution}\"\n"
            )),
            "{decision:?}: {sidecar}"
        );
        assert!(
            sidecar.ends_with(&format!(
                "[[history]]\nid = \"n1\"\nkind = \"note\"\non = \"c1\"\nauthor = \"camilochs\"\nat = \"2026-12-03T12:30:00Z\"\nmessage = \"Asked why.\"\nresolution = \"{resolution}\"\ndecided_by = \"camilochs\"\ndecided_at = \"2026-12-03T00:00:00Z\"\nremoved = \"\"\n"
            )),
            "{decision:?}: {sidecar}"
        );
    }
}

/// The check reads a revision through its construct; accepting rewrites the
/// bytes. They differ where the bytes joined across a construct's edge form a
/// construct the check never read: here `@` proposed before `ref(…)` makes a
/// reference that the source does not hold. The check passes and the state
/// every acceptance leaves does not, so `--accept-all` is refused.
#[test]
fn accepting_every_revision_is_refused_when_that_state_adds_an_error() {
    let project = Project::new(
        "See Section~@add(c1) {@}ref(sec:nowhere).",
        &[("c1", "add")],
    );
    assert!(project.passes());

    let before = project.state();
    let accepted = project.run(&["revise", "paper.xtex", "--accept-all"]);
    assert_eq!(accepted.status.code(), Some(1), "{}", said(&accepted));
    assert!(
        said(&accepted).contains(
            "error: accepting every revision would leave paper.xtex with 1 error it does not have now (above); nothing was written"
        ),
        "{}",
        said(&accepted)
    );
    assert_eq!(project.state(), before);
}

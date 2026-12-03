//! `xtex build` and `xtex compile` write nothing the check refuses (#247).
#![cfg(unix)]

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(0);

/// One document in a fresh directory.
struct Project(PathBuf);

impl Project {
    fn new(body: &str) -> Self {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("xtex-build-{}-{id}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("paper.xtex"),
            format!("\\documentclass{{article}}\n\\begin{{document}}\n{body}\n\\end{{document}}\n"),
        )
        .unwrap();
        Self(root)
    }

    /// A fixture of `tests/fixtures/revisions`, as `paper.xtex`.
    fn revision_fixture(name: &str) -> Self {
        let project = Self::new("");
        fs::copy(fixture(name, "input.xtex"), project.0.join("paper.xtex")).unwrap();
        project
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_xtex"))
            .args(args)
            .current_dir(&self.0)
            .output()
            .unwrap()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn fixture(name: &str, file: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/revisions")
        .join(name)
        .join(file)
}

fn said(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

#[test]
fn a_document_the_check_refuses_is_not_built_in_any_view() {
    let project = Project::new("See Section~@ref(sec:nowhere).");

    for view in [
        &["build", "paper.xtex"][..],
        &["build", "paper.xtex", "--marked"],
        &["paper.xtex"],
    ] {
        let built = project.run(view);
        assert_eq!(built.status.code(), Some(1), "{}", said(&built));
        assert!(said(&built).contains("error[XT1003]"), "{}", said(&built));
        assert!(
            said(&built).contains("nothing was written"),
            "{}",
            said(&built)
        );
        assert!(
            !project.0.join("build").exists(),
            "{view:?} wrote under build/"
        );
    }
}

#[test]
fn the_same_name_left_to_latex_is_built_unchanged() {
    // The annotation is what opts the name in. Without it the name is
    // LaTeX's, wrong or not, and the bytes come out as they went in.
    let project = Project::new("See Section~\\ref{sec:nowhere}.");

    let built = project.run(&["build", "paper.xtex"]);
    assert!(built.status.success(), "{}", said(&built));
    assert_eq!(
        fs::read(project.0.join("build/paper.tex")).unwrap(),
        fs::read(project.0.join("paper.xtex")).unwrap()
    );
}

#[test]
fn an_advisory_refuses_nothing() {
    // No bibliography is declared, so the key cannot be judged: XT2001.
    let project = Project::new("As shown~@cite(knuth1984).");

    let checked = project.run(&["check", "paper.xtex"]);
    assert!(said(&checked).contains("advisory"), "{}", said(&checked));
    let built = project.run(&["build", "paper.xtex"]);
    assert!(built.status.success(), "{}", said(&built));
    assert!(project.0.join("build/paper.tex").is_file());
}

#[test]
fn compile_refuses_before_the_engine_runs() {
    let project = Project::new("See Section~@ref(sec:nowhere).");
    // An engine that would succeed: the refusal must come from the check.
    fs::write(project.0.join("xtex.toml"), "[tex]\ncommand = \"true\"\n").unwrap();

    let compiled = project.run(&["compile", "paper.xtex"]);
    assert_eq!(compiled.status.code(), Some(1), "{}", said(&compiled));
    assert!(
        said(&compiled).contains("error[XT1003]"),
        "{}",
        said(&compiled)
    );
    assert!(!project.0.join("build").exists());
}

#[test]
fn a_file_that_cannot_be_read_is_fatal() {
    let project = Project::new("Text.");

    let built = project.run(&["build", "absent.xtex"]);
    assert_eq!(built.status.code(), Some(2), "{}", said(&built));
    assert!(!project.0.join("build").exists());
}

/// The original view is checked as the view it is (#294). A declaration only
/// a pending `@add` supplies is absent from it, and `--original` writes
/// nothing; the final view, and the marked view with it, still build.
#[test]
fn an_original_view_the_check_refuses_is_not_built() {
    let name = "09-a-declaration-only-a-pending-addition-supplies";
    let project = Project::revision_fixture(name);

    let checked = project.run(&["check", "--original", "paper.xtex"]);
    assert_eq!(checked.status.code(), Some(1), "{}", said(&checked));
    assert!(
        said(&checked).contains("error[XT1003]") && said(&checked).contains("paper.xtex:5:17"),
        "the error is reported where the source says it: {}",
        said(&checked)
    );
    let built = project.run(&["build", "paper.xtex", "--original"]);
    assert_eq!(built.status.code(), Some(1), "{}", said(&built));
    assert!(
        said(&built).contains(
            "error: paper.xtex (original view) does not pass the check (1 error above); nothing was written"
        ),
        "{}",
        said(&built)
    );
    assert!(!project.0.join("build").exists());

    assert!(project.run(&["check", "paper.xtex"]).status.success());
    let built = project.run(&["build", "paper.xtex"]);
    assert!(built.status.success(), "{}", said(&built));
    assert_eq!(
        fs::read(project.0.join("build/paper.tex")).unwrap(),
        fs::read(fixture(name, "final.tex")).unwrap()
    );
    let marked = project.run(&["build", "paper.xtex", "--marked"]);
    assert!(marked.status.success(), "{}", said(&marked));
}

/// The mirror: a declaration a pending `@del` withdraws is absent from the
/// final view, which is refused, and present in the original view, which is
/// written.
#[test]
fn an_original_view_the_check_passes_is_built_when_the_final_is_not() {
    let name = "10-a-declaration-a-pending-deletion-withdraws";
    let project = Project::revision_fixture(name);

    for view in [
        &["build", "paper.xtex"][..],
        &["build", "paper.xtex", "--marked"],
    ] {
        let built = project.run(view);
        assert_eq!(built.status.code(), Some(1), "{}", said(&built));
        assert!(!project.0.join("build").exists(), "{view:?} wrote");
    }
    let checked = project.run(&["check", "--original", "paper.xtex"]);
    assert!(checked.status.success(), "{}", said(&checked));
    let built = project.run(&["build", "paper.xtex", "--original"]);
    assert!(built.status.success(), "{}", said(&built));
    assert_eq!(
        fs::read(project.0.join("build/paper.tex")).unwrap(),
        fs::read(fixture(name, "original.tex")).unwrap()
    );
}

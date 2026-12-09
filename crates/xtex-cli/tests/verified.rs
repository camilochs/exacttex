//! `xtex check --verified` stops on an answer inside the freshness window and
//! on no other (#329). The date is the system clock's, or `--now`; the window
//! is 30 days, or `--verify-max-age`. A `--now` that is no date is refused.
#![cfg(unix)]

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(0);

/// A document that cites one entry, and a record in which the entry's own
/// DOI answered, on 2026-08-30, with another author list.
struct Project(PathBuf);

impl Project {
    fn new() -> Self {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("xtex-verified-{}-{id}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("paper.xtex"),
            "\\documentclass{article}\n\\begin{document}\nSee @cite(knuth1984).\n\\bibliography{refs}\n\\end{document}\n",
        )
        .unwrap();
        fs::write(
            root.join("refs.bib"),
            "@book{knuth1984,\n  title = {The TeXbook},\n  author = {Donald E. Knuth and A. Nobody},\n  doi = {10.1000/example}\n}\n",
        )
        .unwrap();
        fs::write(
            root.join(".xtexverified"),
            r#"{"version": 1, "claims": [{"kind": "bib-entry", "target": "knuth1984", "verdict": "partial", "source": "crossref-doi", "fetched_at": "2026-08-30T12:00:00Z", "response_hash": "cafe", "fields": {"title": "The TeXbook", "author": "Donald E. Knuth and A. Nobody", "doi": "10.1000/example"}, "diffs": [{"field": "authors", "in_document": "Donald E. Knuth and A. Nobody", "in_source": "Donald E. Knuth", "severity": "high"}]}]}"#,
        )
        .unwrap();
        Self(root)
    }

    fn check(&self, flags: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_xtex"))
            .args(["check", "--verified"])
            .args(flags)
            .arg("paper.xtex")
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

fn said(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

#[test]
fn an_answer_stops_the_check_inside_the_window_and_not_after_it() {
    let project = Project::new();

    let fresh = project.check(&["--now=2026-09-01T12:00:00Z"]);
    assert_eq!(fresh.status.code(), Some(1), "{}", said(&fresh));
    assert!(said(&fresh).contains("error[XT1018]"), "{}", said(&fresh));

    let old = project.check(&["--now=2026-12-09T12:00:00Z"]);
    assert_eq!(old.status.code(), Some(0), "{}", said(&old));
    assert!(said(&old).contains("101 days ago"), "{}", said(&old));
    assert!(
        said(&old).contains("authors differs"),
        "the old answer is still shown: {}",
        said(&old)
    );
    assert!(!said(&old).contains("error["), "{}", said(&old));

    let widened = project.check(&["--now=2026-12-09T12:00:00Z", "--verify-max-age=120d"]);
    assert_eq!(widened.status.code(), Some(1), "{}", said(&widened));
    assert!(
        said(&widened).contains("error[XT1018]"),
        "{}",
        said(&widened)
    );
}

#[test]
fn a_now_that_is_no_date_is_refused_before_anything_is_replayed() {
    // Replayed, it would put every verdict outside the window: the check
    // would stop nothing and exit with 0.
    let project = Project::new();
    let mistyped = project.check(&["--now=tomorrow"]);
    assert_eq!(mistyped.status.code(), Some(2), "{}", said(&mistyped));
    assert!(said(&mistyped).contains("`--now`"), "{}", said(&mistyped));
    assert!(!said(&mistyped).contains("XT1018"), "{}", said(&mistyped));
}

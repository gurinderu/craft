//! `--all-lenses` under the reviewer's allowed list (realm @nick/craft, node #844) widens the
//! repository's own reviewers, never narrows them: those the run asked for run, and those the list
//! names as `extra:<agent>` run beside them when the session's project declares them; one it names
//! that the project lacks is said not run, with why.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::{Path, PathBuf};

use common::allowed::{declare, start};
use common::{fixture, ids, lens, scout, submit, verdict};
use craft_review::step::StartOptions;
use serde_json::{Map, Value, json};

/// A widened run over a Rust change under `listed`, the project declaring `declared`, the run
/// naming `named`: its directory and the step after the scout.
fn widened(
    out: &Path,
    listed: &[&str],
    declared: &[&str],
    named: Option<&str>,
) -> (tempfile::TempDir, PathBuf, Value) {
    let repo = fixture(true);
    for d in declared {
        declare(repo.path(), d);
    }
    let session = repo.path().to_path_buf();
    let (run, _) = start(repo.path(), out, Some(listed), |o| StartOptions {
        session: Some(session),
        all_lenses: true,
        extra_lenses: named.map(str::to_owned),
        ..o
    });
    let s = submit(&run, json!({"scout-rust": scout("small", &["errors"])}));
    (repo, run, s)
}

fn extras(s: &Value) -> Vec<String> {
    let mut e: Vec<String> = ids(s)
        .into_iter()
        .filter(|id| id.starts_with("extra-"))
        .collect();
    e.sort();
    e
}

/// The run to its end, every task answered with nothing: the finished step and its report.
fn to_the_end(run: &Path, mut s: Value) -> (Value, String) {
    while s.get("done") == Some(&json!(false)) {
        let all: Map<String, Value> = ids(&s)
            .into_iter()
            .map(|id| {
                let a = if id.starts_with("verify-") {
                    verdict(false)
                } else {
                    lens("x", &[])
                };
                (id, a)
            })
            .collect();
        s = submit(run, Value::Object(all));
    }
    let report = std::fs::read_to_string(s["report"].as_str().unwrap()).unwrap();
    (s, report)
}

const LISTED: &[&str] = &["rust:errors", "extra:foo"];

#[test]
fn all_lenses_runs_a_reviewer_the_list_names_that_the_run_did_not() {
    let out = tempfile::tempdir().unwrap();
    let (_repo, run, s) = widened(out.path(), LISTED, &["foo"], None);
    assert_eq!(extras(&s), ["extra-0-foo"], "{s}");
    let (_, report) = to_the_end(&run, s);
    assert!(report.contains("Ran: foo."), "{report}");
}

#[test]
fn all_lenses_says_a_listed_reviewer_the_project_lacks_not_run() {
    let out = tempfile::tempdir().unwrap();
    let (_repo, run, s) = widened(out.path(), LISTED, &[], None);
    assert!(extras(&s).is_empty(), "{s}");
    let (done, report) = to_the_end(&run, s);
    assert!(
        report.contains("coverage gap: foo -- not found among the session project's reviewing agents under .claude/agents")
            && report.contains("extra lens foo the reviewer's allowed list names — not found"),
        "{report}"
    );
    assert_eq!(done["verdict"], json!("Warning"), "{done}");
}

#[test]
fn all_lenses_runs_a_listed_reviewer_beside_one_the_run_named() {
    let out = tempfile::tempdir().unwrap();
    let (_repo, run, s) = widened(out.path(), LISTED, &["foo"], Some("bar"));
    assert_eq!(extras(&s), ["extra-0-bar", "extra-1-foo"], "{s}");
    let (_, report) = to_the_end(&run, s);
    assert!(
        report.contains(
            "Run by `--all-lenses`, though the reviewer's allowed list would cut them: extra:bar."
        ),
        "{report}"
    );
}

#[test]
fn all_lenses_on_a_light_pass_says_a_listed_reviewer_discovery_lacks_not_run() {
    let repo = fixture(true);
    declare(repo.path(), "critic");
    let out = tempfile::tempdir().unwrap();
    let session = repo.path().to_path_buf();
    let (run, _) = start(repo.path(), out.path(), Some(LISTED), |o| StartOptions {
        session: Some(session),
        all_lenses: true,
        light: true,
        ..o
    });
    let s = submit(&run, json!({"scout-rust": scout("small", &["errors"])}));
    assert_eq!(extras(&s), ["extra-0-critic"], "{s}");
    let (done, report) = to_the_end(&run, s);
    assert!(
        report.contains(
            "Run by `--all-lenses`, though the reviewer's allowed list would cut them: extra:critic."
        ) && report.contains("- \u{26a0}\u{fe0f} coverage gap: foo -- not found among the session project's reviewing agents")
            && report.contains("extra lens foo the reviewer's allowed list names — not found"),
        "{report}"
    );
    assert_eq!(done["verdict"], json!("Warning"), "{done}");
}

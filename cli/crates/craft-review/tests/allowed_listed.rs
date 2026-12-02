//! The repository's own reviewers the reviewer's allowed list names (realm @nick/craft, node #844):
//! the list is the composition, so one it names as `extra:<agent>` runs when the session's project
//! declares it as a reviewer, at any depth and asked for or not, and one the project lacks is said
//! not run; the reviewers it cut are named even when no lens runs or the run ends before its
//! lenses, and `--all-lenses` names those it would have cut there too.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::allowed::{declare_reviewer, start};
use common::{fixture, git, ids, lens, scout, submit, verdict};
use craft_review::step::{self, StartOptions};
use serde_json::{Map, Value, json};

/// The run to its end, every task answered with nothing: the finished step.
fn to_the_end(run: &Path, mut s: Value) -> Value {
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
    s
}

fn report(s: &Value) -> String {
    std::fs::read_to_string(s["report"].as_str().unwrap()).unwrap()
}

/// A run over a Rust change in a project declaring `reviewer`, the session's own, under `listed`.
fn declared(listed: &[&str], out: &Path) -> (tempfile::TempDir, std::path::PathBuf, Value) {
    let repo = fixture(true);
    declare_reviewer(repo.path());
    let session = repo.path().to_path_buf();
    let (run, s) = start(repo.path(), out, Some(listed), |o| StartOptions {
        session: Some(session),
        ..o
    });
    (repo, run, s)
}

#[test]
fn a_reviewer_the_list_names_runs_when_the_project_declares_it_on_a_full_pass() {
    let out = tempfile::tempdir().unwrap();
    let (_repo, run, _) = declared(&["rust:errors", "extra:reviewer"], out.path());
    let s = submit(&run, json!({"scout-rust": scout("small", &["errors"])}));
    assert!(ids(&s).contains(&"extra-0-reviewer".to_owned()), "{s}");
    let report = report(&to_the_end(&run, s));
    assert!(
        report.contains("Chosen: named by the reviewer's allowed list.\nRan: reviewer."),
        "{report}"
    );
}

#[test]
fn a_reviewer_the_list_names_that_the_project_lacks_is_said_not_run() {
    let out = tempfile::tempdir().unwrap();
    let (_repo, run, _) = declared(&["rust:errors", "extra:ghost"], out.path());
    let s = submit(&run, json!({"scout-rust": scout("small", &["errors"])}));
    assert!(!ids(&s).iter().any(|id| id.starts_with("extra-")), "{s}");
    let done = to_the_end(&run, s);
    let report = report(&done);
    assert!(
        report.contains("coverage gap: ghost -- not found among the session project's reviewing agents under .claude/agents")
            && report.contains("extra lens ghost the reviewer's allowed list names — not found"),
        "{report}"
    );
    assert_eq!(done["verdict"], json!("Warning"), "{done}");
}

#[test]
fn a_list_with_no_lens_of_the_change_still_names_the_reviewers_it_cut() {
    let (repo, out) = (fixture(true), tempfile::tempdir().unwrap());
    let (run, s) = start(
        repo.path(),
        out.path(),
        Some(&["general:correctness"]),
        |o| StartOptions {
            extra_lenses: Some("reviewer".into()),
            ..o
        },
    );
    let report = report(&to_the_end(&run, s));
    assert!(
        report.contains("Cut by the reviewer's allowed list: extra:reviewer."),
        "{report}"
    );
}

#[test]
fn a_run_ended_before_its_lenses_names_the_reviewers_the_list_cut_or_would_cut() {
    for (widened, line) in [
        (false, "Cut by the reviewer's allowed list: extra:ghost."),
        (
            true,
            "Run by `--all-lenses`, though the reviewer's allowed list would cut them: extra:ghost.",
        ),
    ] {
        let (repo, out) = (fixture(true), tempfile::tempdir().unwrap());
        git(
            repo.path(),
            &["update-ref", "refs/remotes/origin/main", "HEAD"],
        );
        let (_, s) = start(repo.path(), out.path(), Some(&["rust:errors"]), |o| {
            StartOptions {
                extra_lenses: Some("ghost".into()),
                all_lenses: widened,
                ..o
            }
        });
        let report = report(&s);
        assert!(report.contains(line), "{report}");
    }
}

#[test]
fn reviewers_running_alone_that_die_are_said_not_run_never_a_stop() {
    let out = tempfile::tempdir().unwrap();
    let (_repo, run, s) = declared(&["general:correctness", "extra:reviewer"], out.path());
    assert_eq!(ids(&s), ["extra-0-reviewer"], "{s}");
    // No answer at all, on every retry: the agent died, as an unknown agent type does.
    let mut s = submit(&run, json!({}));
    for _ in 0..5 {
        if s["done"] == json!(true) || !ids(&s).contains(&"extra-0-reviewer".to_owned()) {
            break;
        }
        s = step::submit(&run, None).unwrap();
    }
    assert!(s.get("stopped").is_none(), "{s}");
    let done = to_the_end(&run, s);
    let report = report(&done);
    assert_eq!(done["verdict"], json!("Warning"), "{done}");
    assert!(
        report.contains("extra lens reviewer the reviewer's allowed list names — returned nothing"),
        "{report}"
    );
}

//! The reviewer's allowed lenses and the repository's own reviewers (realm @nick/craft, node #844):
//! under a list no reviewer is discovered, a named one runs only when the list names it as
//! `extra:<agent>`, the report naming each it cut, and `--all-lenses` runs them all and names what
//! the list would have cut.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::allowed::{notes, start, state};
use common::{fixture, ids, lens, scout, submit, verdict};
use craft_review::step::StartOptions;
use serde_json::{Map, Value, json};

/// A reviewer the project declares, which a light pass would discover.
fn declare_reviewer(repo: &Path) {
    let agents = repo.join(".claude").join("agents");
    std::fs::create_dir_all(&agents).unwrap();
    std::fs::write(
        agents.join("reviewer.md"),
        "---\nname: reviewer\ndescription: Cold review of a finished batch. Not for writing fixes.\ntools: Read, Grep, Bash\n---\nBody.\n",
    )
    .unwrap();
}

fn extras(s: &Value) -> Vec<String> {
    ids(s)
        .into_iter()
        .filter(|id| id.starts_with("extra-"))
        .collect()
}

/// The run to its end, every task answered with nothing: the report.
fn report_at_end(run: &Path, mut s: Value) -> String {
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
    std::fs::read_to_string(s.get("report").and_then(Value::as_str).unwrap()).unwrap()
}

#[test]
fn a_light_pass_under_a_list_discovers_no_reviewer() {
    let repo = fixture(true);
    declare_reviewer(repo.path());
    let out = tempfile::tempdir().unwrap();
    let (run, _) = start(repo.path(), out.path(), Some(&["rust:errors"]), |o| {
        StartOptions { light: true, ..o }
    });
    let s = submit(&run, json!({"scout-rust": scout("small", &["errors"])}));
    assert!(extras(&s).is_empty(), "{:?}", ids(&s));
    let said = notes(&state(&run));
    assert!(
        said.contains("the project's own reviewers are not discovered"),
        "{said}"
    );
}

#[test]
fn a_named_reviewer_runs_only_when_the_list_names_it_the_rest_cut_and_said() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let listed: &[&str] = &["rust:errors", "extra:reviewer"];
    let (run, _) = start(repo.path(), out.path(), Some(listed), |o| StartOptions {
        extra_lenses: Some("reviewer, ghost".into()),
        ..o
    });
    let s = submit(&run, json!({"scout-rust": scout("small", &["errors"])}));
    assert_eq!(extras(&s), ["extra-0-reviewer"]);
    let report = report_at_end(&run, s);
    assert!(
        report.contains("Cut by the reviewer's allowed list: extra:ghost."),
        "{report}"
    );
    assert!(!report.contains("coverage gap: ghost"), "{report}");
}

#[test]
fn all_lenses_runs_every_named_reviewer_and_names_what_the_list_would_cut() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let (run, _) = start(repo.path(), out.path(), Some(&["rust:errors"]), |o| {
        StartOptions {
            extra_lenses: Some("reviewer".into()),
            all_lenses: true,
            ..o
        }
    });
    let s = submit(&run, json!({"scout-rust": scout("small", &["errors"])}));
    assert_eq!(extras(&s), ["extra-0-reviewer"]);
    let report = report_at_end(&run, s);
    assert!(
        report.contains(
            "Run by `--all-lenses`, though the reviewer's allowed list would cut them: extra:reviewer."
        ),
        "{report}"
    );
}

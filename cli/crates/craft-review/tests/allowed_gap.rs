//! The reviewer's allowed lenses at the edges of a run (realm @nick/craft, node #844): a part the
//! list leaves with no lens is a coverage gap that holds the verdict, `--all-lenses` runs every lens
//! and names what the list would have cut, and a later round keeps to the list the run started with.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::allowed::{notes, start, state};
use common::{fixture, ids, scout, submit};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

#[test]
fn all_lenses_runs_every_lens_and_names_what_the_list_would_have_cut() {
    let (repo, out) = (fixture(true), tempfile::tempdir().unwrap());
    let (run, s) = start(repo.path(), out.path(), Some(&["rust:tests"]), |o| {
        StartOptions {
            all_lenses: true,
            ..o
        }
    });
    let rust = craft_review::profile::Profile::load("rust").unwrap();
    let every = serde_json::to_string(&rust.roster()).unwrap();
    let prompt = common::prompt_of(&s["tasks"][0]);
    let conditional: Vec<&str> = rust
        .lenses
        .iter()
        .filter(|l| l.conditional)
        .map(|l| l.id.as_str())
        .collect();
    let conditional = serde_json::to_string(&conditional).unwrap();
    assert!(
        prompt.contains(&format!("choose from {every}."))
            && prompt.contains(&format!("EXCEPT {conditional} —")),
        "the scout is offered every lens: {prompt}"
    );
    let s = submit(&run, json!({"scout-rust": scout("small", &["errors"])}));
    assert_eq!(
        ids(&s),
        [
            "lens-rust-errors-r1",
            "lens-rust-correctness-r1",
            "lens-rust-intent-r1",
            "lens-rust-tests-r1"
        ]
    );
    let st = state(&run);
    assert_eq!(
        st["tracks"][0]["plan"]["allowed"],
        json!({"listed": ["tests"], "cut": ["errors", "correctness", "intent"], "widened": true})
    );
    assert!(
        notes(&st).contains("every lens may run (`--all-lenses`), though the reviewer's allowed list names only rust:tests"),
        "{}",
        notes(&st)
    );
    let done = finish(&run, &s);
    let report = std::fs::read_to_string(done["report"].as_str().unwrap()).unwrap();
    assert!(
        report.contains("Run by `--all-lenses`, though the reviewer's allowed list would cut them: errors, correctness, intent."),
        "{report}"
    );
}

/// Answers each lens of `s` with no findings, past any critic: the finished step.
fn finish(run: &Path, s: &Value) -> Value {
    let lenses: serde_json::Map<String, Value> = ids(s)
        .into_iter()
        .map(|id| (id.clone(), common::lens(&id, &[])))
        .collect();
    let s = step::submit(run, Some(&lenses)).unwrap();
    common::past_critic(run, s)
}

#[test]
fn a_part_the_list_leaves_with_no_lens_is_named_unread_and_holds_the_verdict() {
    let (repo, out) = (fixture(true), tempfile::tempdir().unwrap());
    let (run, _) = start(
        repo.path(),
        out.path(),
        Some(&["rust:negative-space"]),
        |o| o,
    );
    let done = submit(&run, json!({"scout-rust": scout("small", &["errors"])}));
    assert!(done.get("tasks").is_none(), "no lens goes to it: {done}");
    assert_eq!(done["verdict"], json!("Warning"), "{done}");
    let report = std::fs::read_to_string(done["report"].as_str().unwrap()).unwrap();
    assert!(
        report.contains("rust part the reviewer's allowed list left with no lens")
            && report.contains("NOT reviewed by any lens: src/lib.rs")
            && report.contains(
                "Cut by the reviewer's allowed list: errors, correctness, intent, tests."
            )
            && report.contains("a coverage gap holds it at Warning"),
        "{report}"
    );
}

#[test]
fn a_later_round_keeps_to_the_list_the_run_started_with() {
    let (repo, out) = (fixture(true), tempfile::tempdir().unwrap());
    common::sized(repo.path(), "medium");
    let (run, _) = start(
        repo.path(),
        out.path(),
        Some(&["rust:errors", "rust:tests"]),
        |o| o,
    );
    let s = submit(&run, json!({"scout-rust": scout("medium", &["errors"])}));
    assert_eq!(ids(&s), ["lens-rust-errors-r1", "lens-rust-tests-r1"]);
    assert_eq!(
        state(&run)["context"]["allowed"]["lenses"],
        json!(["rust:errors", "rust:tests"])
    );
    let first: serde_json::Map<String, Value> = ids(&s)
        .into_iter()
        .map(|id| {
            let found = if id.contains("-errors-") {
                vec![common::finding("Medium", 1)]
            } else {
                Vec::new()
            };
            (id.clone(), common::lens(&id, &found))
        })
        .collect();
    let s = step::submit(&run, Some(&first)).unwrap();
    assert_eq!(ids(&s), ["lens-rust-errors-r2"]);
}

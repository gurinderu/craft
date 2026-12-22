//! A branch's periodic re-read (`fullEvery`) runs at light depth whatever depth was asked, and its
//! report and record say so; a first round and the other re-reads of the whole diff keep the depth
//! asked (realm @nick/craft, node #1057).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::{fixture, git, ids, lens, scout, submit};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

/// The options of a run in `<runs>/<name>`, which looks for earlier rounds in `runs`.
fn at(repo: &Path, runs: &Path, name: &str) -> StartOptions {
    StartOptions {
        run_dir: runs.join(name),
        ..common::opts(repo, runs)
    }
}

/// Runs `opts` to its end with every lens finding nothing: the run's state as it started and the
/// finished step.
fn run(opts: &StartOptions) -> (Value, Value) {
    let mut s = step::start(opts).unwrap();
    let started = state(&opts.run_dir);
    while s["done"] == json!(false) {
        let mut answers = serde_json::Map::new();
        for id in ids(&s) {
            let a = if id.starts_with("scout-") {
                scout("small", &["errors"])
            } else if let Some(rest) = id.strip_prefix("lens-rust-") {
                lens(rest.split('-').next().unwrap(), &[])
            } else {
                assert!(id.starts_with("dedup-"), "{id}");
                json!({"groups": []})
            };
            answers.insert(id, a);
        }
        s = submit(&opts.run_dir, Value::Object(answers));
    }
    (started, s)
}

fn state(run: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(run.join("state.json")).unwrap()).unwrap()
}

fn report(done: &Value) -> String {
    std::fs::read_to_string(done["report"].as_str().unwrap()).unwrap()
}

/// The depth the run's record files, as the filing reads it off the run's state.
fn filed_depth(run: &Path) -> String {
    let state = craft_review::state::load(run).unwrap();
    craft_review::filing::Ctx::of(&state, "9.9.9", "").depth
}

/// A fix commit, so the round after the first has commits of its own.
fn fix(repo: &Path, n: u8) {
    std::fs::write(
        repo.join("src/lib.rs"),
        format!("pub fn f() -> u8 {{ {n} }}\n"),
    )
    .unwrap();
    git(repo, &["commit", "-qam", "fix: f"]);
}

#[test]
fn a_periodic_re_read_asked_at_full_depth_runs_light_and_says_why() {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    let runs = runs.path();
    let first = StartOptions {
        full_every: 2,
        ..at(repo.path(), runs, "r1")
    };
    let (started, done) = run(&first);
    assert_eq!(
        started["light"],
        json!(false),
        "a first round keeps its depth"
    );
    assert_eq!(done["reReview"].get("lightened"), None);
    assert_eq!(filed_depth(&runs.join("r1")), "full");

    fix(repo.path(), 2);
    let (started, done) = run(&StartOptions {
        full_every: 2,
        ..at(repo.path(), runs, "r2")
    });
    assert_eq!(started["light"], json!(true), "{started}");
    assert_eq!(
        started["extra"]["how"],
        json!("off"),
        "the repository's own reviewers stay as a full review asked them"
    );
    assert_eq!(done["reReview"]["scope"], json!("rescan"));
    assert_eq!(done["reReview"]["lightened"], json!(true), "{done}");
    assert_eq!(filed_depth(&runs.join("r2")), "light");
    assert_eq!(
        done["verdict"],
        json!("Warning"),
        "a light round never approves"
    );
    let text = report(&done);
    assert!(
        text.contains("this periodic re-read ran at light depth, not the full depth asked"),
        "{text}"
    );
    assert!(
        text.contains("full depth was asked, but this round was the branch's periodic re-read"),
        "{text}"
    );
    assert!(
        !text.contains("Re-run without `depth`"),
        "a periodic round is not made full by asking for full depth: {text}"
    );
}

#[test]
fn a_periodic_re_read_asked_light_lowers_nothing() {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    let runs = runs.path();
    run(&at(repo.path(), runs, "r1"));
    fix(repo.path(), 2);
    let (started, done) = run(&StartOptions {
        full_every: 2,
        light: true,
        ..at(repo.path(), runs, "r2")
    });
    assert_eq!(started["light"], json!(true));
    assert_eq!(done["reReview"].get("lightened"), None, "{done}");
    assert!(!report(&done).contains("not the full depth asked"));
}

#[test]
fn another_re_read_of_the_whole_diff_keeps_the_depth_asked() {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    let runs = runs.path();
    run(&at(repo.path(), runs, "r1"));
    // No commit since round 1: the whole diff is read again because nothing changed.
    let (started, done) = run(&at(repo.path(), runs, "r2"));
    assert_eq!(done["reReview"]["scope"], json!("rescan"));
    assert_eq!(started["light"], json!(false), "{started}");
    assert_eq!(done["reReview"].get("lightened"), None);
    assert_eq!(filed_depth(&runs.join("r2")), "full");
}

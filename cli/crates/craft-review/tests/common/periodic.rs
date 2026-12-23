//! A branch's rounds run to their end with every lens finding nothing, for the tests of the depth a
//! whole-diff re-read runs at (realm @nick/craft, node #1057).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

use std::path::Path;

use super::{git, ids, lens, scout, submit};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

/// The options of a run in `<runs>/<name>`, which looks for earlier rounds in `runs`.
pub fn at(repo: &Path, runs: &Path, name: &str) -> StartOptions {
    StartOptions {
        run_dir: runs.join(name),
        ..super::opts(repo, runs)
    }
}

/// Runs `opts` to its end with every lens finding nothing: the run's state as it started and the
/// finished step.
pub fn run(opts: &StartOptions) -> (Value, Value) {
    let s = step::start(opts).unwrap();
    let started = state(&opts.run_dir);
    (started, finish(&opts.run_dir, s))
}

/// Answers every task of `s` until the run in `run` is done.
pub fn finish(run: &Path, mut s: Value) -> Value {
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
        s = submit(run, Value::Object(answers));
    }
    s
}

pub fn state(run: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(run.join("state.json")).unwrap()).unwrap()
}

pub fn report(done: &Value) -> String {
    std::fs::read_to_string(done["report"].as_str().unwrap()).unwrap()
}

/// The depth the run's record files, as the filing reads it off the run's state.
pub fn filed_depth(run: &Path) -> String {
    let state = craft_review::state::load(run).unwrap();
    craft_review::filing::Ctx::of(&state, "9.9.9", "").depth
}

/// Starts `opts`, answers its scout and stops the run on the usage limit: a round that ends
/// INCOMPLETE and leaves its link.
pub fn stop_on_limit(opts: &StartOptions) {
    step::start(opts).unwrap();
    submit(
        &opts.run_dir,
        json!({"scout-rust": scout("small", &["errors"])}),
    );
    let said = step::Said {
        limit: Some("You've hit your limit"),
        ..step::Said::default()
    };
    step::submit_with(&opts.run_dir, None, &said).unwrap();
}

/// The round `run` started (`started`) and finished (`done`) at the full depth asked: not light,
/// not lowered, filed full.
pub fn assert_full(started: &Value, done: &Value, run: &Path) {
    assert_eq!(started["light"], json!(false), "{started}");
    assert_eq!(done["reReview"].get("lightened"), None, "{done}");
    assert_eq!(filed_depth(run), "full");
    assert!(
        !report(done).contains("periodic re-read"),
        "{}",
        report(done)
    );
}

/// A fix commit, so the round after the last has commits of its own.
pub fn fix(repo: &Path, n: u8) {
    edit(repo, n);
    git(repo, &["commit", "-qam", "fix: f"]);
}

/// A tracked edit left uncommitted.
pub fn edit(repo: &Path, n: u8) {
    std::fs::write(
        repo.join("src/lib.rs"),
        format!("pub fn f() -> u8 {{ {n} }}\n"),
    )
    .unwrap();
}

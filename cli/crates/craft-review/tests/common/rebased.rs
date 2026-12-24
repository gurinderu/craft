//! A branch rewritten under its chain of rounds, and the runs after it that stop before their
//! verdict, for the tests of what an unfinished round keeps named (realm @nick/craft, node #1059).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

use std::path::Path;

use super::rounds::{at, found, round_one};
use super::{assert_contains_all, git, ids, lens, scout, submit};
use craft_review::step::{self, Said, StartOptions};
use serde_json::{Map, Value, json};

/// Round 1 with three open findings, then the branch rewritten under it; round 1's head.
pub fn rewritten(repo: &Path, runs: &Path) -> String {
    let r1 = round_one(repo, runs);
    rewrite(repo, "feat: add f, reworded");
    r1
}

/// Rewrites `HEAD` under the chain again, with `message` for its own and as a comment in the code:
/// a commit of another patch, over which no chain is carried.
pub fn rewrite(repo: &Path, message: &str) {
    let lib = repo.join("src/lib.rs");
    let text = std::fs::read_to_string(&lib).unwrap();
    std::fs::write(&lib, format!("{text}// {message}\n")).unwrap();
    git(repo, &["commit", "--amend", "-qam", message]);
}

/// How a run stops before its verdict.
#[derive(Clone, Copy)]
pub enum Stop {
    /// Killed: its link filed later from its saved state.
    Killed,
    /// Held on the account's usage limit.
    Limit,
}

/// The run `name`, `fresh` or not, stopped by `stop` after its scout — and, with `own`, after its
/// errors lens reported a Medium of its own (`W: f overflows`).
pub fn stopped(repo: &Path, runs: &Path, name: &str, fresh: bool, own: bool, stop: Stop) {
    let run = runs.join(name);
    step::start(&StartOptions {
        fresh,
        ..at(repo, runs, name)
    })
    .unwrap();
    let s = submit(&run, json!({"scout-rust": scout("small", &["errors"])}));
    if own {
        let mut answers = Map::new();
        for id in ids(&s) {
            let rest = id.strip_prefix("lens-rust-").unwrap();
            let name = rest.split('-').next().unwrap().to_owned();
            let mine = [found("Medium", "RS-W", "W: f overflows")];
            let first = if name == "errors" { &mine[..] } else { &[] };
            answers.insert(id, lens(&name, first));
        }
        submit(&run, Value::Object(answers));
    }
    match stop {
        Stop::Killed => {
            let why = craft_review::rereview::interrupted::file_saved(&run);
            assert!(why.is_none(), "{why:?}");
        }
        Stop::Limit => {
            let said = Said {
                limit: Some("You've hit your limit"),
                ..Said::default()
            };
            let s = step::submit_with(&run, None, &said).unwrap();
            assert_eq!(s["stopped"]["cause"], json!("limit"), "{s}");
        }
    }
}

/// The run `name`, `fresh` or not, driven to its end with its errors lens dead: an INCOMPLETE
/// verdict.
pub fn incomplete(repo: &Path, runs: &Path, name: &str, fresh: bool) -> Value {
    incomplete_of(&StartOptions {
        fresh,
        ..at(repo, runs, name)
    })
}

/// [`incomplete`] of the run `asked`.
pub fn incomplete_of(asked: &StartOptions) -> Value {
    let run = asked.run_dir.clone();
    let mut s = step::start(asked).unwrap();
    while s["done"] == json!(false) {
        let mut answers = Map::new();
        for id in ids(&s) {
            let a = if id.starts_with("scout-") {
                scout("small", &["errors"])
            } else if id == "lens-rust-errors-r1" {
                continue;
            } else if let Some(rest) = id.strip_prefix("lens-rust-") {
                lens(rest.split('-').next().unwrap(), &[])
            } else if id.starts_with("dedup-") {
                json!({"groups": []})
            } else {
                assert!(id.starts_with("adjudicate-"), "{id}");
                json!({"status": "still-open", "currentLine": 1, "note": "", "invariant": "i", "attack": ""})
            };
            answers.insert(id, a);
        }
        s = submit(&run, Value::Object(answers));
    }
    assert!(s["verdict"].as_str().unwrap().contains("INCOMPLETE"), "{s}");
    s
}

/// The rounds a step names without judging, outermost first: each one's round, head and count of
/// open findings, down its chain of earlier ones.
pub fn chain_named(done: &Value) -> Vec<(Value, Value, Value)> {
    let mut out = Vec::new();
    let mut n = &done["reReview"]["notCarried"];
    while n.is_object() {
        out.push((n["round"].clone(), n["head"].clone(), n["open"].clone()));
        n = &n["earlier"];
    }
    out
}

/// Says each of `rounds` — a round number and its head — exactly once in `text`.
pub fn names_once(text: &str, rounds: &[(u32, &str)]) {
    for (round, head) in rounds {
        let line = format!("of round {round} at `{}`", head.get(..12).unwrap());
        assert_eq!(text.matches(&line).count(), 1, "{line}: {text}");
    }
}

/// Round 1's three open findings, named in `done` and its report as the innermost round.
pub fn names_round_one(done: &Value, text: &str, r1: &str) {
    assert_eq!(
        chain_named(done).last(),
        Some(&(json!(1), json!(r1), json!(3)))
    );
    assert_contains_all(
        text,
        &[
            &format!(
                "3 open finding(s) (2 Medium+) of round 1 at `{}`",
                r1.get(..12).unwrap()
            ),
            "- **High** `src/lib.rs:1` — X: f returns 1",
        ],
    );
}

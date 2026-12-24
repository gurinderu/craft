//! A round that ended INCOMPLETE and the one after it (realm @nick/craft, node #1058): a branch
//! changing two files, whose first round loses some of its tasks.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

use std::path::Path;

use super::rounds::{at, commit};
use super::{ids, lens, prompt_of, scout, submit, verdict};
use craft_review::step::{self, StartOptions};
use serde_json::{Map, Value, json};

/// The lenses a small plan of the change runs in its first round.
pub const LENSES: [&str; 4] = ["errors", "correctness", "intent", "tests"];

/// The branch of [`super::rounds::repo`] with `src/other.rs` changed beside `src/lib.rs`.
pub fn branch() -> tempfile::TempDir {
    let repo = super::rounds::repo();
    commit(repo.path(), "src/other.rs", "pub fn g() -> u8 { 1 }\n");
    repo
}

/// Drives `run` from `s` to its end, giving no answer to the tasks `lost` names by the start of
/// their id: the correctness lens finds `found` in its first round, every verifier confirms.
pub fn drive(run: &Path, mut s: Value, lost: &[&str], found: &[Value]) -> Value {
    while s["done"] == json!(false) {
        let mut answers = Map::new();
        for id in ids(&s) {
            if lost.iter().any(|l| id.starts_with(l)) {
                continue;
            }
            let a = if id.starts_with("scout-") {
                scout("small", &["errors"])
            } else if let Some(rest) = id.strip_prefix("lens-rust-") {
                let name = rest.split('-').next().unwrap();
                let mine = rest == "correctness-r1";
                lens(name, if mine { found } else { &[] })
            } else if id.starts_with("adjudicate-") {
                json!({"status": "still-open", "currentLine": 1, "note": "", "invariant": "i", "attack": ""})
            } else if id.starts_with("dedup-") {
                json!({"groups": []})
            } else if id.starts_with("verify-batch-") {
                let mut one = verdict(false);
                one["index"] = json!(0);
                json!({"verdicts": [one]})
            } else {
                assert!(id.starts_with("verify-"), "{id}");
                verdict(false)
            };
            answers.insert(id, a);
        }
        s = submit(run, Value::Object(answers));
    }
    s
}

/// Runs `asked` to its end as [`drive`] does.
pub fn round(asked: &StartOptions, lost: &[&str], found: &[Value]) -> Value {
    drive(&asked.run_dir, step::start(asked).unwrap(), lost, found)
}

/// Round 1 of `repo`, as `ask` would have it, INCOMPLETE for its errors lens never answered.
pub fn incomplete(repo: &Path, runs: &Path, ask: impl Fn(&mut StartOptions)) -> Value {
    let mut asked = at(repo, runs, "r1");
    ask(&mut asked);
    let done = round(&asked, &["lens-rust-errors"], &[]);
    let verdict = done["verdict"].as_str().unwrap();
    assert!(verdict.contains("INCOMPLETE"), "{done}");
    done
}

/// Answers every task of `asked`'s first step — its scout, its adjudicators — and returns the step
/// after it: the lenses, when any is sent.
pub fn past_scout(asked: &StartOptions) -> Value {
    let s = step::start(asked).unwrap();
    let answers: Map<String, Value> = ids(&s)
        .into_iter()
        .map(|id| {
            let a = if id.starts_with("scout-") {
                scout("small", &["errors"])
            } else {
                assert!(id.starts_with("adjudicate-"), "{id}");
                json!({"status": "still-open", "currentLine": 1, "note": "", "invariant": "i", "attack": ""})
            };
            (id, a)
        })
        .collect();
    submit(&asked.run_dir, Value::Object(answers))
}

/// Each lens `s` sends, with its prompt.
pub fn lenses(s: &Value) -> Vec<(String, String)> {
    let tasks = s["tasks"].as_array().unwrap();
    tasks
        .iter()
        .filter_map(|t| {
            let rest = t["id"].as_str()?.strip_prefix("lens-rust-")?;
            Some((rest.split('-').next()?.to_owned(), prompt_of(t)))
        })
        .collect()
}

/// The names of the lenses `s` sends.
pub fn names(s: &Value) -> Vec<String> {
    lenses(s).into_iter().map(|(n, _)| n).collect()
}

/// The prompt of the lens `name` of `s`.
#[track_caller]
pub fn prompt(s: &Value, name: &str) -> String {
    let found = lenses(s).into_iter().find(|(n, _)| n == name);
    assert!(found.is_some(), "no {name} in {s}");
    found.unwrap().1
}

/// Asserts `prompt` reads the whole branch.
#[track_caller]
pub fn whole(prompt: &str) {
    assert!(prompt.contains("--merge-base 'origin/main'"), "{prompt}");
}

/// Asserts `prompt` reads `file` alone, from `commit`.
#[track_caller]
pub fn only(prompt: &str, commit: &str, file: &str) {
    let range = format!("--merge-base '{commit}'");
    assert!(prompt.contains(&range), "{range}: {prompt}");
    assert!(
        prompt.contains(&format!("':(literal){file}'")),
        "{file}: {prompt}"
    );
    assert!(!prompt.contains("origin/main'"), "{prompt}");
}

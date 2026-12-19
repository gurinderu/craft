//! A run driven to its end with every task answered alike, for the memory's tests: the recall
//! answers what it is handed, `errors` reports the findings, each verifier confirms all, each
//! judge says its first pair is the record's and each adjudicator finds its prior still open.

#![expect(
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

pub fn git_out(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

/// Every task asked, by id, and the prompts of the verifiers.
#[derive(Default)]
pub struct Asked {
    pub ids: Vec<String>,
    pub verifiers: String,
    /// The finished run's report, read before its directory goes.
    pub report: String,
}

/// Answers every task of `s` until the run is done: the recall answers `recall`, `errors` reports
/// `found`, each verifier confirms all, each judge says its first pair is the record's, each
/// adjudicator finds its prior still open and each carry-check finds its code changed.
pub fn drive(run: &Path, s: Value, found: &[Value], recall: &Value) -> (Value, Asked) {
    drive_with(run, s, found, recall, false)
}

/// As [`drive`], each verifier refuting all when `refute`.
pub fn drive_with(
    run: &Path,
    mut s: Value,
    found: &[Value],
    recall: &Value,
    refute: bool,
) -> (Value, Asked) {
    let mut asked = Asked::default();
    while s["done"] == json!(false) {
        let mut answers = serde_json::Map::new();
        for (i, id) in super::ids(&s).into_iter().enumerate() {
            asked.ids.push(id.clone());
            let a = if id.starts_with("scout-") {
                super::scout("small", &["errors"])
            } else if id == "memory-recall" {
                recall.clone()
            } else if let Some(rest) = id.strip_prefix("lens-") {
                let name = rest.split('-').nth(1).unwrap();
                let mine = name == "errors" && rest.starts_with("rust-");
                super::lens(name, if mine { found } else { &[] })
            } else if id.starts_with("adjudicate-") {
                json!({"status": "still-open", "currentLine": 0, "note": "", "invariant": "i", "attack": ""})
            } else if id.starts_with("carry-") {
                json!({"changed": true, "reason": "the code around it was edited"})
            } else if id.starts_with("rule-judge") {
                json!({"verdicts": [{"pair": 0, "covered": true, "violates": false, "why": "the constant is the rule's"}]})
            } else if id == "match-judge" {
                json!({"verdicts": []})
            } else if id.starts_with("dedup-") {
                json!({"groups": []})
            } else {
                assert!(id.starts_with("verify-"), "{id}");
                asked.verifiers.push_str(&super::prompt_of(&s["tasks"][i]));
                if !id.starts_with("verify-batch-") {
                    answers.insert(id, super::verdict(refute));
                    continue;
                }
                let v: Vec<Value> = (0..found.len().max(1)).map(|i| json!({"index": i, "refuted": refute, "citedLineMatches": true, "reachable": true, "premiseSupported": true, "behaviourIntended": false, "narrowEdgeCase": false, "testStrengthOnly": false, "harmSupported": false, "confirmedHarmLevel": "none", "reason": "seen"})).collect();
                json!({"verdicts": v})
            };
            answers.insert(id, a);
        }
        s = super::submit(run, Value::Object(answers));
    }
    asked.report = std::fs::read_to_string(s["report"].as_str().unwrap()).unwrap();
    (s, asked)
}

pub fn nothing() -> Value {
    json!({"backend": "none", "why": "no memory configured", "decisions": []})
}

//! The review of the flag's trunk driven to its end, every task answered.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

use std::path::Path;

use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

use super::super::remembered::{Asked, nothing};
use super::super::{ids, lens, opts, prompt_of, scout, submit, verdict};
use super::{CLAIM, merged_flag};

/// The `errors` lens's answer to its `prompt`: the flag finding set aside on the record the prompt
/// hands it, its ground checked and its intent quoted against the history it was shown.
fn setting_aside(prompt: &str) -> Value {
    let id = prompt
        .lines()
        .find_map(|l| l.strip_prefix("BEGIN RECORD "))
        .and_then(|r| r.split(' ').next())
        .unwrap();
    let history = prompt
        .lines()
        .find_map(|l| l.trim().strip_prefix("History: "))
        .unwrap();
    let mut answer = lens("errors", &[]);
    answer["setAside"] = json!([{
        "record": id,
        "finding": {"severity": "Medium", "title": "the flag is never turned on", "file": "src/lib.rs", "line": 1, "why": "dead feature", "harm": "the feature stays unreachable until an operator turns it on", "harmLevel": "operator-recovery"},
        "groundCheckedAt": "src/lib.rs:1 FLAG is false and nothing reads it yet",
        "groundHolds": true,
        "intent": {"claim": CLAIM, "checkedAgainst": format!("History: {history}")}
    }]);
    answer
}

/// One run over the fixture with the launcher's decision on the flag, linking pull request #5 when
/// `linked`; every task answered, the `errors` lens setting the flag finding aside.
pub fn run(linked: bool) -> (Value, Asked, String) {
    let (repo, base) = merged_flag();
    let out = tempfile::tempdir().unwrap();
    run_in(repo.path(), &base, &out.path().join("r1"), linked, true)
}

/// A run of the review of `repo` from `base` in `out`, as [`run`]; the `errors` lens sets the flag
/// finding aside only when `aside`.
pub fn run_in(
    repo: &Path,
    base: &str,
    out: &Path,
    linked: bool,
    aside: bool,
) -> (Value, Asked, String) {
    let mut record = json!({
        "kind": "decision", "title": "the flag ships off", "body": CLAIM,
        "scope": "src/lib.rs", "author": "rev", "date": "2026-05-04", "line": 1, "lens": "errors"
    });
    if linked {
        record["links"] = json!(["https://github.com/owner/repo/pull/5"]);
    }
    let mut s = step::start(&StartOptions {
        base: Some(base.to_owned()),
        run_dir: out.to_path_buf(),
        recall: true,
        prior_decisions: Some(Ok(json!([record]))),
        ..opts(repo, out.parent().unwrap())
    })
    .unwrap();
    let dir = out.to_path_buf();
    let (mut asked, mut lens_prompt) = (Asked::default(), String::new());
    while s["done"] == json!(false) {
        let mut answers = serde_json::Map::new();
        for (i, id) in ids(&s).into_iter().enumerate() {
            asked.ids.push(id.clone());
            let a = if id.starts_with("scout-") {
                scout("small", &["errors"])
            } else if id == "memory-recall" {
                nothing()
            } else if aside && id.starts_with("lens-rust-errors-") {
                lens_prompt = prompt_of(&s["tasks"][i]);
                setting_aside(&lens_prompt)
            } else if let Some(rest) = id.strip_prefix("lens-") {
                lens(rest.split('-').nth(1).unwrap(), &[])
            } else if id.starts_with("carry-") {
                json!({"changed": false, "reason": "the flag is still off and unread"})
            } else if id == "match-judge" {
                json!({"verdicts": []})
            } else {
                assert!(id.starts_with("verify-"), "{id}");
                asked.verifiers.push_str(&prompt_of(&s["tasks"][i]));
                if id.starts_with("verify-batch-") {
                    json!({"verdicts": [{"index": 0, "refuted": false, "citedLineMatches": true, "reachable": true, "premiseSupported": true, "behaviourIntended": false, "narrowEdgeCase": false, "testStrengthOnly": false, "harmSupported": false, "confirmedHarmLevel": "none", "reason": "seen"}]})
                } else {
                    verdict(false)
                }
            };
            answers.insert(id, a);
        }
        s = submit(&dir, Value::Object(answers));
    }
    asked.report = std::fs::read_to_string(s["report"].as_str().unwrap()).unwrap();
    (s, asked, lens_prompt)
}

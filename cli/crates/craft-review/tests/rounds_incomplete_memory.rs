//! A round its driver stops after its memory set a finding aside, while a project rule's judge is
//! still out, keeps that finding in its link as the memory's word, as a finished round would
//! (realm @nick/craft, node #982).

mod common;

use common::{fixture, ids, lens, opts, scout, submit, titled};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

#[test]
fn a_finding_the_memory_set_aside_stays_in_an_incomplete_link() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let run = out.path().join("run");
    let head = common::remembered::git_out(repo.path(), &["rev-parse", "HEAD"]);
    let rejected = json!([{
        "kind": "decision", "title": "f returns the wrong constant", "body": "1 is the intended value",
        "scope": "src/lib.rs", "author": "rev", "date": "2026-05-01", "commit": head,
        "line": 1, "lens": "errors"
    }]);
    let recall = json!({
        "backend": "repo", "why": "the .craft/memory directory", "decisions": [],
        "rules": [{"id": "rule-0123456789", "title": "f may go undocumented", "body": "it is internal", "scope": "src", "status": "active"}]
    });
    step::start(&StartOptions {
        recall: true,
        prior_decisions: Some(Ok(rejected)),
        ..opts(repo.path(), out.path())
    })
    .unwrap();
    submit(
        &run,
        json!({"scout-rust": scout("small", &["errors"]), "memory-recall": recall}),
    );
    let found = [
        titled("Medium", 1, "f returns the wrong constant"),
        titled("Medium", 5, "f is not documented"),
    ];
    let mut s = submit(
        &run,
        json!({
            "lens-rust-errors-r1": lens("errors", &found),
            "lens-rust-correctness-r1": lens("correctness", &[]),
            "lens-rust-intent-r1": lens("intent", &[]),
            "lens-rust-tests-r1": lens("tests", &[]),
        }),
    );
    if ids(&s) == ["dedup-rust"] {
        s = submit(&run, json!({"dedup-rust": {"groups": []}}));
    }
    let v: Vec<Value> = (0..found.len())
        .map(|i| json!({"index": i, "refuted": false, "citedLineMatches": true, "reachable": true, "premiseSupported": true, "behaviourIntended": false, "narrowEdgeCase": false, "testStrengthOnly": false, "harmSupported": false, "confirmedHarmLevel": "none", "reason": "seen"}))
        .collect();
    assert!(
        ids(&s).iter().any(|id| id == "verify-batch-0"),
        "{:?}",
        ids(&s)
    );
    let s = submit(&run, json!({"verify-batch-0": {"verdicts": v}}));
    assert_eq!(ids(&s), ["match-judge"]);
    // The first matched the decision by its file, line and lens; the judge keeps the second apart.
    let same = json!({"verdicts": [{"pair": 0, "same": false, "violates": false, "why": "documentation, not the constant"}]});
    let s = submit(&run, json!({"match-judge": same}));
    assert_eq!(
        ids(&s),
        ["rule-judge"],
        "the decision applied, the rule waits"
    );
    let w = craft_review::filing::StoreWriter::default();
    craft_review::filing::unfinished(&run, &["stopped"], &w);
    let link: Value =
        serde_json::from_str(&std::fs::read_to_string(run.join("round.json")).unwrap()).unwrap();
    let rows: Vec<(&str, &str)> = link["ledger"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["title"].as_str().unwrap(),
                r["disposition"].as_str().unwrap(),
            )
        })
        .collect();
    assert!(
        rows.contains(&("f returns the wrong constant", "rejected")),
        "{rows:?}"
    );
    assert!(rows.contains(&("f is not documented", "open")), "{rows:?}");
}

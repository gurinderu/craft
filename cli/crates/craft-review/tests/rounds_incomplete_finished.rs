//! A round that reaches its end with an INCOMPLETE verdict (for example a lens that died and
//! never returned) files an incomplete link (`incomplete: true`, `version: 2`, `from`) so no
//! prior finding is silently closed, confirmed findings from lenses that did succeed are kept,
//! and the next round re-reads the range the failed lenses missed (realm @nick/craft, node #993).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::rounds::{adjudicators, at, commit, found, link_of, repo, report, round_one};
use common::{ids, lens, prompt_of, scout, submit};
use craft_review::step::{self, StartOptions};
use serde_json::{Map, Value, json};

/// Drives `run` from `s` to completion while failing `dead_lens` (empty answer -> `not_run`),
/// answering adjudicators per `adj`, red teams as not defeated, `correctness` with `extra`, and
/// every verifier as confirming.
fn drive_with(
    run: &Path,
    mut s: Value,
    dead_lens: Option<&str>,
    adj: impl Fn(&str) -> Value,
    extra: &[Value],
) -> Value {
    while s["done"] == json!(false) {
        let mut answers = Map::new();
        for id in ids(&s) {
            if dead_lens.is_some_and(|d| id == d) {
                continue;
            }
            let a = if id.starts_with("scout-") {
                scout("small", &["errors"])
            } else if id.starts_with("adjudicate-") {
                adj(&id)
            } else if id.starts_with("red-team-") {
                json!({"defeated": false, "attack": ""})
            } else if let Some(rest) = id.strip_prefix("lens-rust-") {
                let name = rest.split('-').next().unwrap();
                let mine = name == "correctness" && rest.ends_with("-r1");
                lens(name, if mine { extra } else { &[] })
            } else if id.starts_with("dedup-") {
                json!({"groups": []})
            } else if id.starts_with("verify-batch-") {
                json!({"verdicts": [{"index": 0, "refuted": false, "citedLineMatches": true, "reachable": true, "premiseSupported": true, "behaviourIntended": false, "narrowEdgeCase": false, "testStrengthOnly": false, "harmSupported": false, "confirmedHarmLevel": "none", "reason": "seen"}]})
            } else {
                assert!(id.starts_with("verify-"), "{id}");
                common::verdict(false)
            };
            answers.insert(id, a);
        }
        s = submit(run, Value::Object(answers));
    }
    s
}

#[test]
fn a_finished_incomplete_round_with_failed_lenses_closes_no_priors_and_keeps_new_findings() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = round_one(repo.path(), runs.path());
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");

    let r2 = runs.path().join("r2");
    let s2 = step::start(&at(repo.path(), runs.path(), "r2")).unwrap();
    let new_finding = [found("Medium", "RS-W", "W: f overflows on u8::MAX")];
    let done2 = drive_with(
        &r2,
        s2,
        Some("lens-rust-errors-r1"),
        |id| {
            let (status, note) = if id == "adjudicate-0" {
                ("resolved", "guard added")
            } else {
                ("still-open", "")
            };
            json!({"status": status, "currentLine": 1, "note": note, "invariant": "i", "attack": ""})
        },
        &new_finding,
    );
    assert_eq!(done2["verdict"], json!("Block (INCOMPLETE)"), "{done2}");

    let link2 = link_of(&r2);
    assert_eq!(
        (&link2["version"], &link2["incomplete"], &link2["from"]),
        (&json!(2), &json!(true), &json!(r1)),
        "{link2}"
    );
    let rows2: Vec<(&str, &str, &str)> = link2["ledger"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["title"].as_str().unwrap(),
                r["disposition"].as_str().unwrap(),
                r["tier"].as_str().unwrap(),
            )
        })
        .collect();
    assert!(
        rows2.contains(&("X: f returns 1", "open", "confirmed"))
            && rows2.contains(&("Y: f has no error path", "open", "confirmed"))
            && rows2.contains(&("W: f overflows on u8::MAX", "open", "confirmed")),
        "priors stay open and newly confirmed finding is preserved: {rows2:?}"
    );
    assert!(
        rows2.iter().all(|(_, d, _)| *d != "closed"),
        "INCOMPLETE round must not close any prior: {rows2:?}"
    );
    assert!(
        !std::fs::read_to_string(r2.join("round.json"))
            .unwrap()
            .contains("guard added"),
        "incomplete round must not leak its resolved note"
    );

    // Round 3 after an unrelated commit must still judge X, Y, and W and re-read from r1.
    commit(repo.path(), "src/other.rs", "pub fn g() -> u8 { 1 }\n");
    let r3 = runs.path().join("r3");
    let s3 = step::start(&at(repo.path(), runs.path(), "r3")).unwrap();
    assert_eq!(adjudicators(&s3), 3, "{:?}", ids(&s3));
    assert!(
        prompt_of(&s3["tasks"][0]).contains(&format!("git diff --stat '{r1}'...HEAD")),
        "{}",
        prompt_of(&s3["tasks"][0])
    );

    // Round 3 completes cleanly, resolving X and Y while keeping W open -> Warning (complete).
    let done3 = drive_with(
        &r3,
        s3,
        None,
        |id| {
            let status = if id == "adjudicate-0" {
                "still-open"
            } else {
                "resolved"
            };
            json!({"status": status, "currentLine": 1, "note": "", "invariant": "i", "attack": ""})
        },
        &[],
    );
    assert_eq!(done3["verdict"], json!("Warning"), "{done3}");
    assert_eq!(done3["reReview"]["priorIncomplete"], json!(true));
    assert!(report(&done3).contains("round 2 ended INCOMPLETE"));

    let link3 = link_of(&r3);
    assert_eq!(
        (
            &link3["version"],
            link3.get("incomplete"),
            link3.get("from")
        ),
        (&json!(1), None, None),
        "complete round files a normal finished link: {link3}"
    );
    let closed3: Vec<&str> = link3["ledger"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["disposition"] == json!("closed"))
        .map(|r| r["title"].as_str().unwrap())
        .collect();
    assert_eq!(closed3, ["X: f returns 1", "Y: f has no error path"]);
}

#[test]
fn a_finished_incomplete_fresh_round_keeps_dropped_findings_for_the_next_round() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    round_one(repo.path(), runs.path());
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");

    let r2 = runs.path().join("r2");
    let s2 = step::start(&StartOptions {
        fresh: true,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    let done2 = drive_with(
        &r2,
        s2,
        Some("lens-rust-errors-r1"),
        |id| panic!("unexpected adjudicator on fresh run: {id}"),
        &[],
    );
    assert_eq!(done2["verdict"], json!("INCOMPLETE"), "{done2}");
    let link2 = link_of(&r2);
    assert_eq!(
        (&link2["version"], &link2["incomplete"], link2.get("from")),
        (&json!(2), &json!(true), None),
        "{link2}"
    );

    commit(repo.path(), "src/other.rs", "pub fn g() -> u8 { 2 }\n");
    let s3 = step::start(&at(repo.path(), runs.path(), "r3")).unwrap();
    assert_eq!(
        adjudicators(&s3),
        2,
        "dropped Highs from round 1 are judged after incomplete fresh round: {:?}",
        ids(&s3)
    );
    assert!(
        prompt_of(&s3["tasks"][0]).contains("git diff --stat 'origin/main'...HEAD"),
        "{}",
        prompt_of(&s3["tasks"][0])
    );
}

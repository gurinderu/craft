//! What a round that stops INCOMPLETE carries in its link (realm @nick/craft, node #982): the
//! findings of the round a `fresh` run dropped, each prior once, no adjudicator's note of a round
//! that did not finish; and a nested run leaves none.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::rounds::{adjudicators, at, commit, drive, found, link_of, repo, round_one};
use common::{ids, lens, prompt_of, scout, submit, titled};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

/// The note the adjudicator of round 2 gives the prior it holds resolved.
const NOTE: &str = "the guard now returns early";

fn stop(run: &Path) {
    let w = craft_review::filing::StoreWriter::default();
    craft_review::filing::unfinished(run, &["stopped"], &w);
}

/// How many rows of the link `run` left are titled `title`.
fn rows_titled(run: &Path, title: &str) -> usize {
    link_of(run)["ledger"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["title"] == json!(title))
        .count()
}

/// A plain `fresh` run that stops before its verdict leaves the open findings of the round it
/// dropped in its link, so the next plain run, chained to it, judges them rather than lose them.
#[test]
fn a_stopped_fresh_round_carries_the_findings_it_dropped() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    round_one(repo.path(), runs.path());
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    let r2 = runs.path().join("r2");
    step::start(&StartOptions {
        fresh: true,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    stop(&r2);
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 2 }\n");
    let s = step::start(&at(repo.path(), runs.path(), "r3")).unwrap();
    assert_eq!(
        adjudicators(&s),
        2,
        "round 1's Highs are judged: {:?}",
        ids(&s)
    );
    let done = drive(&runs.path().join("r3"), s, &[]);
    let rr = &done["reReview"];
    assert_eq!(
        (&rr["priorRound"], &rr["stillOpen"], &done["verdict"]),
        (&json!(1), &json!(2), &json!("Block")),
        "{rr}"
    );
}

/// The run in `run` answered until its verifiers are handed out, its errors lens reporting `found`.
fn to_verification(run: &Path, mut s: Value, found: &[Value]) {
    while !ids(&s).iter().any(|id| id.starts_with("verify-")) {
        let answers = ids(&s)
            .into_iter()
            .map(|id| {
                let a = if id.starts_with("scout-") {
                    scout("small", &["errors"])
                } else if id.starts_with("dedup-") {
                    json!({"groups": []})
                } else {
                    let rest = id.strip_prefix("lens-rust-").unwrap();
                    let mine = rest.starts_with("errors");
                    lens(
                        rest.split('-').next().unwrap(),
                        if mine { found } else { &[] },
                    )
                };
                (id, a)
            })
            .collect();
        s = submit(run, Value::Object(answers));
    }
}

/// A `fresh` run whose lenses found one of the dropped round's findings again, in its own words,
/// and that stops while its verifiers are out leaves that finding once: the dropped confirmed row
/// when no verifier has confirmed the re-find yet (never downgraded to unverified), and the new
/// verified finding once its verifiers confirm it.
#[test]
fn a_stopped_fresh_round_leaves_a_dropped_finding_it_found_again_once() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    round_one(repo.path(), runs.path());
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    let r2 = runs.path().join("r2");
    let s = step::start(&StartOptions {
        fresh: true,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    let again = [found("High", "RS-X", "X: f still returns 1")];
    to_verification(&r2, s, &again);
    stop(&r2);
    let ledger = link_of(&r2)["ledger"].as_array().unwrap().clone();
    let rows: Vec<(&str, &str)> = ledger
        .iter()
        .map(|r| (r["title"].as_str().unwrap(), r["tier"].as_str().unwrap()))
        .collect();
    assert_eq!(
        rows,
        [
            ("X: f returns 1", "confirmed"),
            ("Y: f has no error path", "confirmed"),
            ("Z: f is unnamed", "unverified"),
        ],
        "unverified re-find must not downgrade confirmed dropped row or duplicate it: {rows:?}"
    );
}

/// A `fresh` run whose lenses found another defect under a dropped finding's rule, on the line that
/// round recorded it at, and that stops leaves both: the other defect is not the dropped one found
/// again.
#[test]
fn a_stopped_fresh_round_keeps_a_dropped_finding_another_defect_shares_a_rule_with() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    round_one(repo.path(), runs.path());
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    let r2 = runs.path().join("r2");
    let s = step::start(&StartOptions {
        fresh: true,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    // On the dropped finding's own line, as the round that found it recorded it.
    let other = found("High", "RS-X", "an unwrap on the config read");
    to_verification(&r2, s, &[other]);
    stop(&r2);
    assert_eq!(rows_titled(&r2, "X: f returns 1"), 1);
    assert_eq!(rows_titled(&r2, "an unwrap on the config read"), 1);
}

/// Answers every task of `s` until the run is done or hands out lenses: each adjudicator `status`
/// with `note`, each red team beaten, each verifier confirming.
fn answer(run: &Path, mut s: Value, status: &str, note: &str, upto_lenses: bool) -> Value {
    while s["done"] == json!(false) {
        let mut answers = serde_json::Map::new();
        for id in ids(&s) {
            let a = if id.starts_with("scout-") {
                scout("small", &["errors"])
            } else if let Some(rest) = id.strip_prefix("lens-rust-") {
                if upto_lenses {
                    return s;
                }
                lens(rest.split('-').next().unwrap(), &[])
            } else if id.starts_with("adjudicate-") {
                json!({"status": status, "currentLine": 1, "note": note, "invariant": "i", "attack": ""})
            } else if id.starts_with("red-team-") {
                json!({"defeated": false, "attack": ""})
            } else if id.starts_with("dedup-") {
                json!({"groups": []})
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

/// Round 2 holds round 1's Highs resolved, with a note, then stops: its link keeps them open without
/// that note, the next round's adjudicators never read it, and a later resolution with no note of
/// its own does not credit it to that round.
#[test]
fn a_resolved_note_does_not_outlive_a_stopped_round() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    round_one(repo.path(), runs.path());
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    let r2 = runs.path().join("r2");
    let s = step::start(&at(repo.path(), runs.path(), "r2")).unwrap();
    answer(&r2, s, "resolved", NOTE, true);
    stop(&r2);
    let text = std::fs::read_to_string(r2.join("round.json")).unwrap();
    assert!(!text.contains(NOTE), "{text}");
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 2 }\n");
    let s = step::start(&at(repo.path(), runs.path(), "r3")).unwrap();
    for t in s["tasks"].as_array().unwrap() {
        if t["id"].as_str().unwrap().starts_with("adjudicate-") {
            assert!(!prompt_of(t).contains(NOTE), "{}", prompt_of(t));
        }
    }
    let done = answer(&runs.path().join("r3"), s, "resolved", "", false);
    let ledger = done["ledger"].as_array().unwrap();
    let closed: Vec<&str> = ledger
        .iter()
        .filter(|r| r["disposition"] == json!("closed"))
        .map(|r| r["why"].as_str().unwrap())
        .collect();
    assert_eq!(
        closed,
        ["resolved in round 3", "resolved in round 3"],
        "{ledger:?}"
    );
}

/// The answer a round remembering `recall` gets for task `id`: its errors lens finds `f` undocumented,
/// the match judge holds the pair it is asked about the record's, every verifier confirms.
fn remembering(id: &str, recall: &Value) -> Value {
    if id.starts_with("scout-") {
        scout("small", &["errors"])
    } else if id == "memory-recall" {
        recall.clone()
    } else if let Some(rest) = id.strip_prefix("lens-rust-") {
        let new = [titled("Medium", 5, "f is not documented")];
        let mine = rest.starts_with("errors");
        lens(
            rest.split('-').next().unwrap(),
            if mine { &new } else { &[] },
        )
    } else if id.starts_with("adjudicate-") {
        json!({"status": "still-open", "currentLine": 1, "note": "", "invariant": "i", "attack": ""})
    } else if id.starts_with("dedup-") {
        json!({"groups": []})
    } else if id == "match-judge" {
        json!({"verdicts": [{"pair": 0, "same": true, "violates": false, "why": "the same constant"}]})
    } else if id.starts_with("verify-batch") {
        json!({"verdicts": [{"index": 0, "refuted": false, "citedLineMatches": true, "reachable": true, "premiseSupported": true, "behaviourIntended": false, "narrowEdgeCase": false, "testStrengthOnly": false, "harmSupported": false, "confirmedHarmLevel": "none", "reason": "seen"}]})
    } else {
        assert!(id.starts_with("verify-"), "{id}");
        common::verdict(false)
    }
}

/// The run in `run` answered until its rule judge is handed out.
fn to_rule_judge(run: &Path, mut s: Value, recall: &Value) {
    while !ids(&s).iter().any(|id| id == "rule-judge") {
        assert_eq!(s["done"], json!(false), "{s}");
        let answers = ids(&s)
            .into_iter()
            .map(|id| {
                let a = remembering(&id, recall);
                (id, a)
            })
            .collect();
        s = submit(run, Value::Object(answers));
    }
}

/// A prior the memory set aside in a round that then stops — round 1's unverified Info, under a
/// decision that matches it by file, line and lens — is one row of its link: the memory's.
#[test]
fn a_stopped_round_writes_a_set_aside_prior_once() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    round_one(repo.path(), runs.path());
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    let head = common::remembered::git_out(repo.path(), &["rev-parse", "HEAD"]);
    let rejected = json!([{
        "kind": "decision", "title": "f is unnamed", "body": "1 is the intended value",
        "scope": "src/lib.rs", "author": "rev", "date": "2026-05-01", "commit": head,
        "line": 1, "lens": "errors"
    }]);
    let recall = json!({
        "backend": "repo", "why": "the .craft/memory directory", "decisions": [],
        "rules": [{"id": "rule-0123456789", "title": "f may go undocumented", "body": "it is internal", "scope": "src", "status": "active"}]
    });
    let r2 = runs.path().join("r2");
    let s = step::start(&StartOptions {
        recall: true,
        prior_decisions: Some(Ok(rejected)),
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    to_rule_judge(&r2, s, &recall);
    stop(&r2);
    let rows: Vec<(String, String)> = link_of(&r2)["ledger"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["title"] == json!("Z: f is unnamed"))
        .map(|r| {
            (
                r["title"].as_str().unwrap().to_owned(),
                r["disposition"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [("Z: f is unnamed".to_owned(), "rejected".to_owned())]
    );
    for title in [
        "X: f returns 1",
        "Y: f has no error path",
        "f is not documented",
    ] {
        assert_eq!(rows_titled(&r2, title), 1, "{title}");
    }
}

/// A nested run, which builds on no round and files none, leaves no link when it stops either.
#[test]
fn a_stopped_nested_run_leaves_no_link() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = runs.path().join("r1");
    step::start(&StartOptions {
        nested: true,
        ..at(repo.path(), runs.path(), "r1")
    })
    .unwrap();
    stop(&r1);
    assert!(!r1.join("round.json").exists());
}

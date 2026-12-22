//! A round with nothing new since the round it builds on runs no agent at all, keeps that round's
//! verdict and its open findings as it left them, and files no link of its own (realm @nick/craft,
//! node #1054).
#![expect(
    clippy::unwrap_used,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::rounds::{at, commit, drive, link_of, repo, report, round_one};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

/// The ledger's rows as (title, disposition), sorted: what a round carries, whatever its order.
fn rows(ledger: &Value) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = ledger
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let s = |k: &str| r[k].as_str().unwrap().to_owned();
            (s("title"), s("disposition"))
        })
        .collect();
    out.sort();
    out
}

/// Asserts `s` is a finished step that handed out no task.
#[track_caller]
fn ended_at_once(s: &Value) {
    assert_eq!(s["done"], json!(true), "{s}");
    assert!(s.get("tasks").is_none(), "{s}");
    assert_eq!(s["lensRounds"], json!([]), "{s}");
}

#[test]
fn an_unchanged_round_runs_no_agent_and_keeps_the_prior_verdict_and_findings() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let head = round_one(repo.path(), runs.path());
    let prior = link_of(&runs.path().join("r1"));

    let done = step::start(&at(repo.path(), runs.path(), "r2")).unwrap();
    ended_at_once(&done);
    // Round 1 was Block: its verdict stands, never a clean Approve of a run that read nothing.
    assert_eq!(done["verdict"], json!("Block"));
    let line = done["line"].as_str().unwrap();
    for want in ["round 1", head.get(..12).unwrap(), "no lens ran"] {
        assert!(line.contains(want), "{want}: {line}");
    }
    let rr = &done["reReview"];
    assert_eq!(
        rr["unchanged"],
        json!({"round": 1, "head": head, "verdict": "Block"})
    );
    assert_eq!(
        (&rr["chained"], &rr["priorRound"]),
        (&json!(true), &json!(1))
    );
    assert_eq!(rr["rescan"], json!(null), "no whole-diff re-read");
    // The open findings stay open as round 1 left them: none resolved, none dropped.
    assert_eq!(rows(&done["ledger"]), rows(&prior["ledger"]));
    assert!(rows(&done["ledger"]).iter().all(|(_, d)| d == "open"));
    // No link of its own: the next round still builds on round 1.
    assert!(!runs.path().join("r2/round.json").exists());
    let text = report(&done);
    assert!(text.contains("NOTHING CHANGED since round 1"), "{text}");
    assert!(text.contains("Still open"), "{text}");
}

#[test]
fn the_round_after_an_unchanged_one_builds_on_the_round_before_it() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    round_one(repo.path(), runs.path());
    ended_at_once(&step::start(&at(repo.path(), runs.path(), "r2")).unwrap());
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    let s = step::start(&at(repo.path(), runs.path(), "r3")).unwrap();
    assert_eq!(s["round"], json!(2), "{s}");
    let done = drive(&runs.path().join("r3"), s, &[]);
    let prior_run = done["reReview"]["priorRun"].as_str().unwrap();
    assert!(Path::new(prior_run).ends_with("r1"), "{prior_run}");
    assert_eq!(done["reReview"]["unchanged"], json!(null));
}

#[test]
fn an_unchanged_delta_from_the_prior_head_ends_the_same_way() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let head = round_one(repo.path(), runs.path());
    let done = step::start(&StartOptions {
        base: Some(head.clone()),
        delta: true,
        light: true,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    ended_at_once(&done);
    assert_eq!(done["verdict"], json!("Block"));
    assert_eq!(done["reReview"]["unchanged"]["head"], json!(head));
}

#[test]
fn an_unchanged_light_round_of_an_approved_round_keeps_its_approve() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let s = step::start(&at(repo.path(), runs.path(), "r1")).unwrap();
    let first = drive(&runs.path().join("r1"), s, &[]);
    assert_eq!(first["verdict"], json!("Approve"), "{first}");
    let done = step::start(&StartOptions {
        light: true,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    ended_at_once(&done);
    // Round 1 approved this very tree; a light round that read nothing neither caps nor raises it.
    assert_eq!(done["verdict"], json!("Approve"), "{done}");
    assert!(!done["line"].as_str().unwrap().contains("light pass"));
}

#[test]
fn an_unchanged_round_whose_prior_verdict_cannot_be_read_never_approves() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let s = step::start(&at(repo.path(), runs.path(), "r1")).unwrap();
    assert_eq!(
        drive(&runs.path().join("r1"), s, &[])["verdict"],
        json!("Approve")
    );
    std::fs::remove_file(runs.path().join("r1/state.json")).unwrap();
    let done = step::start(&at(repo.path(), runs.path(), "r2")).unwrap();
    ended_at_once(&done);
    let verdict = done["verdict"].as_str().unwrap();
    assert!(verdict.starts_with("INCOMPLETE"), "{verdict}");
    assert_eq!(done["reReview"]["unchanged"]["verdict"], json!(null));
}

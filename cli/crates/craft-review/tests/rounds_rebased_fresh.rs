//! `fresh` runs on a rewritten branch: one that stops past a round on the history keeps that
//! round's rows to be judged apart from the names it keeps; one that ends INCOMPLETE leaves the
//! names to the finished run; a `fresh` delta from a head only the tip's rewrite left names it
//! (realm @nick/craft, node #1059).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use common::ids;
use common::rebased::{
    Stop, chain_named, incomplete, names_once, names_round_one, rewrite, rewritten, stopped,
};
use common::rounds::{adjudicators, at, commit, drive, link_of, repo, report, round_one};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

/// A `fresh` run past a stopped round on the history keeps that round's own finding as a row for
/// the next round, and in its link only the names that round kept: the next round carries the
/// one and names the other, once.
#[test]
fn a_stopped_fresh_run_keeps_the_rows_it_carries_apart_from_the_names_it_keeps() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let r1 = rewritten(repo.path(), runs.path());
    stopped(repo.path(), runs.path(), "r2", false, true, Stop::Killed);
    stopped(repo.path(), runs.path(), "r3", true, false, Stop::Killed);
    let link = link_of(&runs.path().join("r3"));
    assert_eq!(
        (&link["notCarried"]["head"], &link["notCarried"]["earlier"]),
        (&json!(r1), &Value::Null)
    );
    let titles: Vec<&str> = link["ledger"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["W: f overflows"], "{link}");
    let s = step::start(&at(repo.path(), runs.path(), "r4")).unwrap();
    let done = drive(&runs.path().join("r4"), s, &[]);
    let text = report(&done);
    assert!(
        text.contains("W: f overflows"),
        "carried as a prior: {text}"
    );
    assert_eq!(chain_named(&done), [(json!(1), json!(r1), json!(3))]);
    names_once(&text, &[(1, &r1)]);
}

/// A `fresh` first run after a rewrite that ends INCOMPLETE leaves the names to the finished one.
#[test]
fn a_fresh_first_run_ending_incomplete_leaves_the_names_to_the_finished_one() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let r1 = rewritten(repo.path(), runs.path());
    incomplete(repo.path(), runs.path(), "r2", true);
    let s = step::start(&at(repo.path(), runs.path(), "r3")).unwrap();
    let done = drive(&runs.path().join("r3"), s, &[]);
    assert_eq!(done["reReview"]["chained"], json!(true));
    assert_eq!(chain_named(&done), [(json!(1), json!(r1), json!(3))]);
    names_round_one(&done, &report(&done), &r1);
}

/// On a branch of two commits whose tip alone was rewritten, a `fresh` delta from the old tip
/// starts — the old tip and `HEAD` meet past the trunk — and names round 1, judging none of it.
#[test]
fn a_fresh_delta_from_a_tip_only_its_rewrite_left_names_that_round() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    commit(repo.path(), "src/other.rs", "pub fn g() -> u8 { 0 }\n");
    let r1 = round_one(repo.path(), runs.path());
    rewrite(repo.path(), "fix: g, reworded");
    let s = step::start(&StartOptions {
        base: Some(r1.clone()),
        fresh: true,
        delta: true,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    assert_eq!(adjudicators(&s), 0, "{:?}", ids(&s));
    let done = drive(&runs.path().join("r2"), s, &[]);
    assert_eq!(chain_named(&done), [(json!(1), json!(r1), json!(3))]);
    names_round_one(&done, &report(&done), &r1);
}

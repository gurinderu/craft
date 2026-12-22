//! A branch rewritten under its chain (a rebase, a force-push): the run starts a new chain, but
//! names the open findings of the round it left off `HEAD`'s history rather than drop them
//! unsaid (realm @nick/craft, node #1059).
#![expect(
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use common::rounds::{adjudicators, at, commit, drive, link_of, repo, report, round_one};
use common::{assert_contains_all, git, ids};
use craft_review::step::{self, StartOptions};
use serde_json::json;

#[test]
fn a_run_after_a_rebase_names_the_open_findings_of_the_round_off_its_history() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = round_one(repo.path(), runs.path());
    std::fs::write(repo.path().join("src/lib.rs"), "pub fn f() -> u8 { 0 }\n").unwrap();
    git(
        repo.path(),
        &["commit", "--amend", "-qam", "feat: add f, rewritten"],
    );
    let s = step::start(&at(repo.path(), runs.path(), "r2")).unwrap();
    assert_eq!(ids(&s), ["scout-rust"], "nothing of round 1 is judged");
    let done = drive(&runs.path().join("r2"), s, &[]);
    let rr = &done["reReview"];
    assert_eq!(
        (&done["round"], &rr["chained"]),
        (&json!(1), &json!(false)),
        "{rr}"
    );
    let reason = rr["reason"].as_str().unwrap();
    assert_contains_all(
        reason,
        &[
            "not on HEAD's history",
            "a rebase, a force-push, a reused branch name, or a HEAD checked out behind it",
            "any open findings of that round were not judged here",
        ],
    );
    let n = &rr["notCarried"];
    assert_eq!(
        (&n["round"], &n["head"], &n["open"]),
        (&json!(1), &json!(r1), &json!(3)),
        "{n}"
    );
    assert_eq!(
        n["run"],
        json!(runs.path().join("r1").display().to_string())
    );
    let titles: Vec<&str> = n["severe"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| u["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["X: f returns 1", "Y: f has no error path"]);
    assert_contains_all(
        &report(&done),
        &[
            &format!("a first review ({reason})"),
            &format!(
                "Not carried: 3 open finding(s) (2 Medium+) of round 1 at `{}`",
                r1.get(..12).unwrap()
            ),
            "- **High** `src/lib.rs:1` — X: f returns 1",
            "- **High** `src/lib.rs:1` — Y: f has no error path",
        ],
    );
    // Named, not carried: the new chain's first link holds none of the old round's findings.
    assert_eq!(link_of(&runs.path().join("r2"))["ledger"], json!([]));
}

/// The round named, its head and its count of open findings.
fn named(done: &serde_json::Value) -> (serde_json::Value, serde_json::Value, serde_json::Value) {
    let n = &done["reReview"]["notCarried"];
    (n["round"].clone(), n["head"].clone(), n["open"].clone())
}

/// A `fresh` run on a rewritten branch names the round off its history too, and keeps the
/// `fresh` reason.
#[test]
fn a_fresh_run_after_a_rebase_names_the_round_off_its_history() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = round_one(repo.path(), runs.path());
    git(
        repo.path(),
        &["commit", "--amend", "-qm", "feat: add f, reworded"],
    );
    let s = step::start(&StartOptions {
        fresh: true,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    assert_eq!(ids(&s), ["scout-rust"], "nothing of round 1 is judged");
    let done = drive(&runs.path().join("r2"), s, &[]);
    assert_eq!(named(&done), (json!(1), json!(r1), json!(3)));
    assert_eq!(
        done["reReview"]["reason"],
        json!("fresh: a new chain was asked for")
    );
    assert_eq!(link_of(&runs.path().join("r2"))["ledger"], json!([]));
}

/// A `fresh` delta on a rewritten branch names the round off its history. Asked from the head the
/// rewrite left behind it is refused, as before, as a base reaching back to where the branch leaves
/// the trunk (`DeltaOverBranch`): the chain is read first, and the refusal comes once the delta's
/// range is known.
#[test]
fn a_fresh_delta_after_a_rebase_names_the_round_off_its_history() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = round_one(repo.path(), runs.path());
    git(
        repo.path(),
        &["commit", "--amend", "-qm", "feat: add f, reworded"],
    );
    let from_old = step::start(&StartOptions {
        base: Some(r1.clone()),
        fresh: true,
        delta: true,
        ..at(repo.path(), runs.path(), "r2")
    });
    assert!(
        matches!(
            from_old,
            Err(craft_review::Error::Step(
                craft_review::step::StepError::DeltaOverBranch { .. }
            ))
        ),
        "{from_old:?}"
    );
    let rewritten = commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    commit(repo.path(), "src/other.rs", "pub fn g() -> u8 { 0 }\n");
    let s = step::start(&StartOptions {
        base: Some(rewritten),
        fresh: true,
        delta: true,
        ..at(repo.path(), runs.path(), "r3")
    })
    .unwrap();
    assert_eq!(adjudicators(&s), 0, "{:?}", ids(&s));
    let done = drive(&runs.path().join("r3"), s, &[]);
    assert_eq!(named(&done), (json!(1), json!(r1), json!(3)));
    assert_eq!(done["reReview"]["chained"], json!(false));
}

/// A rewritten branch whose earlier round left nothing open names nothing, and its reason does
/// not say there were open findings.
#[test]
fn a_round_off_the_history_with_nothing_open_is_not_said_to_have_open_findings() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let s = step::start(&at(repo.path(), runs.path(), "r1")).unwrap();
    drive(&runs.path().join("r1"), s, &[]);
    git(
        repo.path(),
        &["commit", "--amend", "-qm", "feat: add f, reworded"],
    );
    let s = step::start(&at(repo.path(), runs.path(), "r2")).unwrap();
    let done = drive(&runs.path().join("r2"), s, &[]);
    let rr = &done["reReview"];
    assert!(rr.get("notCarried").is_none(), "{rr}");
    let reason = rr["reason"].as_str().unwrap();
    assert_contains_all(
        reason,
        &["any open findings of that round were not judged here"],
    );
    assert!(!report(&done).contains("Not carried"));
}

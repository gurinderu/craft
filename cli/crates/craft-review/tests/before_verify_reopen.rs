//! A finding the memory set aside before any verifier judged it, reopened in the branch's next
//! round, end to end over a fixture repository (realm @nick/craft, node #847): it holds the verdict
//! only once a verifier confirms it.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use common::remembered::{Asked, drive, drive_with, git_out as git, nothing};
use common::{fixture, opts, titled};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

const TITLE: &str = "f returns 1, not 0";

/// Round 1 sets a High aside by a human's decision before verification; the decision's scope then
/// changes, and round 2 — its lenses finding nothing, its carry-check seeing the change — runs
/// with each verifier refuting all when `refute`.
fn reopened(refute: bool) -> (Value, Asked) {
    reopened_after(refute, &|d| {
        std::fs::write(
            d.join("src/lib.rs"),
            "pub fn f() -> u8 { 1 }\npub fn h() {}\n",
        )
        .unwrap();
    })
}

/// As [`reopened`], `change` the edit round 2 reviews.
fn reopened_after(refute: bool, change: &dyn Fn(&std::path::Path)) -> (Value, Asked) {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    let record = json!({
        "kind": "decision", "title": "f returns 1 instead of 0", "body": "1 is the intended value",
        "scope": "src/lib.rs", "author": "rev", "date": "2026-05-01", "decidedBy": "human",
        "commit": git(repo.path(), &["rev-parse", "HEAD"]), "line": 1, "lens": "errors"
    });
    let start = |name: &str| StartOptions {
        run_dir: runs.path().join(name),
        recall: true,
        prior_decisions: Some(Ok(json!([record.clone()]))),
        ..opts(repo.path(), runs.path())
    };
    let found = [titled("High", 1, TITLE)];
    let (one, asked) = drive(
        &runs.path().join("r1"),
        step::start(&start("r1")).unwrap(),
        &found,
        &nothing(),
    );
    assert!(!asked.verifiers.contains(TITLE), "{}", asked.verifiers);
    let row = &one["ledger"][0];
    assert_eq!(
        (&row["disposition"], &row["tier"]),
        (&json!("rejected"), &json!("skipped")),
        "{one}"
    );
    change(repo.path());
    git(repo.path(), &["add", "."]);
    git(repo.path(), &["commit", "-qm", "feat: add h"]);
    drive_with(
        &runs.path().join("r2"),
        step::start(&start("r2")).unwrap(),
        &[],
        &nothing(),
        refute,
    )
}

#[test]
fn a_reopened_finding_no_verifier_judged_holds_no_verdict_until_one_confirms_it() {
    let (done, asked) = reopened(true);
    assert!(
        asked.ids.iter().any(|id| id.starts_with("carry-")),
        "{:?}",
        asked.ids
    );
    assert!(asked.verifiers.contains(TITLE), "{:?}", asked.ids);
    assert!(
        matches!(done["verdict"].as_str(), Some("Approve" | "Warning")),
        "{}",
        asked.report
    );
    let (done, asked) = reopened(false);
    assert!(asked.verifiers.contains(TITLE), "{:?}", asked.ids);
    assert_eq!(done["verdict"], json!("Block"), "{}", asked.report);
    assert!(
        !asked.verifiers.contains("REJECTED BEFORE")
            && !asked.verifiers.contains("1 is the intended value"),
        "the set-aside note does not reach the verifier: {}",
        asked.verifiers
    );
    assert!(
        asked
            .verifiers
            .contains("(reopened: set aside by the project memory before any verifier judged it"),
        "the round's mark does: {}",
        asked.verifiers
    );
    let row = done["ledger"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["title"] == TITLE)
        .unwrap();
    assert_eq!(row["tier"], json!("confirmed"), "{done}");
    assert!(
        !row["why"].as_str().unwrap().contains("REJECTED BEFORE"),
        "{row}"
    );
}

#[test]
fn a_run_no_lens_reviews_carries_it_open_out_of_the_verdict_to_a_round_that_verifies() {
    let (done, asked) = reopened_after(false, &|d| {
        std::fs::write(d.join("logo.png"), [0u8, 159, 146, 150]).unwrap();
    });
    assert!(!asked.verifiers.contains(TITLE), "{:?}", asked.ids);
    assert_ne!(done["verdict"], json!("Block"), "{}", asked.report);
    let row = done["ledger"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["title"] == TITLE)
        .unwrap();
    assert_eq!(
        (&row["disposition"], &row["tier"]),
        (&json!("open"), &json!("skipped")),
        "{done}"
    );
}

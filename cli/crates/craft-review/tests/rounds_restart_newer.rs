//! A restart marker on `HEAD`'s history beside a round a rewrite left off it: the next run, `fresh`
//! or not, names that round when it was filed since the marker's run started, else what the marker
//! kept, and a plain run's reason says which (realm @nick/craft, node #1059).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use common::rebased::{chain_named, names_once, rewrite, rewritten};
use common::restart::{finished, package, red, red_fresh};
use common::rounds::{at, commit, drive, found, link_of, round_one};
use common::{assert_contains_all, git};
use craft_review::step;
use serde_json::{Value, json};

/// The reason of a run asked for `fresh`.
const FRESH: &str = "fresh: a new chain was asked for";

/// The High the round after the marker finds, and the line naming it.
fn high() -> [Value; 1] {
    [found("High", "RS-V", "V: f truncates")]
}
const HIGH: &str = "- **High** `src/lib.rs:1` — V: f truncates";

/// Whether the reason of `done` is `plain`'s, or `fresh`'s own.
fn reason_is(done: &Value, fresh: bool, plain: &str) {
    let reason = done["reReview"]["reason"].as_str().unwrap();
    assert!(
        reason.contains(if fresh { FRESH } else { plain }),
        "{reason}"
    );
}

/// Round 1 — `rebased` off the history or left on it —, a red `fresh` run, a fix commit, a finished
/// round with a High, and that commit amended: the next run names the High and only it.
fn past_a_newer_round(rebased: bool, fresh: bool) {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let r1 = if rebased {
        rewritten(repo.path(), runs.path())
    } else {
        round_one(repo.path(), runs.path())
    };
    red_fresh(repo.path(), runs.path(), "r2", gate.path());
    let r3 = commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    let (done, _) = finished(repo.path(), runs.path(), "r3", false, &high());
    assert_eq!(chain_named(&done), [(json!(1), json!(r1), json!(3))]);
    rewrite(repo.path(), "fix, reworded");
    let (done, text) = finished(repo.path(), runs.path(), "r4", fresh, &[]);
    assert_eq!(chain_named(&done), [(json!(1), json!(r3), json!(1))]);
    names_once(&text, &[(1, &r3)]);
    assert_contains_all(&text, &[HIGH]);
    reason_is(
        &done,
        fresh,
        "newest earlier round is not on HEAD's history",
    );
}

#[test]
fn a_run_past_a_marker_names_a_newer_round_a_rewrite_left() {
    past_a_newer_round(true, false);
}

#[test]
fn a_fresh_run_past_a_marker_names_a_newer_round_a_rewrite_left() {
    past_a_newer_round(true, true);
}

#[test]
fn a_run_past_a_marker_and_an_older_round_on_the_history_names_the_newer_one_off_it() {
    past_a_newer_round(false, false);
}

#[test]
fn a_fresh_run_past_a_marker_and_an_older_round_on_the_history_names_the_newer_one_off_it() {
    past_a_newer_round(false, true);
}

/// A round still running on the old head while the branch is rewritten and a red `fresh` run files
/// its marker: finished after it, it is the round the next run names.
fn past_a_round_filed_after_the_marker(fresh: bool) {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let slow = step::start(&at(repo.path(), runs.path(), "r1")).unwrap();
    rewrite(repo.path(), "feat: add f, reworded");
    let marker = red_fresh(repo.path(), runs.path(), "r2", gate.path());
    assert!(marker.get("notCarried").is_none(), "{marker}");
    let done = drive(&runs.path().join("r1"), slow, &high());
    let r1 = done["head"].as_str().unwrap().to_owned();
    let (done, text) = finished(repo.path(), runs.path(), "r3", fresh, &[]);
    assert_eq!(chain_named(&done), [(json!(1), json!(r1), json!(1))]);
    names_once(&text, &[(1, &r1)]);
    assert_contains_all(&text, &[HIGH]);
    reason_is(
        &done,
        fresh,
        "newest earlier round is not on HEAD's history",
    );
}

#[test]
fn a_run_names_a_round_off_the_history_that_finished_after_the_marker() {
    past_a_round_filed_after_the_marker(false);
    past_a_round_filed_after_the_marker(true);
}

/// Round 1 off the history, a finished round with a High on it, then a red `fresh` run: the marker
/// is the newest, so what it kept is named, never the older round 1.
fn past_an_older_round(fresh: bool) {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    rewritten(repo.path(), runs.path());
    let (done, _) = finished(repo.path(), runs.path(), "r2", false, &high());
    let r2 = done["head"].as_str().unwrap().to_owned();
    assert!(link_of(&runs.path().join("r2")).get("notCarried").is_none());
    red_fresh(repo.path(), runs.path(), "r3", gate.path());
    git(
        repo.path(),
        &["commit", "-q", "--allow-empty", "-m", "next"],
    );
    let (done, text) = finished(repo.path(), runs.path(), "r4", fresh, &[]);
    assert_eq!(chain_named(&done), [(json!(1), json!(r2), json!(1))]);
    names_once(&text, &[(1, &r2)]);
    assert_contains_all(&text, &[HIGH]);
    reason_is(
        &done,
        fresh,
        "started a new chain (fresh) and its gate was red",
    );
}

#[test]
fn a_marker_newer_than_the_round_a_rewrite_left_names_what_it_kept() {
    past_an_older_round(false);
    past_an_older_round(true);
}

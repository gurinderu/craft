//! The names an unfinished round keeps of findings a rewrite left off `HEAD`'s history reach the
//! next finished round whatever way it takes — `--fresh`, past a second rewrite — beside the
//! stopped round's own open findings, each round once; nothing is carried or judged (realm
//! @nick/craft, node #1059).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::assert_contains_all;
use common::rebased::{
    Stop, chain_named, names_once, names_round_one, rewrite, rewritten, stopped,
};
use common::rounds::{at, drive, link_of, repo, report};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

/// The finished run `name`, `fresh` or not, its step and its report.
fn finished(repo: &Path, runs: &Path, name: &str, fresh: bool) -> (Value, String) {
    let s = step::start(&StartOptions {
        fresh,
        ..at(repo, runs, name)
    })
    .unwrap();
    let done = drive(&runs.join(name), s, &[]);
    let text = report(&done);
    (done, text)
}

/// Case a: after a rewrite the first run stops, and the next is `--fresh`.
fn stopped_then_fresh(stop: Stop, first_fresh: bool) {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let r1 = rewritten(repo.path(), runs.path());
    stopped(repo.path(), runs.path(), "r2", first_fresh, false, stop);
    let (done, text) = finished(repo.path(), runs.path(), "r3", true);
    assert_eq!(chain_named(&done).len(), 1, "{}", done["reReview"]);
    names_round_one(&done, &text, &r1);
    names_once(&text, &[(1, &r1)]);
}

#[test]
fn a_fresh_run_after_a_killed_one_names_the_round_a_rewrite_left() {
    stopped_then_fresh(Stop::Killed, false);
}

#[test]
fn a_fresh_run_after_a_fresh_one_stopped_on_a_limit_names_the_round_a_rewrite_left() {
    stopped_then_fresh(Stop::Limit, true);
}

/// Case b: the first run after a rewrite is killed, the branch is rewritten again.
fn killed_then_rewritten(fresh: bool) {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let r1 = rewritten(repo.path(), runs.path());
    stopped(repo.path(), runs.path(), "r2", false, false, Stop::Killed);
    rewrite(repo.path(), "feat: add f, reworded again");
    let (done, text) = finished(repo.path(), runs.path(), "r3", fresh);
    assert_eq!(chain_named(&done).len(), 1, "{}", done["reReview"]);
    names_round_one(&done, &text, &r1);
    names_once(&text, &[(1, &r1)]);
}

#[test]
fn a_second_rewrite_past_a_killed_run_keeps_the_names() {
    killed_then_rewritten(false);
}

#[test]
fn a_fresh_run_past_a_second_rewrite_keeps_the_names() {
    killed_then_rewritten(true);
}

/// Case c: the stopped run found a Medium of its own; the next run names it and round 1, each once.
fn own_and_earlier(stop: Stop, rewrite_again: bool, fresh: bool) {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let r1 = rewritten(repo.path(), runs.path());
    stopped(repo.path(), runs.path(), "r2", false, true, stop);
    let r2 = link_of(&runs.path().join("r2"))["head"]
        .as_str()
        .unwrap()
        .to_owned();
    if rewrite_again {
        rewrite(repo.path(), "feat: add f, reworded again");
    }
    let (done, text) = finished(repo.path(), runs.path(), "r3", fresh);
    let first = (json!(1), json!(r2), json!(1));
    assert_eq!(
        chain_named(&done).first(),
        Some(&first),
        "{}",
        done["reReview"]
    );
    assert_eq!(chain_named(&done).len(), 2, "{}", done["reReview"]);
    names_round_one(&done, &text, &r1);
    assert_contains_all(&text, &["- **Medium** `src/lib.rs:1` — W: f overflows"]);
    names_once(&text, &[(1, &r2), (1, &r1)]);
}

#[test]
fn a_fresh_run_names_a_killed_rounds_own_findings_and_the_ones_it_kept() {
    own_and_earlier(Stop::Killed, false, true);
}

#[test]
fn a_fresh_run_names_a_limit_stopped_rounds_own_findings_and_the_ones_it_kept() {
    own_and_earlier(Stop::Limit, false, true);
}

#[test]
fn a_run_past_a_second_rewrite_names_both_a_stopped_rounds_findings_and_the_kept_ones() {
    own_and_earlier(Stop::Killed, true, false);
    own_and_earlier(Stop::Limit, true, true);
}

/// A second rewrite and a second stopped run, with nothing of its own: its link passes on both the
/// first one's findings and what that one kept.
#[test]
fn a_second_stopped_run_passes_on_the_names_of_two_rounds() {
    for fresh in [false, true] {
        let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
        let (d, r) = (repo.path(), runs.path());
        let r1 = rewritten(d, r);
        stopped(d, r, "r2", false, true, Stop::Killed);
        let r2 = link_of(&r.join("r2"))["head"].clone();
        rewrite(d, "feat: add f, reworded again");
        stopped(d, r, "r3", false, false, Stop::Killed);
        let (done, text) = finished(d, r, "r4", fresh);
        let both = [
            (json!(1), r2.clone(), json!(1)),
            (json!(1), json!(r1), json!(3)),
        ];
        assert_eq!(chain_named(&done), both, "{}", done["reReview"]);
        names_once(&text, &[(1, r2.as_str().unwrap()), (1, &r1)]);
    }
}

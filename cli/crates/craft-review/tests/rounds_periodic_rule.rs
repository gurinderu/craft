//! The period lowers a round's depth only when it really re-reads the whole diff after a finished
//! round, something having changed since that round's head; otherwise the round keeps the depth
//! asked (realm @nick/craft, node #1057).

mod common;

use common::periodic::{assert_full, at, fix, run, stop_on_limit};
use common::{fixture, git};
use craft_review::step::StartOptions;
use serde_json::json;

#[test]
fn a_period_whose_whole_read_falls_back_to_the_fix_commits_keeps_the_depth_asked() {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    let runs = runs.path();
    let (_, r1) = run(&at(repo.path(), runs, "r1"));
    // No default branch on origin: the whole-branch re-read falls back to the fix commits.
    git(
        repo.path(),
        &["update-ref", "-d", "refs/remotes/origin/main"],
    );
    fix(repo.path(), 2);
    let (started, done) = run(&StartOptions {
        base: Some(r1["head"].as_str().unwrap().to_owned()),
        delta: true,
        full_every: 2,
        ..at(repo.path(), runs, "r2")
    });
    assert_eq!(done["reReview"]["scope"], json!("fixes"), "{done}");
    assert_full(&started, &done, &runs.join("r2"));
}

#[test]
fn a_period_after_an_incomplete_fix_commit_round_reads_the_whole_diff_at_the_depth_asked() {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    let runs = runs.path();
    let every = |name| StartOptions {
        full_every: 3,
        ..at(repo.path(), runs, name)
    };
    run(&every("r1"));
    fix(repo.path(), 2);
    // Round 2 reads the fix commits and stops on the limit, its start still on HEAD's history.
    stop_on_limit(&every("r2"));
    fix(repo.path(), 3);
    let (started, done) = run(&every("r3"));
    assert_eq!(done["reReview"]["scope"], json!("rescan"), "{done}");
    let why = done["reReview"]["rescan"].as_str().unwrap();
    assert!(
        why.contains("fullEvery=3") && why.contains("round 2 ended INCOMPLETE"),
        "{why}"
    );
    assert_full(&started, &done, &runs.join("r3"));
}

#[test]
fn a_period_on_an_unchanged_head_keeps_the_depth_asked() {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    let runs = runs.path();
    let every = |name| StartOptions {
        full_every: 2,
        ..at(repo.path(), runs, name)
    };
    run(&every("r1"));
    let (started, done) = run(&every("r2"));
    assert_eq!(done["reReview"]["scope"], json!("rescan"), "{done}");
    assert!(
        done["reReview"]["rescan"]
            .as_str()
            .unwrap()
            .starts_with("nothing changed since the prior round's head"),
        "{done}"
    );
    assert_full(&started, &done, &runs.join("r2"));
}

/// A full round, a light delta of the fix commits, then a full re-run on the same head, as the
/// light pass's report advises: the third round is the full review it was promised.
#[test]
fn a_full_re_run_after_a_light_round_on_the_same_head_is_full() {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    let runs = runs.path();
    let every = |name| StartOptions {
        full_every: 3,
        ..at(repo.path(), runs, name)
    };
    run(&every("r1"));
    fix(repo.path(), 2);
    let (_, light) = run(&StartOptions {
        light: true,
        ..every("r2")
    });
    assert_eq!(light["verdict"], json!("Warning"), "{light}");
    let (started, done) = run(&every("r3"));
    assert_full(&started, &done, &runs.join("r3"));
    assert_eq!(done["verdict"], json!("Approve"), "{done}");
}

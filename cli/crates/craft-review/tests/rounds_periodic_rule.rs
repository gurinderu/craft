//! The period lowers a round's depth only when it really re-reads the whole diff after a finished
//! round, `HEAD` having moved from that round's head; otherwise the round keeps the depth asked
//! (realm @nick/craft, node #1057).

mod common;

use common::periodic::{assert_full, at, edit, fix, run, stop_on_limit};
use common::{fixture, git};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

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

/// With nothing new the period waits: the run starts no agent and takes over the round's verdict (realm
/// @nick/craft, node #1054). Asked more than that round covered, it reads the whole diff, at the
/// depth asked.
#[test]
fn a_period_on_an_unchanged_head_reads_nothing_or_all_at_the_depth_asked() {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    let runs = runs.path();
    let every = |name| StartOptions {
        full_every: 2,
        ..at(repo.path(), runs, name)
    };
    let (_, first) = run(&every("r1"));
    let done = step::start(&every("same")).unwrap();
    assert_eq!(done["done"], json!(true), "{done}");
    let kept = &done["reReview"]["unchanged"];
    assert_eq!(kept["verdict"], first["verdict"], "{done}");
    assert_eq!(kept["round"], json!(1), "{done}");
    assert_eq!(done["reReview"].get("lightened"), None, "{done}");

    let (started, done) = run(&StartOptions {
        strict: true,
        ..every("r2")
    });
    assert_eq!(done["reReview"]["scope"], json!("rescan"), "{done}");
    let why = done["reReview"]["rescan"].as_str().unwrap();
    assert!(why.contains("without strict mode"), "{why}");
    assert_full(&started, &done, &runs.join("r2"));
}

/// The round the period lowered read at light depth, whatever was asked of it: a full run on its
/// head reads, one asked light is answered by it.
#[test]
fn a_full_run_on_the_head_of_a_round_the_period_lowered_reads_it_all() {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    let runs = runs.path();
    let every = |name| StartOptions {
        full_every: 2,
        ..at(repo.path(), runs, name)
    };
    run(&every("r1"));
    fix(repo.path(), 2);
    let (_, lowered) = run(&every("r2"));
    assert_eq!(lowered["reReview"]["lightened"], json!(true), "{lowered}");
    let light = step::start(&StartOptions {
        light: true,
        ..every("light")
    })
    .unwrap();
    assert_eq!(light["done"], json!(true), "{light}");
    assert_eq!(light["reReview"]["unchanged"]["round"], json!(2), "{light}");

    let (started, done) = run(&every("r3"));
    assert_eq!(done["reReview"]["scope"], json!("rescan"), "{done}");
    let why = done["reReview"]["rescan"].as_str().unwrap();
    assert!(why.contains("at light depth"), "{why}");
    assert_full(&started, &done, &runs.join("r3"));
    assert_eq!(done["verdict"], json!("Approve"), "{done}");
}

/// Uncommitted edits on the prior round's head are no change of the head: the period reads the whole
/// diff again, at the depth asked, and says why the depth stands.
#[test]
fn a_period_over_uncommitted_edits_on_an_unchanged_head_keeps_the_depth_asked() {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    let runs = runs.path();
    let every = |name| StartOptions {
        full_every: 2,
        ..at(repo.path(), runs, name)
    };
    run(&every("r1"));
    edit(repo.path(), 2);
    let (started, done) = run(&every("r2"));
    assert_eq!(started["diff"]["dirty"], json!(true), "{started}");
    assert_full(&started, &done, &runs.join("r2"));
    assert_unmoved(&done, "fullEvery=2", 1);
}

/// A `fresh` delta from an older round's head reads from that head, so its delta is not empty
/// though `HEAD` is still the newest round's.
#[test]
fn a_period_of_a_delta_from_an_older_round_on_an_unchanged_head_keeps_the_depth_asked() {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    let runs = runs.path();
    let every = |name| StartOptions {
        full_every: 3,
        ..at(repo.path(), runs, name)
    };
    let (_, r1) = run(&every("r1"));
    fix(repo.path(), 2);
    run(&every("r2"));
    let (started, done) = run(&StartOptions {
        fresh: true,
        delta: true,
        base: Some(r1["head"].as_str().unwrap().to_owned()),
        ..every("r3")
    });
    assert_full(&started, &done, &runs.join("r3"));
    assert_unmoved(&done, "fullEvery=3", 2);
}

#[test]
fn a_period_over_a_new_commit_with_uncommitted_edits_on_top_runs_light() {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    let runs = runs.path();
    let every = |name| StartOptions {
        full_every: 2,
        ..at(repo.path(), runs, name)
    };
    run(&every("r1"));
    fix(repo.path(), 2);
    edit(repo.path(), 3);
    let (started, done) = run(&every("r2"));
    assert_eq!(started["diff"]["dirty"], json!(true), "{started}");
    assert_lowered(&started, &done, "fullEvery=2");
}

/// The round (`started`, `done`) re-read the whole diff on the period `every`, lowered to light.
fn assert_lowered(started: &Value, done: &Value, every: &str) {
    assert_eq!(started["light"], json!(true), "{started}");
    let said = |key| done.pointer(key).and_then(Value::as_str);
    assert_eq!(said("/reReview/scope"), Some("rescan"), "{done}");
    let lightened = done.pointer("/reReview/lightened");
    assert_eq!(lightened, Some(&json!(true)), "{done}");
    let why = said("/reReview/rescan").unwrap_or_default();
    assert!(why.contains(every) && !why.contains("depth asked"), "{why}");
}

/// A `fresh` delta from an older round's head, as the one that keeps the depth asked, but over a
/// commit no round has read.
#[test]
fn a_period_of_a_delta_from_an_older_round_over_a_new_commit_runs_light() {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    let every = |name| StartOptions {
        full_every: 3,
        ..at(repo.path(), runs.path(), name)
    };
    let (_, r1) = run(&every("r1"));
    fix(repo.path(), 2);
    run(&every("r2"));
    fix(repo.path(), 3);
    let (started, done) = run(&StartOptions {
        fresh: true,
        delta: true,
        base: Some(r1["head"].as_str().unwrap().to_owned()),
        ..every("r3")
    });
    assert_lowered(&started, &done, "fullEvery=3");
}

/// A run that is no delta reads its whole range by the base it names, default branch or none.
#[test]
fn a_period_with_no_default_branch_on_origin_runs_light() {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    git(repo.path(), &["branch", "base", "origin/main"]);
    git(
        repo.path(),
        &["update-ref", "-d", "refs/remotes/origin/main"],
    );
    let every = |name| StartOptions {
        base: Some("base".into()),
        full_every: 2,
        ..at(repo.path(), runs.path(), name)
    };
    run(&every("r1"));
    fix(repo.path(), 2);
    let (started, done) = run(&every("r2"));
    assert_lowered(&started, &done, "fullEvery=2");
}

/// A new commit of the same tree gives the period nothing to read: the whole diff is read for the
/// commit no round stands on, at the depth asked.
#[test]
fn a_period_over_an_empty_commit_keeps_the_depth_asked() {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    let every = |name| StartOptions {
        full_every: 2,
        ..at(repo.path(), runs.path(), name)
    };
    run(&every("r1"));
    git(
        repo.path(),
        &["commit", "-q", "--allow-empty", "-m", "empty"],
    );
    let (started, done) = run(&every("r2"));
    assert_eq!(done["reReview"]["scope"], json!("rescan"), "{done}");
    let why = done["reReview"]["rescan"].as_str().unwrap();
    assert!(why.contains("HEAD is another commit"), "{why}");
    assert_full(&started, &done, &runs.path().join("r2"));
}

/// The finished round `done` re-read the whole diff on the period `every` with `HEAD` still at round
/// `prior`'s head, and its reason says so and that the depth asked stands.
fn assert_unmoved(done: &Value, every: &str, prior: u32) {
    let said = |key| done.pointer(key).and_then(Value::as_str);
    assert_eq!(said("/reReview/scope"), Some("rescan"), "{done}");
    let why = said("/reReview/rescan").unwrap_or_default();
    assert!(
        why.contains(every)
            && why.ends_with(&format!(
                "; HEAD is still round {prior}'s head, so this round reads at the depth asked"
            )),
        "{why}"
    );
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

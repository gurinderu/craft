//! A rebased branch whose rewritten commits make the very patches the last round read: its chain is
//! carried over, the lenses reading only what came after them and every open finding judged again
//! (realm @nick/craft, node #1059).
#![expect(
    clippy::unwrap_used,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::moved::{at as rev, rebased_over, trunk_goes_on};
use common::restart::{package, red};
use common::rounds::{adjudicators, at, commit, drive, judged, link_of, repo, report, round_one};
use common::{assert_contains_all, git, ids};
use craft_review::gate::GateSetup;
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

const TRUNK: &str = "pub fn g() -> bool { true }\n";

fn state_of(run: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(run.join("state.json")).unwrap()).unwrap()
}

/// What the finished step says of the rebase: the head left, its image and the new base.
fn over(old: &str, image: &str, onto: &str) -> Value {
    json!({"from": old, "to": image, "onto": onto})
}

#[test]
fn a_rebase_and_a_fix_read_the_fix_alone_and_judge_every_open_finding() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let (d, r2) = (repo.path(), runs.path().join("r2"));
    let r1 = round_one(d, runs.path());
    let image = rebased_over(d, "src/other.rs", TRUNK);
    assert_ne!(image, r1);
    std::fs::write(d.join("src/third.rs"), "pub fn h() {}\n").unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "fix"]);
    let s = step::start(&at(d, runs.path(), "r2")).unwrap();
    // The findings stand in a file the fix left alone: no cheap question spares them a judge.
    assert_eq!(ids(&s), ["scout-rust", "adjudicate-0", "adjudicate-1"]);
    let state = state_of(&r2);
    assert_eq!(state["context"]["reReview"], json!("fixes"));
    assert_eq!(state["diff"]["base"], json!(image));
    assert_eq!(state["diff"]["files"], json!(["src/third.rs"]));
    let done = drive(&r2, s, &[]);
    assert_eq!(
        (&done["round"], &done["verdict"]),
        (&json!(2), &json!("Block"))
    );
    let (rr, onto) = (&done["reReview"], rev(d, "origin/main"));
    assert_eq!(
        (&rr["chained"], &rr["priorHead"], &rr["rebased"]),
        (&json!(true), &json!(r1), &over(&r1, &image, &onto))
    );
    assert_eq!((&rr["stillOpen"], rr.get("notCarried")), (&json!(2), None));
    let short = |c: &str| c.get(..12).unwrap().to_owned();
    assert_contains_all(
        &report(&done),
        &[
            &format!("building on round 1 at `{}`", short(&r1)),
            &format!("only the fix commits since `{}`", short(&image)),
            &format!("the chain was carried over a rebase from `{}`", short(&r1)),
            &format!("what the new base `{}` changed", short(&onto)),
        ],
    );
}

/// With nothing left open such a round still does not approve: it read the fix alone.
#[test]
fn a_carried_round_that_closes_every_finding_ends_at_warning() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let d = repo.path();
    round_one(d, runs.path());
    rebased_over(d, "src/other.rs", TRUNK);
    commit(d, "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    let s = step::start(&at(d, runs.path(), "r2")).unwrap();
    let done = judged(&runs.path().join("r2"), s, &[], true);
    assert_eq!(done["reReview"]["resolved"], json!(2), "{done}");
    assert_eq!(done["verdict"], json!("Warning"));
}

#[test]
fn a_rebase_alone_runs_no_lens_and_judges_the_open_findings() {
    for cleared in [false, true] {
        let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
        let (d, r2) = (repo.path(), runs.path().join("r2"));
        let r1 = round_one(d, runs.path());
        let image = rebased_over(d, "src/other.rs", TRUNK);
        let s = step::start(&at(d, runs.path(), "r2")).unwrap();
        assert_eq!(ids(&s), ["adjudicate-0", "adjudicate-1"], "no scout");
        let done = judged(&r2, s, &[], cleared);
        assert_eq!(done["lensRounds"], json!([]));
        assert_eq!(done["lensScope"], json!("delta"), "no full review");
        let (verdict, open) = if cleared {
            ("Warning (nothing to review)", 0)
        } else {
            ("Block", 2)
        };
        assert_eq!(
            (&done["verdict"], &done["reReview"]["stillOpen"]),
            (&json!(verdict), &json!(open))
        );
        assert_eq!(done["reReview"]["rebased"]["from"], json!(r1));
        let text = report(&done);
        assert_contains_all(
            &text,
            &["no lens ran", "the chain was carried over a rebase from"],
        );
        assert!(!text.contains("came back EMPTY"), "{text}");
        // The next round builds on this one, over the branch as it now leaves the trunk.
        let link = link_of(&r2);
        assert_eq!((&link["head"], &link["round"]), (&json!(image), &json!(2)));
        assert_eq!(link["covered"]["mergeBase"], json!(rev(d, "origin/main")));
    }
}

/// A rebase alone with nothing open has nothing to judge either: the run ends at once, never at the
/// old round's Approve.
#[test]
fn a_rebase_alone_with_nothing_open_ends_at_warning() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let d = repo.path();
    let r1 = common::rounds::clean_round(&at(d, runs.path(), "r1"));
    assert_eq!(r1["verdict"], json!("Approve"), "{r1}");
    rebased_over(d, "src/other.rs", TRUNK);
    let s = step::start(&at(d, runs.path(), "r2")).unwrap();
    common::rounds::ended_at_once(&s);
    assert_eq!(s["verdict"], json!("Warning (nothing to review)"));
}

/// A second rebase carries the chain again: the round before it says where its branch left the
/// trunk then.
#[test]
fn a_chain_is_carried_over_one_rebase_after_another() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let d = repo.path();
    round_one(d, runs.path());
    for (name, text) in [
        ("r2", "pub fn g() {}\n// 1\n"),
        ("r3", "pub fn g() {}\n// 2\n"),
    ] {
        let image = rebased_over(d, "src/other.rs", text);
        let s = step::start(&at(d, runs.path(), name)).unwrap();
        assert_eq!(adjudicators(&s), 2, "{name}: {s}");
        let done = drive(&runs.path().join(name), s, &[]);
        assert_eq!(done["reReview"]["rebased"]["to"], json!(image), "{name}");
    }
}

/// The delta asked from the last reviewed commit, as a fix round is: the rebase set it off the
/// branch, and the round still reads the fix alone, its base the commit that took its place.
#[test]
fn a_delta_from_the_reviewed_commit_is_carried_too() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let (d, r2) = (repo.path(), runs.path().join("r2"));
    let r1 = round_one(d, runs.path());
    let image = rebased_over(d, "src/other.rs", TRUNK);
    commit(d, "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    let s = step::start(&StartOptions {
        base: Some(r1),
        delta: true,
        ..at(d, runs.path(), "r2")
    })
    .unwrap();
    assert_eq!(adjudicators(&s), 2);
    let state = state_of(&r2);
    assert_eq!(state["diff"]["files"], json!(["src/lib.rs"]));
    let spec = state["context"]["spec"].as_str().unwrap();
    assert_eq!(
        spec, "fix",
        "the trunk's commit is no part of what it reviews"
    );
    assert_eq!(drive(&r2, s, &[])["base"], json!(image));
}

/// The periodic re-read of the whole branch waits for a commit after the rebase, and then reads it.
#[test]
fn the_period_reads_the_whole_branch_only_with_something_new() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let d = repo.path();
    round_one(d, runs.path());
    rebased_over(d, "src/other.rs", TRUNK);
    let asked = |name: &str, full_every| StartOptions {
        full_every,
        ..at(d, runs.path(), name)
    };
    let s = step::start(&asked("alone", 2)).unwrap();
    assert_eq!(ids(&s), ["adjudicate-0", "adjudicate-1"]);
    let s = step::start(&asked("every", 1)).unwrap();
    assert_eq!(ids(&s), ["scout-rust", "adjudicate-0", "adjudicate-1"]);
    commit(d, "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    step::start(&asked("new", 2)).unwrap();
    for name in ["every", "new"] {
        let state = state_of(&runs.path().join(name));
        assert_eq!(state["context"]["reReview"], json!("rescan"), "{name}");
        assert_eq!(state["diff"]["base"], json!("origin/main"), "{name}");
    }
}

/// An uncommitted edit after the rebase is read as what came since, not left out.
#[test]
fn an_uncommitted_edit_after_the_rebase_is_read() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let d = repo.path();
    round_one(d, runs.path());
    rebased_over(d, "src/other.rs", TRUNK);
    std::fs::write(d.join("src/lib.rs"), "pub fn f() -> u8 { 0 }\n").unwrap();
    let s = step::start(&at(d, runs.path(), "r2")).unwrap();
    assert_eq!(ids(&s), ["scout-rust", "adjudicate-0", "adjudicate-1"]);
    let state = state_of(&runs.path().join("r2"));
    assert_eq!(state["diff"]["files"], json!(["src/lib.rs"]));
}

/// A commit rewritten on the way is no carry: the run starts a new chain, names the open findings
/// and says which commit differs.
#[test]
fn an_edited_commit_starts_a_new_chain_and_says_why() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let d = repo.path();
    let r1 = round_one(d, runs.path());
    trunk_goes_on(d, "src/other.rs", TRUNK);
    git(d, &["rebase", "-q", "origin/main"]);
    std::fs::write(d.join("src/lib.rs"), "pub fn f() -> u8 { 2 }\n").unwrap();
    git(d, &["commit", "-qa", "--amend", "--no-edit"]);
    let s = step::start(&at(d, runs.path(), "r2")).unwrap();
    assert_eq!(ids(&s), ["scout-rust"]);
    let done = drive(&runs.path().join("r2"), s, &[]);
    let rr = &done["reReview"];
    assert_eq!((&rr["chained"], rr.get("rebased")), (&json!(false), None));
    assert_eq!(rr["notCarried"]["head"], json!(r1));
    let differs = format!(
        "`{}` does not make the patch of",
        rev(d, "HEAD").get(..12).unwrap()
    );
    let why = rr["reason"].as_str().unwrap();
    assert_contains_all(
        why,
        &["the chain was not carried over the rewrite", &differs],
    );
    assert_contains_all(&report(&done), &[&differs]);
}

/// With nothing but the rebase to read no gate runs either: the run's own, red, does not end it.
#[test]
fn a_rebase_alone_runs_no_gate() {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let d = repo.path();
    round_one(d, runs.path());
    rebased_over(d, "src/other.rs", TRUNK);
    let s = step::start(&StartOptions {
        gate: Some(GateSetup {
            path: Some(gate.path().into()),
            ..GateSetup::default()
        }),
        ..at(d, runs.path(), "r2")
    })
    .unwrap();
    assert_eq!(ids(&s), ["adjudicate-0", "adjudicate-1"]);
    let done = judged(&runs.path().join("r2"), s, &[], true);
    assert_eq!(done["verdict"], json!("Warning (nothing to review)"));
}

/// The chain of a run of one directory is carried by the branch's commits and read by its own.
#[test]
fn a_run_of_one_directory_is_carried_too() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let d = repo.path();
    let asked = |name: &str| StartOptions {
        path: Some("src".into()),
        ..at(d, runs.path(), name)
    };
    let r1 = common::rounds::clean_round(&asked("r1"));
    let image = rebased_over(d, "src/other.rs", TRUNK);
    std::fs::write(d.join("notes.rs"), "// n\n").unwrap();
    git(d, &["add", "."]);
    commit(d, "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    step::start(&asked("r2")).unwrap();
    let state = state_of(&runs.path().join("r2"));
    assert_eq!(state["chain"]["prior"]["rebased"]["from"], r1["head"]);
    assert_eq!(state["diff"]["base"], json!(image));
    assert_eq!(state["diff"]["files"], json!(["src/lib.rs"]));
}

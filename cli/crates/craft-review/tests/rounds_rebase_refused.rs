//! A `--delta` round from the last reviewed commit, refused because a rewrite its chain was not
//! carried over set that commit off the branch: the refusal says why it was not (realm @nick/craft,
//! node #1059).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::moved::trunk_goes_on;
use common::rebased::rewritten;
use common::restart::{package, red, red_fresh};
use common::rounds::{at, clean_round, commit, repo, round_one};
use common::{assert_contains_all, git};
use craft_review::step::{self, StartOptions};
use serde_json::json;

/// How the refusal of a delta from the commit the last round read ends.
const ADVICE: &str =
    "Give --base the commit an earlier review reviewed, or drop --delta for a full review";
const NOT_CARRIED: &str = "the chain of the branch's earlier rounds was not carried over: ";
const SET_ASIDE: &str = "a `fresh` run its red gate ended has set the chain aside";

/// Why the delta round from `reviewed` is refused, `fresh` or not.
#[track_caller]
fn refused(repo: &Path, runs: &Path, reviewed: &str, fresh: bool) -> String {
    let got = step::start(&StartOptions {
        base: Some(reviewed.to_owned()),
        delta: true,
        fresh,
        ..at(repo, runs, if fresh { "fresh" } else { "r2" })
    });
    let why = got.unwrap_err();
    assert!(why.refuses_argument(), "{why:?}");
    why.to_string()
}

/// A branch over another branch, which `parent` makes of the fixture's, both moved onto the trunk
/// that went on: the base given is the reviewed commit already, so the refusal names the branch's
/// own base and the run that can carry it.
#[track_caller]
fn refused_with_the_way_out(what: &str, parent: fn(&Path)) {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let d = repo.path();
    parent(d);
    git(d, &["branch", "parent"]);
    let reviewed = commit(d, "src/other.rs", "pub fn g() -> u8 { 1 }\n");
    let over = |name: &str| StartOptions {
        base: Some("parent".into()),
        ..at(d, runs.path(), name)
    };
    clean_round(&over("r1"));
    trunk_goes_on(d, "notes.txt", "n\n");
    git(d, &["rebase", "-q", "--rebase-merges", "origin/main"]);
    git(d, &["branch", "-f", "parent", "HEAD~1"]);
    let why = refused(d, runs.path(), &reviewed, false);
    assert_contains_all(
        &why,
        &[
            ADVICE,
            NOT_CARRIED,
            "which is not on origin's default branch",
            "a run without `--delta`, with `--base <that branch>`, can carry it if the reviewed commits were only moved",
        ],
    );
    // The way out it names does carry the chain.
    let s = step::start(&over("r3")).unwrap();
    assert_eq!(s["done"], json!(true), "{what}: nothing but the rebase");
    assert_eq!(
        s["reReview"]["rebased"]["from"],
        json!(reviewed),
        "{what}: {s}"
    );
}

#[test]
fn a_delta_over_a_restacked_branch_is_refused_with_the_way_out() {
    refused_with_the_way_out("a commit", |_| ());
}

/// Nor is a commit of the other branch that has no patch, or no single one, a reviewed one.
#[test]
fn an_empty_commit_or_a_merge_of_the_other_branch_does_not_hide_the_way_out() {
    refused_with_the_way_out("an empty commit first", |d| {
        git(d, &["reset", "-q", "--hard", "origin/main"]);
        git(d, &["commit", "-q", "--allow-empty", "-m", "empty"]);
        commit(d, "src/lib.rs", "pub fn f() -> u8 { 1 }\n");
    });
    refused_with_the_way_out("a merge", |d| {
        git(d, &["checkout", "-q", "-b", "side", "origin/main"]);
        std::fs::write(d.join("side.txt"), "s\n").unwrap();
        git(d, &["add", "."]);
        git(d, &["commit", "-qm", "side"]);
        git(d, &["checkout", "-q", "main"]);
        git(d, &["merge", "-q", "--no-ff", "--no-edit", "side"]);
    });
}

/// An empty commit or a merge among the reviewed ones is named itself: they are carried over no
/// base, so there is no way out to name.
#[test]
fn an_empty_commit_or_a_merge_among_the_reviewed_ones_is_named_with_no_way_out() {
    let empty: fn(&Path) = |d| git(d, &["commit", "-q", "--allow-empty", "-m", "empty"]);
    let merge: fn(&Path) = |d| {
        git(d, &["checkout", "-q", "-b", "side", "origin/main"]);
        git(d, &["commit", "-q", "--allow-empty", "-m", "side"]);
        git(d, &["checkout", "-q", "main"]);
        git(d, &["merge", "-q", "--no-ff", "--no-edit", "side"]);
    };
    for (made, why) in [
        (empty, "has no patch to compare"),
        (merge, "a merge among the commits that round read"),
    ] {
        let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
        let d = repo.path();
        git(d, &["branch", "parent"]);
        made(d);
        let reviewed = commit(d, "src/other.rs", "pub fn g() -> u8 { 1 }\n");
        clean_round(&StartOptions {
            base: Some("parent".into()),
            ..at(d, runs.path(), "r1")
        });
        trunk_goes_on(d, "notes.txt", "n\n");
        git(d, &["rebase", "-q", "--rebase-merges", "origin/main"]);
        let got = refused(d, runs.path(), &reviewed, false);
        assert_contains_all(&got, &[ADVICE, NOT_CARRIED, why]);
        assert!(!got.contains("without `--delta`"), "{got}");
    }
}

/// A red `fresh` run set the chain aside: the refusal says so, on a rewritten branch and on one
/// that is not, and says nothing of a chain where there never was one.
#[test]
fn a_delta_past_a_red_fresh_run_is_refused_for_it() {
    let gate = red();
    for (what, base_is_reviewed) in [("rewritten", true), ("not rewritten", false)] {
        let (repo, runs) = (package(), tempfile::tempdir().unwrap());
        let d = repo.path();
        let base = if base_is_reviewed {
            rewritten(d, runs.path())
        } else {
            round_one(d, runs.path());
            "origin/main".to_owned()
        };
        red_fresh(d, runs.path(), "red", gate.path());
        let why = refused(d, runs.path(), &base, false);
        assert!(
            why.ends_with(&format!("; {NOT_CARRIED}{SET_ASIDE}")),
            "{what}: {why}"
        );
    }
    let (repo, runs) = (package(), tempfile::tempdir().unwrap());
    red_fresh(repo.path(), runs.path(), "red", gate.path());
    let why = refused(repo.path(), runs.path(), "origin/main", false);
    assert!(why.ends_with(ADVICE), "{why}");
}

/// Another reason is named as it is, with no way out it does not have; a run that asked for no
/// chain has none to name.
#[test]
fn a_refused_delta_names_the_reason_its_chain_was_not_carried() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let d = repo.path();
    let reviewed = rewritten(d, runs.path());
    let why = refused(d, runs.path(), &reviewed, false);
    assert_contains_all(&why, &[ADVICE, NOT_CARRIED, "does not make the patch of"]);
    assert!(!why.contains("without `--delta`"), "{why}");
    let why = refused(d, runs.path(), &reviewed, true);
    assert!(why.ends_with(ADVICE), "{why}");
}

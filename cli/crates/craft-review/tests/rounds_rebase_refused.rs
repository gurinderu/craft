//! A `--delta` round from the last reviewed commit, refused because a rewrite its chain was not
//! carried over set that commit off the branch: the refusal says why it was not (realm @nick/craft,
//! node #1059).
#![expect(
    clippy::unwrap_used,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::moved::trunk_goes_on;
use common::rebased::rewritten;
use common::rounds::{at, clean_round, commit, repo};
use common::{assert_contains_all, git};
use craft_review::step::{self, StartOptions};

/// How the refusal of a delta from the commit the last round read ends.
const ADVICE: &str =
    "Give --base the commit an earlier review reviewed, or drop --delta for a full review";
const NOT_CARRIED: &str =
    "the chain of the branch's earlier rounds was not carried over its rewrite";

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

/// A branch over another branch, both moved onto the trunk that went on: the base given is the
/// reviewed commit already, so the refusal names the branch's own base and the run that carries it.
#[test]
fn a_delta_over_a_restacked_branch_is_refused_with_the_way_out() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let d = repo.path();
    git(d, &["branch", "parent"]);
    let reviewed = commit(d, "src/other.rs", "pub fn g() -> u8 { 1 }\n");
    let over = |name: &str| StartOptions {
        base: Some("parent".into()),
        ..at(d, runs.path(), name)
    };
    clean_round(&over("r1"));
    trunk_goes_on(d, "notes.txt", "n\n");
    git(d, &["rebase", "-q", "origin/main"]);
    git(d, &["branch", "-f", "parent", "HEAD~1"]);
    let why = refused(d, runs.path(), &reviewed, false);
    assert_contains_all(
        &why,
        &[
            ADVICE,
            NOT_CARRIED,
            "which is not on origin's default branch",
            "without `--delta`, with `--base <that branch>`",
        ],
    );
    // The way out it names does carry the chain.
    let s = step::start(&over("r3")).unwrap();
    assert_eq!(
        s["done"],
        serde_json::json!(true),
        "nothing but the rebase: {s}"
    );
    assert_eq!(
        s["reReview"]["rebased"]["from"],
        serde_json::json!(reviewed)
    );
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

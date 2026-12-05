//! A run on a pull request names it in its finished step (`pr`), and marks a release-please
//! release PR (`release`) — told by the head branch gh already names for the chain, no call more —
//! so the record and its index line say the review was a release's (realm @nick/craft, node #763).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::pr_gh::{detached, fork_pr, pr, pr_gh, rev, to_end};
use craft_review::publish::PostSetup;
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

/// The run `runs/<name>` over `repo`, gh asked through `gh` with `pr` given, driven to its end:
/// the chain its state kept at the start, and its finished step.
fn finished(
    repo: &Path,
    runs: &Path,
    name: &str,
    gh: &PostSetup,
    pr: Option<u64>,
) -> (Value, Value) {
    let run = runs.join(name);
    let s = step::start(&StartOptions {
        run_dir: run.clone(),
        pr,
        chain_gh: Some(gh.clone()),
        ..common::opts(repo, runs)
    })
    .unwrap();
    let st = std::fs::read_to_string(run.join("state.json")).unwrap();
    let chain = serde_json::from_str::<Value>(&st).unwrap()["chain"].clone();
    (chain, to_end(&run, s))
}

/// A run with `pr` given on a detached `HEAD` that is the head of a PR whose head branch is `head`.
fn on_pr(head_branch: &str, fork: bool) -> (Value, Value) {
    let (keep, runs) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let repo = detached(runs.path());
    let head = rev(repo.path(), "HEAD");
    let view = if fork {
        fork_pr(41, "someone", head_branch, &head)
    } else {
        pr(41, head_branch, &head)
    };
    let gh = pr_gh(&keep.path().join("gh"), "", &view.to_string());
    finished(repo.path(), runs.path(), "r2", &gh, Some(41))
}

#[test]
fn a_release_please_pr_is_named_and_marked_a_release() {
    let (chain, done) = on_pr("release-please--branches--main", false);
    assert_eq!(
        (&chain["pr"], &chain["release"]),
        (&json!(41), &json!(true))
    );
    assert_eq!(
        (&done["pr"], &done["release"]),
        (&json!(41), &json!(true)),
        "{done}"
    );
}

#[test]
fn an_ordinary_pr_is_named_but_not_marked() {
    let (chain, done) = on_pr("feat/x", false);
    assert_eq!(chain["pr"], json!(41));
    assert_eq!(chain.get("release"), None, "{chain}");
    assert_eq!(done["pr"], json!(41));
    assert_eq!(done.get("release"), None, "{done}");
}

#[test]
fn a_forks_branch_of_the_release_name_is_no_release() {
    let (_, done) = on_pr("release-please--branches--main", true);
    assert_eq!(done["pr"], json!(41));
    assert_eq!(done.get("release"), None, "{done}");
}

#[test]
fn a_release_pr_given_on_a_checked_out_branch_is_marked_too() {
    let (keep, runs) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let repo = common::fixture(true);
    let head = rev(repo.path(), "HEAD");
    let view = pr(41, "release-please--branches--main", &head).to_string();
    let gh = pr_gh(&keep.path().join("gh"), "", &view);
    let (chain, done) = finished(repo.path(), runs.path(), "r1", &gh, Some(41));
    assert_eq!(
        chain["branch"],
        json!("main"),
        "the checked-out branch keys the chain"
    );
    assert_eq!(
        (&done["pr"], &done["release"]),
        (&json!(41), &json!(true)),
        "{done}"
    );
}

#[test]
fn a_pr_gh_does_not_say_is_the_repositorys_own_is_no_release() {
    let (keep, runs) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let repo = detached(runs.path());
    let head = rev(repo.path(), "HEAD");
    let mut view = pr(41, "release-please--branches--main", &head);
    view.as_object_mut().unwrap().remove("isCrossRepository");
    let gh = pr_gh(&keep.path().join("gh"), "", &view.to_string());
    let (_, done) = finished(repo.path(), runs.path(), "r2", &gh, Some(41));
    assert_eq!(done["pr"], json!(41));
    assert_eq!(done.get("release"), None, "{done}");
}

#[test]
fn a_run_with_no_pr_names_neither() {
    let (keep, runs) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let repo = common::fixture(true);
    let gh = pr_gh(&keep.path().join("gh"), "[]", "");
    let (_, done) = finished(repo.path(), runs.path(), "r1", &gh, None);
    assert_eq!(
        (done.get("pr"), done.get("release")),
        (None, None),
        "{done}"
    );
}

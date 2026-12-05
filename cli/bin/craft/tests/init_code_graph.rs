//! `craft init` and the code graph (realm @nick/craft, node #529): `--write` asks
//! `codebase-memory-mcp` whether it answers and which project indexes the repository, writes that
//! as the profile's `[code_graph]`, and says so — the project at the checkout, else craft's own
//! wherever a review left its root (node #640); a graph that is missing or fails is said to be
//! not available, and init still succeeds. A stand-in program on a PATH of the test's own.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the fixture helpers fail the test loudly, like the tests they serve"
)]

mod graph_init;

use std::path::Path;
use std::process::Command;

use graph_init::{indexing, init, listing, repo, stub};

/// Where a review last moved craft's own project: its worktree of a pull request.
const REVIEW_WORKTREE: &str = "/home/u/.craft/worktrees/repo-0123456789ab/pr-7-abc";

/// The name a review gives craft's own project of `repo`.
fn own(repo: &str) -> String {
    craft_review::consumers::craft_project(Path::new(repo)).unwrap()
}

#[test]
fn init_writes_the_code_graph_that_answers_for_the_repository() {
    let tmp = tempfile::tempdir().unwrap();
    let t = tmp.path();
    let repo = repo(t);
    let bin = indexing(t, &repo);
    let (v, profile) = init(t, &bin, &repo, "--write");
    assert_eq!(v["codeGraph"]["project"], "mine");
    assert!(
        v["codeGraphSays"]
            .as_str()
            .unwrap()
            .contains("indexes this repository as mine")
    );
    assert!(profile.contains("[code_graph]"), "{profile}");
    assert!(
        profile.contains("tool = \"codebase-memory-mcp\""),
        "{profile}"
    );
    assert!(profile.contains("state = \"indexed\""), "{profile}");
    assert!(profile.contains("project = \"mine\""), "{profile}");
}

#[test]
fn init_says_a_failing_code_graph_is_not_available_and_still_writes() {
    let tmp = tempfile::tempdir().unwrap();
    let t = tmp.path();
    let repo = repo(t);
    let bin = stub(t, "#!/bin/sh\necho 'database locked' >&2\nexit 3\n");
    let (v, profile) = init(t, &bin, &repo, "--write");
    let says = v["codeGraphSays"].as_str().unwrap();
    assert!(
        says.contains("is not available (list_projects: database locked)"),
        "{says}"
    );
    assert!(says.contains("name search alone"), "{says}");
    assert!(profile.contains("state = \"unavailable\""), "{profile}");
}

#[test]
fn init_records_craft_s_own_project_on_a_review_worktree_as_indexed() {
    let tmp = tempfile::tempdir().unwrap();
    let t = tmp.path();
    let repo = repo(t);
    let own = own(&repo);
    let bin = listing(t, &[("other", "/x"), (&own, REVIEW_WORKTREE)]);
    let (v, profile) = init(t, &bin, &repo, "--write");
    assert_eq!(v["codeGraph"]["project"], own.as_str(), "{v}");
    let says = v["codeGraphSays"].as_str().unwrap();
    assert!(
        says.contains(&format!(
            "indexes this repository as {own}, craft's own project"
        )),
        "{says}"
    );
    assert!(!says.contains("leaves alone"), "{says}");
    assert!(profile.contains("state = \"indexed\""), "{profile}");
    assert!(
        profile.contains(&format!("project = \"{own}\"")),
        "{profile}"
    );
}

#[test]
fn init_reports_the_project_at_the_checkout_over_craft_s_own() {
    let tmp = tempfile::tempdir().unwrap();
    let t = tmp.path();
    let repo = repo(t);
    let own = own(&repo);
    let bin = listing(t, &[(&own, REVIEW_WORKTREE), ("mine", &repo)]);
    let (v, profile) = init(t, &bin, &repo, "--write");
    assert_eq!(v["codeGraph"]["project"], "mine", "{v}");
    let says = v["codeGraphSays"].as_str().unwrap();
    assert!(
        says.contains("indexes this repository as mine, which a review leaves alone"),
        "{says}"
    );
    assert!(profile.contains("project = \"mine\""), "{profile}");
}

#[test]
fn init_records_a_graph_of_neither_project_as_unindexed() {
    let tmp = tempfile::tempdir().unwrap();
    let t = tmp.path();
    let repo = repo(t);
    let bin = listing(t, &[("craft-review-other-0123456789ab", REVIEW_WORKTREE)]);
    let (v, profile) = init(t, &bin, &repo, "--write");
    let says = v["codeGraphSays"].as_str().unwrap();
    assert!(
        says.contains("indexes no project of this repository yet"),
        "{says}"
    );
    assert!(says.contains(&own(&repo)), "{says}");
    assert!(profile.contains("state = \"unindexed\""), "{profile}");
}

/// Runs `git <args>` in `dir`, failing the test when it fails.
fn git(dir: &str, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .status()
        .unwrap();
    assert!(ok.success(), "git {args:?}");
}

#[test]
fn init_in_the_main_checkout_finds_the_project_a_review_named_on_a_linked_worktree() {
    let tmp = tempfile::tempdir().unwrap();
    let t = tmp.path();
    let repo = repo(t);
    git(&repo, &["commit", "-q", "--allow-empty", "-m", "init"]);
    let wt = t.join("wt");
    git(
        &repo,
        &["worktree", "add", "-q", "--detach", wt.to_str().unwrap()],
    );
    let wt = wt.canonicalize().unwrap().display().to_string();
    // The name a review gives its project when it reads the linked worktree.
    let reviewed = own(&wt);
    let bin = listing(t, &[(&reviewed, &wt)]);
    let (v, profile) = init(t, &bin, &repo, "--write");
    assert_eq!(v["codeGraph"]["project"], reviewed.as_str(), "{v}");
    assert!(profile.contains("state = \"indexed\""), "{profile}");
    assert!(
        profile.contains(&format!("project = \"{reviewed}\"")),
        "{profile}"
    );
}

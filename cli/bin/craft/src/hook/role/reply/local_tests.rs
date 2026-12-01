use std::path::Path;
use std::process::Command;
use std::time::Duration;

use super::Real;
use crate::hook::role::reply::deadline::Deadline;
use crate::hook::role::reply::judge::World;

const HEAD: &str = "1111111111111111111111111111111111111111";

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

#[test]
fn git_counts_the_commits_after_a_review_and_names_what_the_checkout_lacks() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    git(r, &["init", "-q", "-b", "main"]);
    let mut commits = Vec::new();
    for f in ["a", "b", "c"] {
        std::fs::write(r.join(f), f).unwrap();
        git(r, &["add", "."]);
        git(r, &["commit", "-qm", f]);
        commits.push(git(r, &["rev-parse", "HEAD"]));
    }
    let (first, head) = (&commits[0], &commits[2]);
    let world = Real::new(None);
    assert_eq!(world.since(r, first, head, None), Ok(Some(2)));
    assert_eq!(world.since(r, head, head, None), Ok(Some(0)));
    assert_eq!(
        world.since(r, HEAD, head, None),
        Ok(None),
        "a commit the checkout lacks"
    );
    assert_eq!(
        world.since(r, "abc", head, None),
        Ok(None),
        "not a commit name"
    );
    let lost = world.since(r, first, HEAD, None).unwrap_err();
    assert!(
        lost.contains("111111111111") && lost.contains("not in the checkout"),
        "{lost}"
    );
}

fn commit(r: &Path, file: &str) -> String {
    std::fs::write(r.join(file), file).unwrap();
    git(r, &["add", "."]);
    git(r, &["commit", "-qm", file]);
    git(r, &["rev-parse", "HEAD"])
}

/// A branch `feat` reviewed on its first commit, then `main` moved on: the checkout, the reviewed
/// commit, and `main`'s new commit.
fn branched() -> (tempfile::TempDir, String, String) {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    git(r, &["init", "-q", "-b", "main"]);
    commit(r, "root");
    git(r, &["checkout", "-qb", "feat"]);
    let reviewed = commit(r, "a");
    git(r, &["checkout", "-q", "main"]);
    let trunk = commit(r, "trunk");
    git(r, &["update-ref", "refs/remotes/origin/main", &trunk]);
    git(r, &["checkout", "-q", "feat"]);
    (d, reviewed, trunk)
}

fn merge_main(r: &Path) -> String {
    git(r, &["merge", "-q", "--no-edit", "main"]);
    git(r, &["rev-parse", "HEAD"])
}

#[test]
fn a_merge_of_the_base_branch_after_the_review_is_no_fix() {
    let (d, reviewed, _) = branched();
    let r = d.path();
    let head = merge_main(r);
    let world = Real::new(None);
    assert_eq!(world.since(r, &reviewed, &head, Some("main")), Ok(Some(0)));
    assert_eq!(
        world.since(r, &reviewed, &head, Some("gone")),
        Ok(Some(1)),
        "without origin/<base> its commits count, the merge does not"
    );
    assert_eq!(world.since(r, &reviewed, &head, None), Ok(Some(1)));
    let fixed = commit(r, "fix");
    assert_eq!(world.since(r, &reviewed, &fixed, Some("main")), Ok(Some(1)));
}

#[test]
fn a_fix_then_a_merge_of_the_base_branch_is_one_fix() {
    let (d, reviewed, _) = branched();
    let r = d.path();
    commit(r, "fix");
    let head = merge_main(r);
    let world = Real::new(None);
    assert_eq!(world.since(r, &reviewed, &head, Some("main")), Ok(Some(1)));
}

#[test]
fn past_the_deadline_git_is_not_asked_and_the_store_needs_a_home() {
    let (d, reviewed, trunk) = branched();
    let mut world = Real::new(None);
    world.deadline = Deadline::after(Duration::ZERO);
    let why = world.since(d.path(), &reviewed, &trunk, None).unwrap_err();
    assert!(why.contains("ran out"), "{why}");
    assert!(
        world
            .read_head(HEAD)
            .unwrap_err()
            .contains("no ~/.craft/runs")
    );
}

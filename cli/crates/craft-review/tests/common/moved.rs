//! A branch moved onto a trunk that went on, for the tests of a chain carried over that rebase
//! (realm @nick/craft, node #1059).
#![expect(
    clippy::unwrap_used,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

use std::path::Path;

use super::git;

/// The commit `rev` names.
pub fn at(repo: &Path, rev: &str) -> String {
    let out = super::git_in(repo)
        .args(["rev-parse", "--verify", rev])
        .output()
        .unwrap();
    assert!(out.status.success(), "{rev}");
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

/// Moves `origin/main` on by one commit writing `text` to `file`, the branch left as it is.
pub fn trunk_goes_on(repo: &Path, file: &str, text: &str) {
    git(repo, &["checkout", "-q", "--detach", "origin/main"]);
    std::fs::write(repo.join(file), text).unwrap();
    git(repo, &["add", "."]);
    git(repo, &["commit", "-qm", "trunk"]);
    git(repo, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(repo, &["checkout", "-q", "main"]);
}

/// Rebases the branch onto a trunk that changed `file` to `text`; its new head.
pub fn rebased_over(repo: &Path, file: &str, text: &str) -> String {
    trunk_goes_on(repo, file, text);
    git(repo, &["rebase", "-q", "origin/main"]);
    at(repo, "HEAD")
}

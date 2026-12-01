use std::env;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

use super::{CLAUDE_CODE, Ran, git, put, repo, run};
use crate::exe::write_executable;

fn release(root: &Path) -> Ran {
    run(root, &["--branch", "release", "--message", "publish"])
}

fn assert_no_release(root: &Path) {
    assert_eq!(git(root, &["branch", "--list", "release"]), "");
}

fn assert_dirty_refused(staged: bool) {
    let r = repo();
    let root = r.path();
    put(root, "README.md", "edited");
    if staged {
        git(root, &["add", "README.md"]);
    }
    let ran = release(root);
    assert_eq!(ran.code, 1, "{}", ran.out);
    assert!(ran.err.contains("the checkout is not clean"), "{}", ran.err);
    assert!(ran.err.contains("README.md"), "{}", ran.err);
    assert_no_release(root);
}

#[test]
fn refuses_a_staged_tracked_edit() {
    assert_dirty_refused(true);
}

#[test]
fn refuses_an_unstaged_tracked_edit() {
    assert_dirty_refused(false);
}

#[test]
fn a_tracked_file_excluded_in_the_empty_release_index_still_ships() {
    let r = repo();
    let root = r.path();
    put(root, ".git/info/exclude", "/skills/a/SKILL.md\n");
    let ran = release(root);
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert_eq!(git(root, &["show", "release:skills/a/SKILL.md"]), "body");
}

#[test]
fn a_tracked_dangling_delivery_link_prevents_a_release() {
    let r = repo();
    let root = r.path();
    let link = "integrations/claude-code/broken";
    symlink("missing", root.join(link)).unwrap();
    git(root, &["add", link]);
    git(root, &["commit", "-qm", "dangling link"]);
    let ran = release(root);
    assert_eq!(ran.code, 1, "{}", ran.out);
    assert!(ran.err.contains(link), "{}", ran.err);
    assert_no_release(root);
}

#[test]
fn a_delivery_link_to_a_file_or_a_directory_outside_the_checkout_is_refused() {
    let outside = super::dir();
    put(outside.path(), "secret/key", "secret");
    for (link, target) in [
        (
            "integrations/claude-code/key",
            outside.path().join("secret/key"),
        ),
        (
            "integrations/claude-code/secret",
            outside.path().join("secret"),
        ),
        // Inside the checkout's directory, but git's own files are not the checkout's.
        (
            "integrations/claude-code/config",
            "../../.git/config".into(),
        ),
    ] {
        let r = repo();
        let root = r.path();
        symlink(&target, root.join(link)).unwrap();
        git(root, &["add", link]);
        git(root, &["commit", "-qm", "outside link"]);
        let ran = release(root);
        assert_eq!(ran.code, 1, "{}", ran.out);
        assert!(
            ran.err.contains(link) && ran.err.contains("outside the checkout"),
            "{}",
            ran.err
        );
        assert_no_release(root);
    }
}

#[test]
fn a_branch_checked_out_in_a_worktree_is_not_moved() {
    let r = repo();
    let root = r.path();
    let main = git(root, &["rev-parse", "main"]);
    let ran = run(root, &["--branch", "main", "--message", "publish"]);
    assert_eq!(ran.code, 1, "{}", ran.out);
    assert!(
        ran.err.contains("refs/heads/main is checked out"),
        "{}",
        ran.err
    );
    assert_eq!(git(root, &["rev-parse", "main"]), main);
    assert_eq!(git(root, &["status", "--porcelain"]), "");

    git(root, &["branch", "release"]);
    let scratch = super::dir();
    let wt = scratch.path().join("wt");
    git(
        root,
        &["worktree", "add", "-q", wt.to_str().unwrap(), "release"],
    );
    let ran = release(root);
    assert_eq!(ran.code, 1, "{}", ran.out);
    assert!(
        ran.err.contains("refs/heads/release is checked out")
            && ran
                .err
                .contains(&wt.canonicalize().unwrap().display().to_string()),
        "{}",
        ran.err
    );
    assert_eq!(git(root, &["rev-parse", "release"]), main);
    assert_eq!(git(&wt, &["rev-parse", "HEAD"]), main);
    assert_eq!(git(&wt, &["status", "--porcelain"]), "");
}

#[test]
fn a_branch_advanced_after_the_parent_read_keeps_the_other_writers_commit() {
    const BIN: &str = ".git/xtask-release-test-bin";
    if Path::new(BIN).join("git").is_file() {
        let ran = release(Path::new("."));
        assert_eq!(ran.code, 1, "{}", ran.out);
        assert!(
            ran.err.starts_with(&format!(
                "{CLAUDE_CODE}: git update-ref refs/heads/release "
            )),
            "{}",
            ran.err
        );
        return;
    }

    let r = repo();
    let root = r.path();
    git(root, &["branch", "release"]);
    git(
        root,
        &["commit", "--allow-empty", "-qm", "competing writer"],
    );
    let winner = git(root, &["rev-parse", "HEAD"]);

    // Only the child running this test sees the stand-in. Both writes use real Git;
    // commit-tree runs after the parent read and before the guarded update-ref.
    let bin = root.join(BIN);
    std::fs::create_dir(&bin).unwrap();
    write_executable(
        &bin.join("git"),
        r#"#!/bin/sh
export PATH="${PATH#*:}"
if [ "$1" = commit-tree ]; then
    git update-ref refs/heads/release HEAD HEAD^ || exit 1
fi
exec git "$@"
"#,
    )
    .unwrap();
    let path = env::var_os("PATH").unwrap();
    let child_path = env::join_paths(std::iter::once(bin).chain(env::split_paths(&path))).unwrap();
    let child = Command::new(env::current_exe().unwrap())
        .args([
            "--exact",
            std::thread::current().name().unwrap(),
            "--nocapture",
        ])
        .current_dir(root)
        .env("PATH", child_path)
        .output()
        .unwrap();
    assert!(
        child.status.success(),
        "{}",
        String::from_utf8_lossy(&child.stderr)
    );
    assert_eq!(git(root, &["rev-parse", "release"]), winner);
}

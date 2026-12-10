//! git in the checkout's copy kept to the copy, over a copy laid inside another repository (realm
//! @nick/craft, node #936).
#![cfg(unix)]

use std::path::{Path, PathBuf};

use super::super::tests::git_out;
use super::{CEILING, CopyGit, as_repo, ceiling};
use crate::gate::tests::git;

/// Every file under `dir`, with its bytes.
fn files(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut all = Vec::new();
    let mut todo = vec![dir.to_owned()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                todo.push(p);
            } else {
                all.push((p.clone(), std::fs::read(&p).unwrap()));
            }
        }
    }
    all.sort();
    all
}

/// A repository with one commit, and the copy's place inside it.
fn outer() -> (tempfile::TempDir, PathBuf) {
    let outer = tempfile::tempdir().unwrap();
    let o = outer.path();
    git(o, &["init", "-q", "-b", "main"]);
    std::fs::write(o.join("mine.txt"), "the user's own\n").unwrap();
    git(o, &["add", "."]);
    git(o, &["commit", "-qm", "the user's"]);
    let to = o.join("scratch/copy-1/tree");
    std::fs::create_dir_all(to.join("src")).unwrap();
    std::fs::write(to.join("src/lib.rs"), "pub fn f() {}\n").unwrap();
    (outer, to)
}

/// What the repository at `o` holds: its history, its index and its objects.
fn held(o: &Path) -> (String, Vec<(PathBuf, Vec<u8>)>) {
    let git_dir = o.join(".git");
    let mut index_and_objects = files(&git_dir.join("objects"));
    index_and_objects.push((
        git_dir.join("index"),
        std::fs::read(git_dir.join("index")).unwrap(),
    ));
    (
        git_out(o, &["log", "--all", "--format=%H"]),
        index_and_objects,
    )
}

/// The copy's repository made, then spoiled by `spoil` before its files are committed.
fn spoiled_between_steps(cause: &str, spoil: impl Fn(&Path, &Path)) {
    let (outer, to) = outer();
    let before = held(outer.path());
    let git = CopyGit::at(&to).unwrap();
    git.init().unwrap();
    spoil(&to, outer.path());
    let err = git.commit_all().unwrap_err();
    assert!(
        err.contains(&format!(".git {cause}, so nothing was committed")),
        "{err}"
    );
    assert_eq!(
        held(outer.path()),
        before,
        "no commit, no index change and no new object in the repository around the copy"
    );
}

#[test]
fn a_copy_whose_git_went_between_steps_writes_nothing_in_the_repository_around_it() {
    spoiled_between_steps("is gone", |to, _| {
        std::fs::remove_dir_all(to.join(".git")).unwrap();
    });
}

#[test]
fn a_copy_whose_git_became_a_file_naming_another_repository_is_refused() {
    spoiled_between_steps("is no directory", |to, o| {
        std::fs::remove_dir_all(to.join(".git")).unwrap();
        let gitfile = format!("gitdir: {}\n", o.join(".git").display());
        std::fs::write(to.join(".git"), gitfile).unwrap();
    });
}

#[test]
fn a_copy_whose_git_became_a_link_to_another_repository_is_refused() {
    spoiled_between_steps("is a link", |to, o| {
        std::fs::remove_dir_all(to.join(".git")).unwrap();
        std::os::unix::fs::symlink(o.join(".git"), to.join(".git")).unwrap();
    });
}

#[test]
fn a_copy_inside_another_repository_is_committed_in_its_own_alone() {
    let (outer, to) = outer();
    let before = held(outer.path());
    as_repo(&to).unwrap();
    assert_eq!(
        git_out(&to, &["show", "HEAD:src/lib.rs"]),
        "pub fn f() {}\n"
    );
    assert_eq!(
        git_out(&to, &["log", "--format=%s"]),
        "craft: the checkout as the review read it\n"
    );
    assert_eq!(
        held(outer.path()),
        before,
        "the repository around it untouched"
    );
}

#[test]
fn git_in_the_copy_or_beside_it_looks_for_no_repository_around_them() {
    let (_outer, to) = outer();
    let git = CopyGit::at(&to).unwrap();
    let out = git
        .command(&[], &["rev-parse", "--git-dir"])
        .output()
        .unwrap();
    assert!(!out.status.success(), "{out:?}");
    // Where cargo-mutants starts: git never stops at the directory it starts in.
    let beside = std::process::Command::new("git")
        .args(["rev-parse", "--git-dir"])
        .current_dir(to.parent().unwrap())
        .env(CEILING, ceiling(&to).unwrap())
        .output()
        .unwrap();
    assert!(!beside.status.success(), "{beside:?}");
}

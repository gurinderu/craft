//! git in the checkout's copy kept to the copy, over a copy laid inside another repository (realm
//! @nick/craft, node #936).
#![cfg(unix)]

use std::path::{Path, PathBuf};

use super::super::tests::git_out;
use super::{CopyGit, as_repo};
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
pub(super) fn outer() -> (tempfile::TempDir, PathBuf) {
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
fn a_copy_whose_git_cannot_be_looked_at_says_so_not_that_it_is_gone() {
    use std::os::unix::fs::PermissionsExt;
    let (_outer, to) = outer();
    let git = CopyGit::at(&to).unwrap();
    git.init().unwrap();
    std::fs::set_permissions(&to, std::fs::Permissions::from_mode(0o000)).unwrap();
    let seen = std::fs::symlink_metadata(to.join(".git")).is_ok();
    let refused = git.commit_all();
    std::fs::set_permissions(&to, std::fs::Permissions::from_mode(0o755)).unwrap();
    if seen {
        #[expect(
            clippy::print_stdout,
            reason = "a skipped case says so in the test's output"
        )]
        {
            println!("skipped: this user reads a directory with no permissions");
        }
        return;
    }
    let err = refused.unwrap_err();
    assert!(err.contains(".git cannot be read ("), "{err}");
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

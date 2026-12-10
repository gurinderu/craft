//! git in the checkout's copy kept to the copy, over a copy laid inside another repository (realm
//! @nick/craft, node #936).
#![cfg(unix)]

use std::path::{Path, PathBuf};

use super::{CopyGit, as_repo, ceiling};
use crate::gate::tests::git;

fn git_out(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap()
}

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
fn spoiled_between_steps(spoil: impl Fn(&Path, &Path)) {
    let (outer, to) = outer();
    let before = held(outer.path());
    let git = CopyGit::at(&to).unwrap();
    git.init().unwrap();
    spoil(&to, outer.path());
    let err = git.commit_all().unwrap_err();
    assert!(
        err.contains(".git is gone or is no directory of its own"),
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
    spoiled_between_steps(|to, _| std::fs::remove_dir_all(to.join(".git")).unwrap());
}

#[test]
fn a_copy_whose_git_became_a_file_naming_another_repository_is_refused() {
    spoiled_between_steps(|to, o| {
        std::fs::remove_dir_all(to.join(".git")).unwrap();
        let gitfile = format!("gitdir: {}\n", o.join(".git").display());
        std::fs::write(to.join(".git"), gitfile).unwrap();
    });
}

#[test]
fn a_copy_whose_git_became_a_link_to_another_repository_is_refused() {
    spoiled_between_steps(|to, o| {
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
fn git_in_the_copy_looks_for_no_repository_above_it() {
    let (_outer, to) = outer();
    let git = CopyGit::at(&to).unwrap();
    let out = git
        .command(&[], &["rev-parse", "--git-dir"])
        .output()
        .unwrap();
    assert!(
        !out.status.success(),
        "found {}",
        String::from_utf8_lossy(&out.stdout)
    );
}

#[test]
fn the_ceiling_is_the_copy_s_parent() {
    let first = ceiling(Path::new("/scratch/copy-1/tree")).unwrap();
    assert_eq!(first, "/scratch/copy-1");
    let err = ceiling(Path::new("/scr:atch/tree")).unwrap_err();
    assert!(err.contains("GIT_CEILING_DIRECTORIES"), "{err}");
}

#[test]
fn the_copy_s_git_drops_the_repository_a_hook_s_variables_name() {
    let git = CopyGit::at(Path::new("/copy")).unwrap();
    let cmd = git.command(&[], &["init", "-q"]);
    let removed: Vec<&std::ffi::OsStr> = cmd
        .get_envs()
        .filter(|(_, v)| v.is_none())
        .map(|(k, _)| k)
        .collect();
    for var in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_OBJECT_DIRECTORY",
        "GIT_COMMON_DIR",
    ] {
        assert!(
            removed.contains(&std::ffi::OsStr::new(var)),
            "{var}: {removed:?}"
        );
    }
    for var in crate::sources::REPO_VARS {
        assert!(removed.contains(&std::ffi::OsStr::new(var)), "{var}");
    }
    let args: Vec<&std::ffi::OsStr> = cmd.get_args().collect();
    assert!(
        args.contains(&std::ffi::OsStr::new("core.hooksPath=/dev/null")),
        "{args:?}"
    );
}

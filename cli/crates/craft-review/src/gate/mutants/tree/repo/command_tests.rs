#![cfg(unix)]
//! The shape of git's command in the checkout's copy: the bound on its search for a repository,
//! and the variables and options it runs without (realm @nick/craft, nodes #653, #936).

use std::path::Path;

use super::tests::outer;
use super::{CEILING, CopyGit, ceiling};

#[test]
fn the_ceiling_is_the_copy_s_parent_and_the_directory_above_it() {
    let list = ceiling(Path::new("/scratch/copy-1/tree")).unwrap();
    assert_eq!(list, "/scratch/copy-1:/scratch");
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

/// Once the copy's repository is made, `add` and `commit` name it and the copy outright: the
/// flags are the copy's own `.git` and the copy, both resolved — the copy here reached through a
/// linked directory, so a flag left unresolved names another path.
#[test]
fn the_copy_s_repository_and_work_tree_are_named_outright() {
    let (outer, real) = outer();
    let linked = outer.path().join("linked");
    std::os::unix::fs::symlink(real.parent().unwrap(), &linked).unwrap();
    let to = linked.join(real.file_name().unwrap());
    let git = CopyGit::at(&to).unwrap();
    git.init().unwrap();
    let top = std::fs::canonicalize(&to).unwrap();
    assert_ne!(top, to, "the copy's path goes through a link");
    assert_eq!(top, std::fs::canonicalize(&real).unwrap());
    let (dir, tree) = git.own().unwrap();
    assert_eq!(
        dir,
        std::ffi::OsString::from(format!("--git-dir={}", top.join(".git").display()))
    );
    assert_eq!(
        tree,
        std::ffi::OsString::from(format!("--work-tree={}", top.display()))
    );
}

/// A work tree the copy's own config names elsewhere is not what is committed: the copy is, as
/// `--work-tree` names it.
#[test]
fn a_work_tree_the_copy_s_config_names_elsewhere_is_not_committed() {
    let (outer, to) = outer();
    let elsewhere = outer.path().join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::fs::write(elsewhere.join("stray.txt"), "not the copy's\n").unwrap();
    let git = CopyGit::at(&to).unwrap();
    git.init().unwrap();
    let set = std::process::Command::new("git")
        .arg("-C")
        .arg(&to)
        .args(["config", "core.worktree"])
        .arg(&elsewhere)
        .output()
        .unwrap();
    assert!(set.status.success(), "{set:?}");
    git.commit_all().unwrap();
    let listed = super::super::tests::git_out(&to, &["ls-tree", "-r", "--name-only", "HEAD"]);
    assert_eq!(listed.trim(), "src/lib.rs", "{listed}");
}

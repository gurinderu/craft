//! The checkout's copy over real checkouts: what it holds, and that nothing it does writes through
//! a link to the checkout or outside it (realm @nick/craft, node #653).
#![cfg(unix)]

use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use super::{Copier, as_repo, carry_toolchain, copy, git_in, inside_and_apart, open_regular};
use crate::gate::mutants::scratch::Scratch;
use crate::gate::tests::git;

fn read(p: &Path) -> Option<String> {
    std::fs::read_to_string(p).ok()
}

fn canon(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap()
}

/// A checkout at `t` whose first commit holds `files`.
fn checkout(t: &Path, files: &[(&str, &str)]) {
    std::fs::create_dir_all(t).unwrap();
    git(t, &["init", "-q", "-b", "main"]);
    for (f, text) in files {
        let p = t.join(f);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    git(t, &["add", "."]);
    git(t, &["commit", "-qm", "init"]);
}

#[test]
fn the_copy_holds_what_git_tracks_or_would_and_not_what_it_ignores() {
    let (top, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = top.path();
    checkout(
        t,
        &[
            (".gitignore", "target\n"),
            ("data.txt", "above\n"),
            ("ws/src/lib.rs", "pub fn f() {}\n"),
            ("gone.txt", "x"),
        ],
    );
    symlink("data.txt", t.join("link.txt")).unwrap();
    std::fs::remove_file(t.join("gone.txt")).unwrap();
    std::fs::write(t.join("ws/src/lib.rs"), "pub fn f() { g() }\n").unwrap();
    std::fs::write(t.join("new.txt"), "untracked\n").unwrap();
    std::fs::create_dir_all(t.join("ws/target")).unwrap();
    std::fs::write(t.join("ws/target/big"), "built").unwrap();
    let to = out.path().join("tree");
    copy(t, &to).unwrap();
    assert_eq!(read(&to.join("data.txt")).as_deref(), Some("above\n"));
    assert_eq!(
        read(&to.join("ws/src/lib.rs")).as_deref(),
        Some("pub fn f() { g() }\n"),
        "as it stands, not as committed"
    );
    assert_eq!(read(&to.join("new.txt")).as_deref(), Some("untracked\n"));
    assert_eq!(
        std::fs::read_link(to.join("link.txt")).unwrap(),
        canon(&to).join("data.txt"),
        "a link into the checkout points at the copy"
    );
    assert!(!to.join("ws/target").exists(), "ignored files stay out");
    assert!(!to.join(".git").exists());
    assert!(!to.join("gone.txt").exists());
}

#[test]
fn a_tracked_directory_replaced_by_a_link_outside_leaves_what_it_points_at_whole() {
    let (top, out, outside) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let t = top.path();
    checkout(t, &[("a/x", "tracked\n")]);
    std::fs::write(outside.path().join("x"), "precious\n").unwrap();
    std::fs::remove_dir_all(t.join("a")).unwrap();
    symlink(outside.path(), t.join("a")).unwrap();
    let to = out.path().join("tree");
    copy(t, &to).unwrap();
    assert_eq!(
        read(&outside.path().join("x")).as_deref(),
        Some("precious\n"),
        "the file beyond the link is never written"
    );
    assert_eq!(
        std::fs::read_link(to.join("a")).unwrap(),
        canon(outside.path())
    );
    drop(Scratch(to));
    assert_eq!(
        read(&outside.path().join("x")).as_deref(),
        Some("precious\n"),
        "removing the copy removes the link, not what it points at"
    );
}

#[test]
fn a_relative_link_outside_or_nowhere_does_not_break_the_copy() {
    let (p, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (t, outside) = (p.path().join("repo"), p.path().join("outside"));
    std::fs::create_dir_all(&t).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("y"), "kept\n").unwrap();
    checkout(&t, &[("b/y", "tracked\n"), ("keep.txt", "k")]);
    std::fs::remove_dir_all(t.join("b")).unwrap();
    symlink("../outside", t.join("b")).unwrap();
    symlink("../nowhere", t.join("c")).unwrap();
    let to = out.path().join("tree");
    copy(&t, &to).unwrap();
    assert_eq!(std::fs::read_link(to.join("b")).unwrap(), canon(&outside));
    assert!(
        std::fs::symlink_metadata(to.join("c")).is_err(),
        "a link to nowhere is left out"
    );
    assert_eq!(read(&outside.join("y")).as_deref(), Some("kept\n"));
    assert_eq!(read(&to.join("keep.txt")).as_deref(), Some("k"));
}

#[test]
fn a_link_into_the_checkout_lets_no_write_in_the_copy_reach_the_checkout() {
    let (top, out, outside) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let t = top.path();
    checkout(t, &[("real_src/lib.rs", "pub fn f() {}\n")]);
    std::fs::create_dir_all(t.join("ws")).unwrap();
    symlink(t.join("real_src"), t.join("ws/src")).unwrap();
    std::fs::write(outside.path().join("ext.rs"), "pub fn e() {}\n").unwrap();
    symlink(outside.path().join("ext.rs"), t.join("ws/ext.rs")).unwrap();
    let to = out.path().join("tree");
    copy(t, &to).unwrap();
    std::fs::write(to.join("ws/src/lib.rs"), "mutated").unwrap();
    std::fs::write(to.join("ws/ext.rs"), "mutated").unwrap();
    assert_eq!(
        read(&t.join("real_src/lib.rs")).as_deref(),
        Some("pub fn f() {}\n")
    );
    assert_eq!(
        read(&outside.path().join("ext.rs")).as_deref(),
        Some("pub fn e() {}\n"),
        "a link to a file outside is copied as a file"
    );
    assert_eq!(
        read(&to.join("real_src/lib.rs")).as_deref(),
        Some("mutated")
    );
}

#[test]
fn a_submodule_listed_as_one_entry_is_copied_whole_but_its_git() {
    let (top, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = top.path();
    git(t, &["init", "-q", "-b", "main"]);
    checkout(&t.join("sub"), &[("src/lib.rs", "pub fn s() {}\n")]);
    git(t, &["add", "sub"]);
    git(t, &["commit", "-qm", "init"]);
    let to = out.path().join("tree");
    copy(t, &to).unwrap();
    assert_eq!(
        read(&to.join("sub/src/lib.rs")).as_deref(),
        Some("pub fn s() {}\n")
    );
    assert!(
        !to.join("sub/.git").exists(),
        "a submodule's own git stays out"
    );
}

#[test]
fn an_untracked_nested_repository_is_listed_by_its_own_git() {
    let (top, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = top.path();
    checkout(t, &[("keep.txt", "k")]);
    let n = t.join("nested");
    checkout(
        &n,
        &[
            (".gitignore", "target\n"),
            ("src/lib.rs", "pub fn n() {}\n"),
        ],
    );
    std::fs::write(n.join("new.rs"), "untracked\n").unwrap();
    std::fs::create_dir_all(n.join("target")).unwrap();
    std::fs::write(n.join("target/big"), "built").unwrap();
    let to = out.path().join("tree");
    copy(t, &to).unwrap();
    assert_eq!(
        read(&to.join("nested/src/lib.rs")).as_deref(),
        Some("pub fn n() {}\n")
    );
    assert_eq!(
        read(&to.join("nested/new.rs")).as_deref(),
        Some("untracked\n")
    );
    assert!(
        !to.join("nested/target").exists(),
        "its ignored files stay out"
    );
    assert!(!to.join("nested/.git").exists());
}

#[test]
fn a_name_that_is_no_utf8_is_copied_as_it_is() {
    let (top, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = top.path();
    git(t, &["init", "-q", "-b", "main"]);
    let name = std::ffi::OsStr::from_bytes(b"caf\xe9.txt");
    std::fs::write(t.join(name), "latin-1\n").unwrap();
    let to = out.path().join("tree");
    copy(t, &to).unwrap();
    assert_eq!(read(&to.join(name)).as_deref(), Some("latin-1\n"));
}

#[test]
fn a_file_is_never_copied_onto_itself_nor_out_of_the_copy() {
    let (root, outside) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (r, o) = (canon(root.path()), canon(outside.path()));
    std::fs::write(r.join("f"), "same").unwrap();
    inside_and_apart(&o.join("g"), &r.join("f2"), &r).unwrap();
    let err = inside_and_apart(&r.join("f"), &r.join("f"), &r).unwrap_err();
    assert!(err.to_string().contains("onto itself"), "{err}");
    symlink(&o, r.join("out")).unwrap();
    let err = inside_and_apart(&r.join("f"), &r.join("out/f"), &r).unwrap_err();
    assert!(err.to_string().contains("outside the copy"), "{err}");
    assert_eq!(read(&r.join("f")).as_deref(), Some("same"));
}

/// A copier from an empty checkout into a copy whose `out` is a link to `outside`.
fn copier_with_a_link_out(root: &Path, outside: &Path) -> Copier {
    let (top, to) = (root.join("top"), root.join("to"));
    std::fs::create_dir_all(&top).unwrap();
    std::fs::create_dir_all(&to).unwrap();
    symlink(outside, to.join("out")).unwrap();
    Copier {
        top: canon(&top),
        to: canon(&to),
    }
}

#[test]
fn the_copy_writes_through_no_link_of_its_own_and_onto_no_entry_that_stands() {
    let (root, outside) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let c = copier_with_a_link_out(root.path(), outside.path());
    std::fs::write(root.path().join("src"), "new").unwrap();
    let src = root.path().join("src");
    assert!(
        c.parents(Path::new("out/x")).is_err(),
        "a link stands where a directory would"
    );
    assert!(c.file(&src, &c.to.join("out/f")).is_err());
    assert!(
        !outside.path().join("f").exists(),
        "nothing is made beyond the link"
    );
    std::fs::write(c.to.join("there"), "kept").unwrap();
    assert!(c.file(&src, &c.to.join("there")).is_err());
    assert_eq!(read(&c.to.join("there")).as_deref(), Some("kept"));
    c.parents(Path::new("d/e/f")).unwrap();
    assert!(c.to.join("d/e").is_dir());
}

#[test]
fn a_listed_file_that_cannot_be_read_is_an_error_not_left_out() {
    use std::os::unix::fs::PermissionsExt;
    let (top, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = top.path();
    checkout(t, &[("d/f", "tracked\n")]);
    let d = t.join("d");
    std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o000)).unwrap();
    let readable = std::fs::symlink_metadata(d.join("f")).is_ok();
    let copied = copy(t, &out.path().join("tree"));
    std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o755)).unwrap();
    if readable {
        #[expect(
            clippy::print_stdout,
            reason = "a skipped case says so in the test's output"
        )]
        {
            println!("skipped: this user reads a directory with no permissions");
        }
        return;
    }
    let err = copied.unwrap_err();
    assert!(err.contains("d/f"), "{err}");
}

#[test]
fn an_unmerged_path_listed_once_per_stage_is_copied_once() {
    let (top, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = top.path();
    checkout(t, &[("f", "base\n")]);
    git(t, &["checkout", "-q", "-b", "other"]);
    std::fs::write(t.join("f"), "theirs\n").unwrap();
    git(t, &["commit", "-qam", "theirs"]);
    git(t, &["checkout", "-q", "main"]);
    std::fs::write(t.join("f"), "ours\n").unwrap();
    git(t, &["commit", "-qam", "ours"]);
    let merged = std::process::Command::new("git")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "merge",
            "-q",
            "other",
        ])
        .current_dir(t)
        .output()
        .unwrap();
    assert!(!merged.status.success(), "the merge leaves f unmerged");
    let to = out.path().join("tree");
    copy(t, &to).unwrap();
    assert!(
        read(&to.join("f")).is_some_and(|f| f.contains("<<<<<<<")),
        "as it stands"
    );
}

#[test]
fn a_tracked_file_a_directory_replaced_is_copied_as_that_directory() {
    let (top, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = top.path();
    checkout(t, &[("g", "was a file\n")]);
    std::fs::remove_file(t.join("g")).unwrap();
    std::fs::create_dir(t.join("g")).unwrap();
    std::fs::write(t.join("g/x"), "now a directory\n").unwrap();
    let to = out.path().join("tree");
    copy(t, &to).unwrap();
    assert_eq!(read(&to.join("g/x")).as_deref(), Some("now a directory\n"));
}

#[test]
fn a_tracked_path_whose_directory_a_file_replaced_is_left_out_not_a_failed_copy() {
    let (top, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = top.path();
    checkout(t, &[("p/x", "tracked\n")]);
    std::fs::remove_dir_all(t.join("p")).unwrap();
    std::fs::write(t.join("p"), "now a file\n").unwrap();
    let to = out.path().join("tree");
    copy(t, &to).unwrap();
    assert_eq!(read(&to.join("p")).as_deref(), Some("now a file\n"));
}

#[test]
fn a_link_to_a_directory_holding_the_checkout_is_left_out() {
    let (top, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = top.path();
    checkout(t, &[("keep.txt", "k")]);
    symlink("..", t.join("up")).unwrap();
    let to = out.path().join("tree");
    copy(t, &to).unwrap();
    assert!(
        std::fs::symlink_metadata(to.join("up")).is_err(),
        "through it the copy would reach the checkout"
    );
    assert_eq!(read(&to.join("keep.txt")).as_deref(), Some("k"));
}

#[test]
fn a_fifo_in_a_file_s_place_is_refused_without_waiting_for_a_writer() {
    let dir = tempfile::tempdir().unwrap();
    let fifo = dir.path().join("f");
    nix::unistd::mkfifo(&fifo, nix::sys::stat::Mode::S_IRWXU).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || drop(tx.send(open_regular(&fifo).map(drop))));
    let opened = rx
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("opening a FIFO waited for a writer");
    let err = opened.unwrap_err();
    assert!(err.to_string().contains("not a regular file"), "{err}");
    std::fs::write(dir.path().join("r"), "x").unwrap();
    open_regular(&dir.path().join("r")).unwrap();
}

#[test]
fn a_checkout_git_cannot_list_is_an_error_not_an_empty_copy() {
    let (top, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let err = copy(top.path(), &out.path().join("tree")).unwrap_err();
    assert!(err.contains("could not list"), "{err}");
}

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

#[test]
fn the_copy_is_a_repository_listing_what_the_checkout_holds_now() {
    let (top, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = top.path();
    checkout(
        t,
        &[(".gitignore", "*.log\n"), ("src/lib.rs", "pub fn f() {}\n")],
    );
    // Tracked though an ignore rule matches it.
    std::fs::write(t.join("kept.log"), "tracked\n").unwrap();
    git(t, &["add", "-f", "kept.log"]);
    git(t, &["commit", "-qm", "kept"]);
    std::fs::write(t.join("src/lib.rs"), "pub fn f() { g() }\n").unwrap();
    std::fs::write(t.join("new.txt"), "untracked\n").unwrap();
    let to = out.path().join("tree");
    copy(t, &to).unwrap();
    as_repo(&to).unwrap();
    let listed = git_out(&to, &["ls-files"]);
    let mut listed: Vec<&str> = listed.lines().collect();
    listed.sort_unstable();
    assert_eq!(listed, [".gitignore", "kept.log", "new.txt", "src/lib.rs"]);
    assert_eq!(
        git_out(&to, &["show", "HEAD:src/lib.rs"]),
        "pub fn f() { g() }\n",
        "the uncommitted edit is in its one commit"
    );
    assert_eq!(
        git_out(&to, &["status", "--porcelain"]),
        "",
        "nothing left out"
    );
    assert!(
        git_out(t, &["status", "--porcelain"]).contains("new.txt"),
        "the checkout's own repository is untouched"
    );
}

#[test]
fn the_copy_s_git_drops_the_repository_a_hook_s_variables_name() {
    let cmd = git_in(Path::new("/copy"), &["init", "-q"]);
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
fn a_copy_git_cannot_make_a_repository_of_is_an_error_with_git_s_word() {
    let out = tempfile::tempdir().unwrap();
    let err = as_repo(&out.path().join("missing")).unwrap_err();
    assert!(err.starts_with("git init:"), "{err}");
}

#[test]
fn the_toolchain_file_nearest_the_workspace_is_carried_beside_the_copy() {
    let out = tempfile::tempdir().unwrap();
    let tree = out.path().join("tree");
    std::fs::create_dir_all(tree.join("ws/inner")).unwrap();
    carry_toolchain(&tree, "ws/inner", out.path()).unwrap();
    assert!(
        !out.path().join("rust-toolchain.toml").exists(),
        "none to carry"
    );
    std::fs::write(tree.join("rust-toolchain.toml"), "top").unwrap();
    carry_toolchain(&tree, "ws/inner", out.path()).unwrap();
    assert_eq!(
        read(&out.path().join("rust-toolchain.toml")).as_deref(),
        Some("top")
    );
    std::fs::write(tree.join("ws/rust-toolchain"), "nearer").unwrap();
    carry_toolchain(&tree, "ws/inner", out.path()).unwrap();
    assert_eq!(
        read(&out.path().join("rust-toolchain")).as_deref(),
        Some("nearer")
    );
    let beside = tempfile::tempdir().unwrap();
    std::fs::write(out.path().join("rust-toolchain.toml"), "above").unwrap();
    std::fs::remove_file(tree.join("rust-toolchain.toml")).unwrap();
    std::fs::remove_file(tree.join("ws/rust-toolchain")).unwrap();
    std::fs::remove_file(out.path().join("rust-toolchain")).unwrap();
    carry_toolchain(&tree, "ws/inner", beside.path()).unwrap();
    assert_eq!(
        read(&beside.path().join("rust-toolchain.toml")).as_deref(),
        Some("above"),
        "one above the checkout's top, which rustup reads from the checkout too"
    );
}

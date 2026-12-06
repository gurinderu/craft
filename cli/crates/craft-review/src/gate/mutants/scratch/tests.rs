//! The copies' directory: named for their maker, removed by the next worker once that maker is
//! gone, and by their own worker as it unwinds (realm @nick/craft, node #653).
#![cfg(unix)]

use std::os::unix::fs::{PermissionsExt, symlink};

use super::{Scratch, make, make_named, path, root, root_in, sweep, unswept_note};

/// The identity of a process that ran and is gone, and its id.
fn gone_maker() -> (u32, String) {
    let mut child = std::process::Command::new("sleep")
        .arg("30")
        .spawn()
        .unwrap();
    let pid = child.id();
    let who = craft_store::process_identity::query(pid).unwrap().unwrap();
    child.kill().unwrap();
    child.wait().unwrap();
    (pid, who)
}

#[test]
fn a_copy_whose_maker_is_gone_is_swept_and_a_live_or_unknown_one_is_kept() {
    let root = tempfile::tempdir().unwrap();
    let r = root.path();
    let (pid, who) = gone_maker();
    let dead = r.join(format!("craft-mutants-{pid}-{who}-0"));
    let live = path(r);
    // This process's id with an identity it does not have: an earlier process's.
    let own = craft_store::process_identity::query(std::process::id())
        .unwrap()
        .unwrap();
    let (boot, _) = own.rsplit_once('_').unwrap();
    let earlier = format!("{boot}_ffffffffffffffff");
    let reused = r.join(format!("craft-mutants-{}-{earlier}-0", std::process::id()));
    let unknown = r.join(format!("craft-mutants-{pid}-unknown-0"));
    let other = r.join("someone-else");
    for d in [&dead, &live, &reused, &unknown, &other] {
        std::fs::create_dir_all(d.join("cli/target")).unwrap();
    }
    // Private as a worker makes it: its maker's mode does not keep the sweep out.
    std::fs::set_permissions(&dead, std::fs::Permissions::from_mode(0o700)).unwrap();
    sweep(r);
    assert!(!dead.exists(), "its maker is gone");
    assert!(!reused.exists(), "another process took its maker's id");
    assert!(live.exists(), "its maker is this process");
    assert!(unknown.exists(), "no one can tell its maker is gone");
    assert!(other.exists(), "not a copy");
}

#[test]
fn a_copy_is_named_for_this_process_and_each_name_is_new() {
    let root = tempfile::tempdir().unwrap();
    let (a, b) = (path(root.path()), path(root.path()));
    assert_ne!(a, b);
    let name = a.file_name().unwrap().to_str().unwrap().to_owned();
    let who = craft_store::process_identity::query(std::process::id())
        .unwrap()
        .unwrap();
    assert!(
        name.starts_with(&format!("craft-mutants-{}-{who}-", std::process::id())),
        "{name}"
    );
}

#[test]
fn the_copy_is_removed_even_when_the_worker_panics() {
    let out = tempfile::tempdir().unwrap();
    let to = out.path().join("tree");
    std::fs::create_dir_all(to.join("a")).unwrap();
    let held = to.clone();
    let caught = std::panic::catch_unwind(move || {
        let _scratch = Scratch(held);
        panic!("the worker broke");
    });
    assert!(caught.is_err());
    assert!(!to.exists());
}

fn mode(p: &std::path::Path) -> u32 {
    std::fs::symlink_metadata(p).unwrap().permissions().mode() & 0o7777
}

#[test]
fn the_copy_s_directory_is_private_to_its_user_whatever_the_umask() {
    use nix::sys::stat::{Mode, umask};
    let home = tempfile::tempdir().unwrap();
    let root = root_in(home.path());
    assert_eq!(root, home.path().join(".craft/scratch/mutants"));
    let was = umask(Mode::empty());
    let made = make(&root);
    umask(was);
    let made = made.unwrap();
    assert_eq!(
        mode(&made.0),
        0o700,
        "no other user may list or read the copy"
    );
    for d in [".craft", ".craft/scratch", ".craft/scratch/mutants"] {
        assert_eq!(mode(&home.path().join(d)), 0o700, "{d}");
    }
    let name = made.0.file_name().unwrap().to_str().unwrap().to_owned();
    assert!(name.starts_with("craft-mutants-"), "{name}");
}

#[test]
fn a_name_where_anything_stands_is_never_taken_over_nor_removed() {
    let root = tempfile::tempdir().unwrap();
    let r = root.path();
    let (open, link, free) = (r.join("open"), r.join("link"), r.join("free"));
    std::fs::create_dir(&open).unwrap();
    std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o777)).unwrap();
    std::fs::write(open.join("theirs"), "kept").unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    symlink(elsewhere.path(), &link).unwrap();
    let made = make_named([open.clone(), link.clone(), free.clone()].into_iter()).unwrap();
    assert_eq!(made.0, free);
    drop(made);
    assert!(!free.exists(), "its own is removed");
    assert_eq!(
        mode(&open),
        0o777,
        "another's directory is not made private"
    );
    assert!(open.join("theirs").exists(), "nor emptied");
    assert!(std::fs::symlink_metadata(&link).unwrap().is_symlink());
    let err = make_named([open.clone(), link].into_iter()).err().unwrap();
    assert_eq!(err.kind(), std::io::ErrorKind::AlreadyExists, "{err}");
    assert!(
        open.join("theirs").exists(),
        "a refused name is left as it is"
    );
    let err = make_named([r.join("missing/x")].into_iter()).err().unwrap();
    assert_eq!(
        err.kind(),
        std::io::ErrorKind::NotFound,
        "only a taken name is passed over: {err}"
    );
}

#[test]
fn the_sweep_removes_a_planted_link_and_never_what_it_points_at() {
    let (root, elsewhere) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (r, e) = (root.path(), elsewhere.path());
    let (pid, who) = gone_maker();
    std::fs::create_dir(e.join("dir")).unwrap();
    std::fs::write(e.join("dir/kept"), "precious").unwrap();
    std::fs::write(e.join("file"), "precious").unwrap();
    let (to_dir, to_file) = (
        r.join(format!("craft-mutants-{pid}-{who}-0")),
        r.join(format!("craft-mutants-{pid}-{who}-1")),
    );
    symlink(e.join("dir"), &to_dir).unwrap();
    symlink(e.join("file"), &to_file).unwrap();
    sweep(r);
    assert!(
        std::fs::symlink_metadata(&to_dir).is_err(),
        "the link is removed"
    );
    assert!(
        std::fs::symlink_metadata(&to_file).is_err(),
        "the link is removed"
    );
    assert_eq!(read(&e.join("dir/kept")).as_deref(), Some("precious"));
    assert_eq!(read(&e.join("file")).as_deref(), Some("precious"));
}

#[test]
fn a_copy_named_for_no_identity_is_one_no_sweep_removes_and_is_said_so() {
    let root = tempfile::tempdir().unwrap();
    let known = make(root.path()).unwrap();
    assert!(!known.unswept());
    super::NO_IDENTITY.with(|n| n.set(true));
    let unknown = make(root.path());
    super::NO_IDENTITY.with(|n| n.set(false));
    let unknown = unknown.unwrap();
    assert!(unknown.unswept(), "{}", unknown.0.display());
    let note = unswept_note(&unknown.0);
    assert!(note.contains(&unknown.0.display().to_string()), "{note}");
}

fn read(p: &std::path::Path) -> Option<String> {
    std::fs::read_to_string(p).ok()
}

#[test]
fn the_copies_are_made_under_the_user_s_own_craft_directory() {
    let home = craft_store::read::home().expect("this host names a home");
    assert_eq!(root(), Some(home.join(".craft/scratch/mutants")));
}

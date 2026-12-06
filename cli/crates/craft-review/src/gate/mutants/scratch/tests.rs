//! The copies' directory: named for their maker, removed by the next worker once that maker is
//! gone from this host and namespace, left and named otherwise, and removed by their own worker as
//! it unwinds (realm @nick/craft, node #653).
#![cfg(unix)]

use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use super::{Scratch, home_root, make, make_named, others_note, path, ready, remains_note, sweep};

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

/// This process's PID namespace, as a copy's name records it.
fn own_ns() -> String {
    let link = std::fs::read_link("/proc/self/ns/pid").unwrap();
    let link = link.to_str().unwrap();
    let ino = link.strip_prefix("pid:[").and_then(|l| l.strip_suffix(']'));
    ino.unwrap().to_owned()
}

fn copy(root: &Path, pid: u32, who: &str, ns: &str) -> PathBuf {
    root.join(format!("craft-mutants-{pid}-{who}-{ns}-0"))
}

fn read(p: &Path) -> Option<String> {
    std::fs::read_to_string(p).ok()
}

/// A temporary directory only its user may write, whatever the umask.
fn private_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    dir
}

fn mode(p: &Path) -> u32 {
    std::fs::symlink_metadata(p).unwrap().permissions().mode() & 0o7777
}

#[test]
fn a_copy_whose_maker_is_gone_from_here_is_swept_and_any_other_kept() {
    let root = tempfile::tempdir().unwrap();
    let r = root.path();
    let (pid, who) = gone_maker();
    let ns = own_ns();
    let (boot, _) = who.rsplit_once('_').unwrap();
    let dead = copy(r, pid, &who, &ns);
    let live = path(r);
    // This process's id with an identity it does not have: an earlier process's.
    let reused = copy(
        r,
        std::process::id(),
        &format!("{boot}_ffffffffffffffff"),
        &ns,
    );
    let unknown = copy(r, pid, "unknown", &ns);
    let no_ns = copy(r, pid, &who, "unknown");
    let other_ns = copy(r, pid, &who, &format!("{ns}9"));
    let other_boot = copy(
        r,
        pid,
        "v1_00000000000000000000000000000000_0000000000000001",
        &ns,
    );
    let other = r.join("someone-else");
    let all = [
        &dead,
        &live,
        &reused,
        &unknown,
        &no_ns,
        &other_ns,
        &other_boot,
        &other,
    ];
    for d in all {
        std::fs::create_dir_all(d.join("cli/target")).unwrap();
    }
    // Private as a worker makes it: its maker's mode does not keep the sweep out.
    std::fs::set_permissions(&dead, std::fs::Permissions::from_mode(0o700)).unwrap();
    let left = sweep(r).unjudged;
    assert!(!dead.exists(), "its maker is gone");
    assert!(!reused.exists(), "another process took its maker's id");
    assert!(live.exists(), "its maker is this process");
    for kept in [&unknown, &no_ns, &other_ns, &other_boot, &other] {
        assert!(kept.exists(), "{}", kept.display());
    }
    let mut unjudged = vec![other_boot, no_ns, other_ns, unknown];
    unjudged.sort();
    assert_eq!(left, unjudged, "every copy left unjudged is returned");
}

#[test]
fn a_copy_is_named_for_this_process_its_namespace_and_each_name_is_new() {
    let root = tempfile::tempdir().unwrap();
    let (a, b) = (path(root.path()), path(root.path()));
    assert_ne!(a, b);
    let name = a.file_name().unwrap().to_str().unwrap().to_owned();
    let who = craft_store::process_identity::query(std::process::id())
        .unwrap()
        .unwrap();
    let start = format!("craft-mutants-{}-{who}-{}-", std::process::id(), own_ns());
    assert!(name.starts_with(&start), "{name}");
    assert!(!super::unjudgeable(&a));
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

#[test]
fn the_copy_s_directory_is_private_to_its_user_whatever_the_umask() {
    use nix::sys::stat::{Mode, umask};
    let home = private_dir();
    let root = home_root(home.path());
    assert_eq!(root, home.path().join(".craft/scratch/mutants"));
    let was = umask(Mode::empty());
    let made = ready(&root)
        .map_err(std::io::Error::other)
        .and_then(|()| make(&root, |_| Ok(())));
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
}

#[test]
fn a_way_to_the_copies_another_could_write_or_replace_is_refused_and_left_as_it_is() {
    let home = private_dir();
    let root = home_root(home.path());
    let craft = home.path().join(".craft");
    std::fs::create_dir_all(&root).unwrap();
    for d in [&craft, &craft.join("scratch"), &root] {
        std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    ready(&root).expect("a way the user alone may write");
    for (mode_of, says) in [
        (0o775, "chmod g-w"),
        (0o757, "chmod o-w"),
        (0o777, "chmod go-w"),
    ] {
        std::fs::set_permissions(&craft, std::fs::Permissions::from_mode(mode_of)).unwrap();
        let err = ready(&root).unwrap_err();
        assert!(
            err.contains(&format!("{says} {}", craft.display())),
            "`.craft` open to others is refused with its fix: {err}"
        );
        assert_eq!(mode(&craft), mode_of, "another's way is not changed");
    }
    std::fs::set_permissions(&craft, std::fs::Permissions::from_mode(0o700)).unwrap();
    let scratch = craft.join("scratch");
    std::fs::set_permissions(&scratch, std::fs::Permissions::from_mode(0o775)).unwrap();
    let err = ready(&root).unwrap_err();
    assert!(err.contains(&scratch.display().to_string()), "{err}");
    std::fs::set_permissions(&scratch, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::fs::remove_dir(&root).unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    symlink(elsewhere.path(), &root).unwrap();
    let err = ready(&root).unwrap_err();
    assert!(err.contains("is a link"), "{err}");
}

#[test]
fn a_directory_above_the_copies_is_checked_however_far_up_and_through_a_link() {
    let top = private_dir();
    let open = top.path().join("open");
    let root = open.join("deep/er/root");
    std::os::unix::fs::DirBuilderExt::mode(std::fs::DirBuilder::new().recursive(true), 0o700)
        .create(&root)
        .unwrap();
    std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o775)).unwrap();
    let err = ready(&root).unwrap_err();
    assert!(
        err.contains(&format!("chmod g-w {}", open.display())),
        "{err}"
    );
    // The same way reached through a link the user's own directory holds.
    let via = top.path().join("via");
    symlink(open.join("deep"), &via).unwrap();
    let err = ready(&via.join("er/root")).unwrap_err();
    assert!(err.contains(&open.display().to_string()), "{err}");
}

#[test]
fn a_directory_judged_by_its_owner_and_mode() {
    use super::judge_dir;
    let me = 1000;
    assert_eq!(judge_dir(true, me, 0o40700, me), None);
    assert_eq!(judge_dir(true, 0, 0o40755, me), None, "root's own");
    assert_eq!(judge_dir(true, 0, 0o41777, me), None, "sticky, open to all");
    let other = judge_dir(true, 1234, 0o40700, me).unwrap();
    assert!(other.contains("another user (uid 1234)"), "{other}");
    assert!(
        judge_dir(false, me, 0o100_600, me)
            .unwrap()
            .contains("no directory")
    );
    assert!(
        judge_dir(true, me, 0o40770, me)
            .unwrap()
            .contains("by its group (")
    );
    assert!(
        judge_dir(true, me, 0o40702, me)
            .unwrap()
            .contains("by others (")
    );
    assert!(
        judge_dir(true, me, 0o40722, me)
            .unwrap()
            .contains("by its group and others (")
    );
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
    let names = [open.clone(), link.clone(), free.clone()];
    let made = make_named(names.into_iter(), |_| Ok(())).unwrap();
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
    let err = make_named([open.clone(), link].into_iter(), |_| Ok(()))
        .err()
        .unwrap();
    assert_eq!(err.kind(), std::io::ErrorKind::AlreadyExists, "{err}");
    assert!(
        open.join("theirs").exists(),
        "a refused name is left as it is"
    );
    let err = make_named([r.join("missing/x")].into_iter(), |_| Ok(()))
        .err()
        .unwrap();
    assert_eq!(
        err.kind(),
        std::io::ErrorKind::NotFound,
        "only a taken name is passed over: {err}"
    );
}

#[test]
fn each_name_is_told_before_it_is_made_and_one_not_told_is_not_made() {
    let root = tempfile::tempdir().unwrap();
    let r = root.path();
    let mut told = Vec::new();
    let made = make_named([r.join("a")].into_iter(), |at| {
        told.push((at.to_owned(), at.exists()));
        Ok(())
    })
    .unwrap();
    assert_eq!(told, vec![(r.join("a"), false)], "told before the mkdir");
    drop(made);
    let err = make_named([r.join("b")].into_iter(), |_| {
        Err(std::io::Error::other("could not record"))
    })
    .err()
    .unwrap();
    assert!(err.to_string().contains("could not record"), "{err}");
    assert!(!r.join("b").exists(), "nothing made that was not recorded");
}

#[test]
fn the_sweep_removes_a_planted_link_and_never_what_it_points_at() {
    let (root, elsewhere) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (r, e) = (root.path(), elsewhere.path());
    let (pid, who) = gone_maker();
    std::fs::create_dir(e.join("dir")).unwrap();
    std::fs::write(e.join("dir/kept"), "precious").unwrap();
    std::fs::write(e.join("file"), "precious").unwrap();
    let ns = own_ns();
    let to_dir = copy(r, pid, &who, &ns);
    let to_file = r.join(format!("craft-mutants-{pid}-{who}-{ns}-1"));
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
fn a_copy_that_stays_is_named_with_who_removes_it() {
    let root = tempfile::tempdir().unwrap();
    let known = path(root.path());
    super::NO_IDENTITY.with(|n| n.set(true));
    let unknown = path(root.path());
    super::NO_IDENTITY.with(|n| n.set(false));
    assert!(super::unjudgeable(&unknown), "{}", unknown.display());
    let note = remains_note(&unknown, Some("Permission denied"));
    assert!(
        note.contains(&unknown.display().to_string())
            && note.contains("Permission denied")
            && note.contains("by hand"),
        "{note}"
    );
    let note = remains_note(&known, None);
    assert!(
        note.contains("a later worker") && !note.contains("could not be removed"),
        "{note}"
    );
}

#[test]
fn the_copies_left_are_named_five_at_most() {
    let root = Path::new("/r");
    let left: Vec<PathBuf> = (0..7).map(|i| root.join(format!("c{i}"))).collect();
    let note = others_note(root, &left);
    assert!(
        note.starts_with("7 copies") && note.contains("/r/c4") && !note.contains("/r/c5"),
        "{note}"
    );
    assert!(note.ends_with(" and 2 more"), "{note}");
    let note = others_note(root, &left[..5]);
    assert!(
        note.ends_with("/r/c4"),
        "five are all named, none more: {note}"
    );
}

#[test]
fn a_copy_whose_maker_is_gone_that_cannot_be_removed_is_named_with_why() {
    let root = tempfile::tempdir().unwrap();
    let r = root.path();
    let (pid, who) = gone_maker();
    let dead = copy(r, pid, &who, &own_ns());
    let locked = dead.join("locked");
    std::fs::create_dir_all(&locked).unwrap();
    std::fs::write(locked.join("f"), "x").unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o500)).unwrap();
    let swept = sweep(r);
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o700)).unwrap();
    if !dead.exists() {
        #[expect(
            clippy::print_stdout,
            reason = "a skipped case says so in the test's output"
        )]
        {
            println!("skipped: this user removes what no one may write");
        }
        return;
    }
    assert_eq!(swept.failed.len(), 1, "{swept:?}");
    assert_eq!(swept.failed[0].0, dead);
    let notes = swept.notes(r).join("\n");
    assert!(
        notes.contains(&dead.display().to_string()) && notes.contains("could not be removed"),
        "{notes}"
    );
}

#[test]
fn a_copy_whose_maker_cannot_be_looked_up_is_left_as_it_stands() {
    let root = tempfile::tempdir().unwrap();
    let r = root.path();
    let who = craft_store::process_identity::query(std::process::id())
        .unwrap()
        .unwrap();
    // Process id 0 is one the store refuses to look up.
    let unlooked = copy(r, 0, &who, &own_ns());
    std::fs::create_dir_all(&unlooked).unwrap();
    let swept = sweep(r);
    assert!(unlooked.exists());
    assert!(
        swept.unjudged.is_empty() && swept.failed.is_empty(),
        "{swept:?}"
    );
}

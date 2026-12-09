//! A copy removed whole, its read-only directories opened by descriptor and nothing outside it
//! touched (realm @nick/craft, node #653); and what the report says of one that stays.
#![cfg(unix)]

use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use super::super::tests::{copy, gone_maker, mode, own_ns, private_dir, read};
use super::super::{Scratch, sweep};
use super::{NO_BY_NAME, WALK_OFF, open};

pub(super) fn set_mode(p: &Path, m: u32) {
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).unwrap();
}

/// Whether this test runs as root, who removes what no one may write: a removal test then tests
/// nothing, and says it was skipped.
pub(super) fn as_root() -> bool {
    let root = nix::unistd::geteuid().is_root();
    if root {
        drop(std::io::Write::write_all(
            &mut std::io::stderr(),
            b"skipped: root removes what no one may write, so no read-only directory was tested\n",
        ));
    }
    root
}

/// A copy at `at` whose directory no one may write — a test of the reviewed code left it so —
/// holds a link to `away`, a read-only directory under `outside`; with `sealed`, one its owner may
/// not even list below it.
fn locked_copy(outside: &Path, at: &Path, sealed: bool) -> PathBuf {
    let away = outside.join("away");
    std::fs::create_dir(&away).unwrap();
    std::fs::write(away.join("kept"), "x").unwrap();
    set_mode(&away, 0o500);
    let locked = at.join("tree/target/private-tmp/locked");
    std::fs::create_dir_all(&locked).unwrap();
    std::fs::write(locked.join("f"), "x").unwrap();
    symlink(&away, locked.join("out")).unwrap();
    if sealed {
        std::fs::create_dir(locked.join("sealed")).unwrap();
        std::fs::write(locked.join("sealed/g"), "x").unwrap();
        set_mode(&locked.join("sealed"), 0o000);
    }
    set_mode(&locked, 0o500);
    away
}

/// Every real directory at and below `at` made its owner's again, so a test that fails leaves no
/// directory its temporary directory cannot remove: the test's own walk, by path, in a directory
/// nothing else uses.
pub(super) fn unlock(at: &Path) {
    let Ok(meta) = std::fs::symlink_metadata(at) else {
        return;
    };
    if !meta.file_type().is_dir() {
        return;
    }
    drop(std::fs::set_permissions(
        at,
        std::fs::Permissions::from_mode(meta.permissions().mode() | 0o700),
    ));
    for entry in std::fs::read_dir(at).into_iter().flatten().flatten() {
        unlock(&entry.path());
    }
}

/// `away` as [`locked_copy`] made it, then opened again for the temporary directory's removal.
fn left_alone(away: &Path) {
    assert_eq!(mode(away), 0o500, "a link's target is never made writable");
    assert_eq!(read(&away.join("kept")).as_deref(), Some("x"));
    set_mode(away, 0o700);
}

#[test]
fn a_copy_holding_a_read_only_directory_is_removed_and_what_a_link_in_it_points_at_left_alone() {
    if as_root() {
        return;
    }
    let (root, outside) = (private_dir(), private_dir());
    let at = root.path().join("copy");
    let away = locked_copy(outside.path(), &at, true);
    let removed = Scratch(at.clone()).remove();
    let gone = std::fs::symlink_metadata(&at).is_err();
    unlock(&at);
    left_alone(&away);
    removed.unwrap();
    assert!(gone, "the copy is removed");
    // As a worker unwinding drops it.
    let (at, other) = (root.path().join("dropped"), private_dir());
    let away = locked_copy(other.path(), &at, true);
    drop(Scratch(at.clone()));
    let gone = std::fs::symlink_metadata(&at).is_err();
    unlock(&at);
    left_alone(&away);
    assert!(gone, "the copy is removed as it is dropped");
}

/// Where the C library cannot change a mode by name without following a link, a directory its
/// owner may list is still opened, by its own descriptor.
#[test]
fn a_copy_is_removed_where_a_mode_cannot_be_changed_by_name() {
    if as_root() {
        return;
    }
    let (root, outside) = (private_dir(), private_dir());
    let at = root.path().join("copy");
    let away = locked_copy(outside.path(), &at, false);
    NO_BY_NAME.with(|n| n.set(true));
    let removed = Scratch(at.clone()).remove();
    NO_BY_NAME.with(|n| n.set(false));
    let gone = std::fs::symlink_metadata(&at).is_err();
    unlock(&at);
    left_alone(&away);
    removed.unwrap();
    assert!(gone);
}

#[test]
fn a_copy_that_is_a_link_is_removed_as_a_link_and_its_target_left_alone() {
    let (root, outside) = (private_dir(), private_dir());
    let away = outside.path().join("away");
    std::fs::create_dir(&away).unwrap();
    std::fs::write(away.join("kept"), "x").unwrap();
    set_mode(&away, 0o500);
    let at = root.path().join("copy");
    symlink(&away, &at).unwrap();
    let removed = Scratch(at.clone()).remove();
    let gone = std::fs::symlink_metadata(&at).is_err();
    unlock(&at);
    left_alone(&away);
    removed.unwrap();
    assert!(gone);
}

#[test]
fn opening_a_link_changes_nothing_it_points_at() {
    let (root, outside) = (private_dir(), private_dir());
    let away = outside.path().join("away");
    std::fs::create_dir(&away).unwrap();
    set_mode(&away, 0o500);
    let at = root.path().join("copy");
    symlink(&away, &at).unwrap();
    open(&at);
    let kept = mode(&away);
    set_mode(&away, 0o700);
    assert_eq!(kept, 0o500);
}

#[test]
fn the_sweep_removes_a_gone_worker_s_copy_holding_a_read_only_directory() {
    if as_root() {
        return;
    }
    let (root, outside) = (private_dir(), private_dir());
    let (pid, who) = gone_maker();
    let dead = copy(root.path(), pid, &who, &own_ns());
    let away = locked_copy(outside.path(), &dead, true);
    let swept = sweep(root.path());
    let gone = std::fs::symlink_metadata(&dead).is_err();
    unlock(&dead);
    left_alone(&away);
    assert!(swept.failed.is_empty(), "{swept:?}");
    assert!(gone, "the copy is swept");
}

/// A gone worker's copy the walk does not open stays, and the sweep's note names it with the
/// error the removal itself gave.
#[test]
fn a_copy_whose_maker_is_gone_that_cannot_be_removed_is_named_with_why() {
    if as_root() {
        return;
    }
    let (root, outside) = (private_dir(), private_dir());
    let r = root.path();
    let (pid, who) = gone_maker();
    let dead = copy(r, pid, &who, &own_ns());
    let away = locked_copy(outside.path(), &dead, false);
    WALK_OFF.with(|w| w.set(true));
    let swept = sweep(r);
    WALK_OFF.with(|w| w.set(false));
    let stayed = dead.exists();
    unlock(&dead);
    left_alone(&away);
    assert!(stayed);
    assert_eq!(swept.failed.len(), 1, "{swept:?}");
    assert_eq!(swept.failed[0].0, dead);
    let notes = swept.notes(r).join("\n");
    assert!(
        notes.contains(&dead.display().to_string())
            && notes.contains("could not be removed")
            && notes.contains("Permission denied"),
        "{notes}"
    );
}

mod swaps;

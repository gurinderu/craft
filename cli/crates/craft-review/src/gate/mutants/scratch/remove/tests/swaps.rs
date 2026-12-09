//! A directory or a parent swapped for a link while the walk runs, as a process still running in
//! a killed worker's copy could swap it, is neither changed nor entered (realm @nick/craft, node
//! #653).

use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use super::super::super::tests::{mode, private_dir};
use super::super::{BETWEEN, OPENING, open};
use super::{as_root, set_mode, unlock};

/// `dir`, when it is the copy's `sub`, swapped for a link to `away` beside the copy, as a process
/// still running in the copy could swap it while the walk runs; `sub` itself kept in the copy.
fn swap_sub(dir: &Path) {
    if dir.file_name().is_some_and(|n| n == "sub") {
        let copy = dir.parent().unwrap();
        std::fs::rename(dir, copy.join("moved")).unwrap();
        symlink(copy.parent().unwrap().join("away"), dir).unwrap();
    }
}

/// A copy under `root` holding `sub` of `mode`, and `away` beside it of 0o500 holding `inner` of
/// 0o500.
fn swappable(root: &Path, sub_mode: u32) -> (PathBuf, PathBuf) {
    let away = root.join("away");
    std::fs::create_dir_all(away.join("inner")).unwrap();
    set_mode(&away.join("inner"), 0o500);
    set_mode(&away, 0o500);
    let at = root.join("copy");
    std::fs::create_dir_all(at.join("sub/below")).unwrap();
    set_mode(&at.join("sub"), sub_mode);
    (at, away)
}

/// The modes of `away` and its `inner`, then both opened again for the temporary directory's
/// removal; and whether the swap was made.
fn after_swap(at: &Path, away: &Path) -> ((u32, u32), bool) {
    let kept = (mode(away), mode(&away.join("inner")));
    unlock(at);
    unlock(away);
    (kept, at.join("moved").exists())
}

#[test]
fn a_directory_swapped_for_a_link_before_its_mode_is_changed_is_not_followed() {
    if as_root() {
        return;
    }
    // Listable and not: the one opened by its own descriptor, the other changed by name first.
    for sub_mode in [0o500, 0o000] {
        let root = private_dir();
        let (at, away) = swappable(root.path(), sub_mode);
        BETWEEN.with(|b| b.set(Some(swap_sub)));
        open(&at);
        BETWEEN.with(|b| b.set(None));
        let (kept, swapped) = after_swap(&at, &away);
        assert!(swapped, "{sub_mode:o}: the swap was made");
        assert_eq!(kept, (0o500, 0o500), "{sub_mode:o}: the link was followed");
    }
}

#[test]
fn a_directory_swapped_for_a_link_once_its_mode_is_changed_is_not_entered() {
    if as_root() {
        return;
    }
    let root = private_dir();
    // Not listable: its mode is changed by name, then it is opened.
    let (at, away) = swappable(root.path(), 0o000);
    OPENING.with(|b| b.set(Some(swap_sub)));
    open(&at);
    OPENING.with(|b| b.set(None));
    let (kept, swapped) = after_swap(&at, &away);
    assert!(swapped, "the swap was made");
    assert_eq!(kept, (0o500, 0o500), "the link's target was entered");
}

/// `dir`, when it is `sub/below`, has `sub` swapped for a link to `away`, whose `below` no one may
/// write: a walk by path would change that one, a walk by its parent's descriptor the copy's own.
fn swap_parent(dir: &Path) {
    if dir.ends_with("sub/below") {
        let sub = dir.parent().unwrap();
        let copy = sub.parent().unwrap();
        std::fs::rename(sub, copy.join("moved")).unwrap();
        symlink(copy.parent().unwrap().join("away"), sub).unwrap();
    }
}

#[test]
fn a_parent_swapped_for_a_link_while_its_entries_are_opened_is_not_followed() {
    if as_root() {
        return;
    }
    // Listable and not: opened by its own descriptor, or changed by name first.
    for below in [0o500, 0o000] {
        let root = private_dir();
        let away = root.path().join("away");
        std::fs::create_dir_all(away.join("below")).unwrap();
        set_mode(&away.join("below"), below);
        let at = root.path().join("copy");
        std::fs::create_dir_all(at.join("sub/below")).unwrap();
        set_mode(&at.join("sub/below"), below);
        BETWEEN.with(|b| b.set(Some(swap_parent)));
        open(&at);
        BETWEEN.with(|b| b.set(None));
        let (theirs, ours) = (mode(&away.join("below")), mode(&at.join("moved/below")));
        unlock(&at);
        unlock(&away);
        assert_eq!(
            theirs, below,
            "{below:o}: the walk went through the swapped parent"
        );
        assert_eq!(
            ours, 0o700,
            "{below:o}: the copy's own directory was opened"
        );
    }
}

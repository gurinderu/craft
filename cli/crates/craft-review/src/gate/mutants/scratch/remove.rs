//! A copy removed whole (realm @nick/craft, node #653): a test of the reviewed code may leave a
//! directory no one may write — craft's own leave some under `target/private-tmp` —, which
//! `remove_dir_all` cannot empty, so a copy holding one would stay under the copies' root for
//! good. Once a removal fails, each real directory of the copy is made writable and searchable by
//! its owner and the removal is tried again. A directory is known as one by `symlink_metadata`
//! and found only by reading the copy's own directories, so no link is followed and nothing
//! outside the copy is changed; a copy that is itself a link is removed as a link. Nothing runs in
//! the copy by then, and no other account may write its way ([`super::ready`]), so no entry turns
//! into a link between its look and its change. What still fails is returned, for the report to
//! name.

use std::path::Path;

#[cfg(test)]
thread_local! {
    /// Makes this thread's removals fail, as a copy holding what its user may not remove does.
    pub(in super::super) static FAILS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Removes the copy at `copy`; `Err` why it could not be.
pub(super) fn remove(copy: &Path) -> std::io::Result<()> {
    #[cfg(test)]
    if FAILS.with(std::cell::Cell::get) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "its removal is refused under test",
        ));
    }
    match std::fs::remove_dir_all(copy) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(e),
        Err(_) => {
            open(copy);
            std::fs::remove_dir_all(copy)
        }
    }
}

/// Makes `dir`, when it is a real directory, and every real directory below it, writable and
/// searchable by its owner; what cannot be changed is left for the removal to name.
#[cfg(unix)]
fn open(dir: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let Ok(meta) = std::fs::symlink_metadata(dir) else {
        return;
    };
    if !meta.file_type().is_dir() {
        return;
    }
    let mode = meta.permissions().mode();
    if mode & 0o700 != 0o700 {
        drop(std::fs::set_permissions(
            dir,
            std::fs::Permissions::from_mode(mode | 0o700),
        ));
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        // The entry's own type: a link to a directory is not one.
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            open(&entry.path());
        }
    }
}

/// The mutants run only on Unix hosts ([`super::super::launch`]).
#[cfg(not(unix))]
fn open(_dir: &Path) {}

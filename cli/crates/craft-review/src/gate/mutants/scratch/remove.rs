//! A copy removed whole (realm @nick/craft, node #653): a test of the reviewed code may leave a
//! directory no one may write — craft's own leave some under `target/private-tmp` —, which
//! `remove_dir_all` cannot empty, so a copy holding one would stay under the copies' root for
//! good. Once a removal fails, each real directory of the copy is made readable, writable and
//! searchable by its owner and the removal is tried again. The walk goes by descriptor: each
//! directory is looked at, has its mode changed and is opened relative to its parent's descriptor,
//! none of them following a link, so a copy that is itself a link is removed as one, and an entry
//! swapped for a link while it walks — a killed worker's cargo-mutants may still run in its copy —
//! is neither changed nor entered: nothing outside the copy is touched. What still fails is
//! returned, for the report to name.

use std::path::Path;

#[cfg(test)]
thread_local! {
    /// Makes this thread's removals fail, as a copy holding what its user may not remove does.
    pub(in super::super) static FAILS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Told each directory's path once it is judged one and before its mode is changed: a test's
    /// stand-in for a process still running in the copy.
    pub(in super::super) static BETWEEN: std::cell::Cell<Option<fn(&Path)>> = const { std::cell::Cell::new(None) };
    /// Told each directory's path once its mode is changed and before it is opened.
    pub(in super::super) static OPENING: std::cell::Cell<Option<fn(&Path)>> = const { std::cell::Cell::new(None) };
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
    std::fs::remove_dir_all(copy).or_else(|_| {
        open(copy);
        std::fs::remove_dir_all(copy)
    })
}

/// Makes `dir`, when it is a real directory, and every real directory below it its owner's to
/// change and list; what cannot be changed is left for the removal to name.
#[cfg(unix)]
pub(super) fn open(dir: &Path) {
    if let Some(opened) = opened(nix::fcntl::AT_FDCWD, dir, dir) {
        open_below(opened, dir);
    }
}

/// The mutants run only on Unix hosts ([`super::super::launch`]).
#[cfg(not(unix))]
pub(super) fn open(_dir: &Path) {}

/// The entry `name` of the directory `at` (at `path`) made its owner's and opened, when it is a
/// directory and not a link.
#[cfg(unix)]
fn opened<Fd: std::os::fd::AsFd + Copy>(at: Fd, name: &Path, path: &Path) -> Option<nix::dir::Dir> {
    use nix::fcntl::{AtFlags, OFlag};
    use nix::sys::stat::{FchmodatFlags, Mode, SFlag, fchmodat, fstatat};
    let stat = fstatat(at, name, AtFlags::AT_SYMLINK_NOFOLLOW).ok()?;
    if SFlag::from_bits_truncate(stat.st_mode) & SFlag::S_IFMT != SFlag::S_IFDIR {
        return None;
    }
    #[cfg(test)]
    if let Some(f) = BETWEEN.with(std::cell::Cell::get) {
        f(path);
    }
    #[cfg(not(test))]
    let _ = path;
    let mode = Mode::from_bits_truncate(stat.st_mode) | Mode::S_IRWXU;
    // One it may not change — not its user's, or a link by now — is neither entered nor changed
    // further: the removal names what stays.
    fchmodat(at, name, mode, FchmodatFlags::NoFollowSymlink).ok()?;
    #[cfg(test)]
    if let Some(f) = OPENING.with(std::cell::Cell::get) {
        f(path);
    }
    // Read-only, its flag 0.
    let flags = OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC;
    nix::dir::Dir::openat(at, name, flags, Mode::empty()).ok()
}

/// Every directory below the opened `dir`, at `path`, made its owner's.
#[cfg(unix)]
fn open_below(mut dir: nix::dir::Dir, path: &Path) {
    use std::os::unix::ffi::OsStrExt;
    let names: Vec<std::path::PathBuf> = dir
        .iter()
        .flatten()
        .map(|e| Path::new(std::ffi::OsStr::from_bytes(e.file_name().to_bytes())).to_owned())
        .filter(|n| n.as_os_str() != "." && n.as_os_str() != "..")
        .collect();
    for name in names {
        let below = path.join(&name);
        if let Some(inner) = opened(std::os::fd::AsFd::as_fd(&dir), &name, &below) {
            open_below(inner, &below);
        }
    }
}

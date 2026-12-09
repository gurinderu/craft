//! A copy removed whole (realm @nick/craft, node #653): a test of the reviewed code may leave a
//! directory no one may write — craft's own leave some under `target/private-tmp` —, which
//! `remove_dir_all` cannot empty, so a copy holding one would stay under the copies' root for
//! good. Once a removal fails, each real directory of the copy is made readable, writable and
//! searchable by its owner and the removal is tried again. The walk goes by descriptor: each
//! directory is opened relative to its parent's descriptor with no link followed, and its mode is
//! changed through its own descriptor; one its owner may not even open has its mode changed by
//! name first, again relative to its parent and with no link followed. So a copy that is itself a
//! link is removed as one, and an entry or a parent swapped for a link while it walks — a killed
//! worker's cargo-mutants may still run in its copy — is neither changed nor entered: nothing
//! outside the copy is touched. What still fails is returned, for the report to name.

use std::path::Path;

#[cfg(test)]
mod hooks {
    use std::cell::Cell;
    use std::path::Path;

    /// A test's stand-in told a directory's path.
    type Hook = Cell<Option<fn(&Path)>>;

    thread_local! {
        /// Makes this thread's walk change nothing, so a copy holding what its user may not
        /// remove stays, as one not its user's would.
        pub(in crate::gate::mutants) static WALK_OFF: Cell<bool> = const { Cell::new(false) };
        /// Makes this thread's changes of a mode by name fail, as a C library that cannot make
        /// one without following a link does.
        pub(in crate::gate::mutants) static NO_BY_NAME: Cell<bool> = const { Cell::new(false) };
        /// Told each directory's path once it is judged one and before anything of it changes: a
        /// test's stand-in for a process still running in the copy.
        pub(in crate::gate::mutants) static BETWEEN: Hook = const { Cell::new(None) };
        /// Told each directory's path once its mode is changed by name and before it is opened.
        pub(in crate::gate::mutants) static OPENING: Hook = const { Cell::new(None) };
    }

    pub(super) fn tell(hook: &'static std::thread::LocalKey<Hook>, at: &Path) {
        if let Some(f) = hook.with(Cell::get) {
            f(at);
        }
    }
}

#[cfg(test)]
pub(in crate::gate::mutants) use hooks::{BETWEEN, NO_BY_NAME, OPENING, WALK_OFF};

/// Removes the copy at `copy`; `Err` why it could not be.
pub(super) fn remove(copy: &Path) -> std::io::Result<()> {
    std::fs::remove_dir_all(copy).or_else(|_| {
        open(copy);
        std::fs::remove_dir_all(copy)
    })
}

/// Makes `dir`, when it is a real directory, and every real directory below it its owner's to
/// change and list; what cannot be changed is left for the removal to name.
#[cfg(unix)]
pub(in super::super) fn open(dir: &Path) {
    #[cfg(test)]
    if WALK_OFF.with(std::cell::Cell::get) {
        return;
    }
    if let Some(opened) = opened(nix::fcntl::AT_FDCWD, dir, dir) {
        open_below(opened, dir);
    }
}

/// The mutants run only on Unix hosts ([`super::super::launch`]).
#[cfg(not(unix))]
pub(in super::super) fn open(_dir: &Path) {}

/// The entry `name` of the directory `at` (at `path`) made its owner's and opened, when it is a
/// directory and not a link.
#[cfg(unix)]
fn opened<Fd: std::os::fd::AsFd + Copy>(at: Fd, name: &Path, path: &Path) -> Option<nix::dir::Dir> {
    use nix::fcntl::{AtFlags, OFlag, openat};
    use nix::sys::stat::{FchmodatFlags, Mode, SFlag, fchmod, fchmodat, fstat, fstatat};
    let stat = fstatat(at, name, AtFlags::AT_SYMLINK_NOFOLLOW).ok()?;
    if SFlag::from_bits_truncate(stat.st_mode) & SFlag::S_IFMT != SFlag::S_IFDIR {
        return None;
    }
    #[cfg(test)]
    hooks::tell(&BETWEEN, path);
    #[cfg(not(test))]
    let _ = path;
    // Read-only, its flag 0.
    let flags = OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC;
    // `mode_t` is the platform's: a `u16` on Apple's targets.
    let mine = |m| Mode::from_bits_truncate(m) | Mode::S_IRWXU;
    let fd = if let Ok(fd) = openat(at, name, flags, Mode::empty()) {
        fchmod(&fd, mine(fstat(&fd).ok()?.st_mode)).ok()?;
        fd
    } else {
        // One its owner may not open: changed by name, with no link followed — where the C
        // library cannot do that it is left, and the removal names what stays.
        #[cfg(test)]
        if NO_BY_NAME.with(std::cell::Cell::get) {
            return None;
        }
        fchmodat(at, name, mine(stat.st_mode), FchmodatFlags::NoFollowSymlink).ok()?;
        #[cfg(test)]
        hooks::tell(&OPENING, path);
        openat(at, name, flags, Mode::empty()).ok()?
    };
    nix::dir::Dir::from_fd(fd).ok()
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

#[cfg(test)]
mod tests;

//! Where the checkout's copy is made, and how one a killed worker left is removed (realm
//! @nick/craft, node #653): under `~/.craft/scratch/mutants`, a directory of the user's own,
//! each copy named for the worker that made it ([`name`]) — its process id, the store's identity
//! of that process (`craft_store::process_identity`), which a reused process id does not share and
//! which carries the host's boot, and its process namespace. A worker that panics removes its copy
//! as it unwinds ([`Scratch`]); one killed outright (SIGKILL, the OOM killer) cannot, so each
//! worker first removes every copy whose maker it can tell is gone — on this host, in this
//! namespace. Every other copy is left as it stands, and the report names it ([`others_note`]).
//!
//! Not the OS temp directory: cargo reads every `.cargo/config.toml` from the directory it runs in
//! up to the root, and any local user can plant `/tmp/.cargo/config.toml` (a `rustc-wrapper` runs
//! as the reviewer); any local user can also take every name a worker would try there. Above the
//! user's home only root writes, and the directories from `.craft` down are checked to be the
//! user's own and writable by no one else ([`ready`]), so no member of a group `~/.craft` is open
//! to can rename or replace a copy. The copy holds what the checkout holds — an untracked file
//! nobody ignored, a `.env` among them — so its directories are made with mode 0700 by the `mkdir`
//! that makes each: a umask only takes bits away from that, never gives another user any. A name
//! where anything already stands is never taken over, nor removed: the next name is tried.

use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

mod name;

pub(super) use name::unjudgeable;
use name::{Here, Judged};

/// How many names [`make`] tries: one stands only if it was left or planted there.
const TRIES: usize = 16;
/// How many of the copies it leaves a note names by path.
const NAMED: usize = 5;

/// The copy's directory, removed when it is dropped — a worker that panics still removes it.
/// `remove_dir_all` removes a link, never what it points at.
pub(super) struct Scratch(pub PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

impl Scratch {
    /// Removes the copy now, saying why it could not be.
    pub(super) fn remove(&mut self) -> std::io::Result<()> {
        std::fs::remove_dir_all(&self.0)
    }
}

/// Where the copies are made under `home`, and the directory below which [`ready`] checks the way
/// to them: `.craft`, which the user may hold open to a group.
pub(super) fn home_root(home: &Path) -> (PathBuf, PathBuf) {
    let craft = home.join(".craft");
    (craft.join("scratch").join("mutants"), craft)
}

/// Makes `root` where it is missing, each directory it makes private to the user, then checks every
/// directory below `above` down to `root`: a directory, no link, the user's own, and writable by
/// no one else. `Err` names the one that is not; none is changed that this user did not make.
pub(super) fn ready(root: &Path, above: &Path) -> Result<(), String> {
    private_root(root).map_err(|e| format!("{}: {e}", root.display()))?;
    let below = root
        .ancestors()
        .take_while(|a| *a != above && a.starts_with(above));
    for dir in below {
        let meta = std::fs::symlink_metadata(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        if let Some(why) = not_private(&meta) {
            return Err(format!(
                "{} {why}, so another user could reach the copy",
                dir.display()
            ));
        }
    }
    Ok(())
}

#[cfg(unix)]
fn not_private(meta: &std::fs::Metadata) -> Option<&'static str> {
    use std::os::unix::fs::MetadataExt;
    if !meta.is_dir() {
        return Some("is no directory");
    }
    if meta.uid() != nix::unistd::geteuid().as_raw() {
        return Some("belongs to another user");
    }
    (meta.mode() & 0o022 != 0).then_some("is writable by others than its owner")
}

/// The mutants run only on Unix hosts ([`super::launch`]).
#[cfg(not(unix))]
fn not_private(meta: &std::fs::Metadata) -> Option<&'static str> {
    (!meta.is_dir()).then_some("is no directory")
}

#[cfg(unix)]
fn private_root(root: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(root)
}

#[cfg(not(unix))]
fn private_root(root: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(root)
}

/// What the report says of the copies a sweep under `root` left because no worker here can tell
/// whether they are in use.
pub(super) fn others_note(root: &Path, left: &[PathBuf]) -> String {
    let named: Vec<String> = left
        .iter()
        .take(NAMED)
        .map(|p| p.display().to_string())
        .collect();
    let more = left.len().saturating_sub(NAMED);
    let more = if more > 0 {
        format!(" and {more} more")
    } else {
        String::new()
    };
    format!(
        "{} copies of a checkout under {} were left as they are: made on another host, in another process namespace or by a worker that could not tell its own identity, so no worker here can tell they are unused — remove each by hand once nothing uses it: {}{more}",
        left.len(),
        root.display(),
        named.join(", ")
    )
}

/// What the report says of the worker's own copy, still there when it was read; `failed` why its
/// removal failed, when it did.
pub(super) fn remains_note(copy: &Path, failed: Option<&str>) -> String {
    let failed = failed.map_or_else(String::new, |e| format!(" and could not be removed ({e})"));
    let after = if unjudgeable(copy) {
        "its name tells no worker that it is unused, so remove it by hand once its worker is gone"
    } else {
        "a later worker on this host removes it once its worker is gone"
    };
    format!(
        "the worker's copy of the checkout is still there ({}){failed}: {after}",
        copy.display()
    )
}

/// A new copy's directory under `root`, named for this process and made private to its user;
/// `before` is told each name before it is made, so what it records outlives a crash between.
///
/// # Errors
/// When no name is free after [`TRIES`], `before` fails, or the directory cannot be made.
pub(super) fn make(
    root: &Path,
    before: impl FnMut(&Path) -> std::io::Result<()>,
) -> std::io::Result<Scratch> {
    let here = Here::now();
    make_named(
        std::iter::repeat_with(|| root.join(here.name(next()))).take(TRIES),
        before,
    )
}

/// The first of `names` made anew, private to this user; one where anything stands — a stale
/// copy, another user's directory, a link — is passed over and left as it is.
fn make_named(
    names: impl Iterator<Item = PathBuf>,
    mut before: impl FnMut(&Path) -> std::io::Result<()>,
) -> std::io::Result<Scratch> {
    for at in names {
        before(&at)?;
        match private_dir(&at) {
            Ok(()) => return Ok(Scratch(at)),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(Error::new(e.kind(), format!("{}: {e}", at.display()))),
        }
    }
    Err(Error::new(
        ErrorKind::AlreadyExists,
        "every name tried for the copy is taken",
    ))
}

/// `at` made with mode 0700 by the `mkdir` itself, so no other user can reach it even for a
/// moment; `mkdir` refuses where anything stands, a link included, and follows none.
#[cfg(unix)]
fn private_dir(at: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new().mode(0o700).create(at)
}

/// The mutants run only on Unix hosts ([`super::launch`]).
#[cfg(not(unix))]
fn private_dir(at: &Path) -> std::io::Result<()> {
    std::fs::create_dir(at)
}

/// The next number a copy's name takes in this process.
fn next() -> u64 {
    static MADE: AtomicU64 = AtomicU64::new(0);
    MADE.fetch_add(1, Ordering::Relaxed)
}

/// A new copy's path under `root`, named for this process.
#[cfg(test)]
pub(super) fn path(root: &Path) -> PathBuf {
    root.join(Here::now().name(next()))
}

#[cfg(test)]
thread_local! {
    /// Makes this thread's copies name no identity, as a host that cannot tell one does.
    pub(super) static NO_IDENTITY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Removes every copy under `root` whose maker is gone from this host and namespace, and returns
/// the copies it may not judge, left as they stand.
pub(super) fn sweep(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let here = Here::now();
    let mut left = Vec::new();
    for entry in entries.flatten() {
        match entry.file_name().to_str().map(|n| name::judge(n, &here)) {
            Some(Judged::Gone) => drop(std::fs::remove_dir_all(entry.path())),
            Some(Judged::Unjudged) => left.push(entry.path()),
            _ => {}
        }
    }
    left.sort();
    left
}

#[cfg(test)]
mod tests;

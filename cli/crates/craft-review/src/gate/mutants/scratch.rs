//! Where the checkout's copy is made, and how one a killed worker left is removed (realm
//! @nick/craft, node #653): under `~/.craft/scratch/mutants`, a directory of the user's own,
//! each copy named for the worker that made it — its process id and the store's identity of that
//! process (`craft_store::process_identity`), which a reused process id does not share. A worker
//! that panics removes its copy as it unwinds ([`Scratch`]); one killed outright (SIGKILL, the OOM
//! killer) cannot, so each worker first removes every copy whose maker is gone. A copy that names
//! no identity — the host could not tell it — is never removed by another: no one can tell its
//! maker is gone, so the report names it ([`unswept_note`]) for its user to remove.
//!
//! Not the OS temp directory: cargo reads every `.cargo/config.toml` from the directory it runs in
//! up to the root, and any local user can plant `/tmp/.cargo/config.toml` (a `rustc-wrapper` runs
//! as the reviewer); any local user can also take every name a worker would try there, and a worker
//! in another process namespace sharing it would read a live copy's maker as gone. Above the
//! user's home, only root writes. The copy holds what the checkout holds — an untracked file nobody
//! ignored, a `.env` among them — so its directories are made with mode 0700 by the `mkdir` that
//! makes each: the umask can only take bits away from that, never give another user any. A name
//! where anything already stands is never taken over, nor removed: the next name is tried.

use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// What every copy's name starts with.
const PREFIX: &str = "craft-mutants-";
/// How many names [`make`] tries: one stands only if it was left or planted there.
const TRIES: usize = 16;

/// The copy's directory, removed when it is dropped — a worker that panics still removes it.
/// `remove_dir_all` removes a link, never what it points at.
pub(super) struct Scratch(pub PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

impl Scratch {
    /// Whether no later worker's [`sweep`] removes this copy: its name gives no identity.
    pub(super) fn unswept(&self) -> bool {
        self.0
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(maker)
            .is_none()
    }
}

/// Where the copies are made: `.craft/scratch/mutants` under the user's home, none without one.
pub(super) fn root() -> Option<PathBuf> {
    craft_store::read::home().map(|h| root_in(&h))
}

fn root_in(home: &Path) -> PathBuf {
    home.join(".craft").join("scratch").join("mutants")
}

/// What the report says of a copy no later worker removes.
pub(super) fn unswept_note(copy: &Path) -> String {
    format!(
        "the worker could not read its own process identity, so no later worker removes its copy of the checkout ({}) if it was killed: if it is still there, remove it by hand",
        copy.display()
    )
}

/// A new copy's directory under `root`, named for this process and made private to its user;
/// `root` made first where it is missing, each directory of it made private.
///
/// # Errors
/// When `root` cannot be made, no name is free after [`TRIES`], or the directory cannot be made.
pub(super) fn make(root: &Path) -> std::io::Result<Scratch> {
    private_root(root).map_err(|e| Error::new(e.kind(), format!("{}: {e}", root.display())))?;
    make_named(std::iter::repeat_with(|| path(root)).take(TRIES))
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

/// The first of `names` made anew, private to this user; one where anything stands — a stale
/// copy, another user's directory, a link — is passed over and left as it is.
fn make_named(names: impl Iterator<Item = PathBuf>) -> std::io::Result<Scratch> {
    for at in names {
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

/// A new copy's path under `root`, named for this process.
pub(super) fn path(root: &Path) -> PathBuf {
    static MADE: AtomicU64 = AtomicU64::new(0);
    let pid = std::process::id();
    let who = craft_store::process_identity::query(pid).ok().flatten();
    #[cfg(test)]
    let who = who.filter(|_| !NO_IDENTITY.with(std::cell::Cell::get));
    let who = who.unwrap_or_else(|| "unknown".into());
    let n = MADE.fetch_add(1, Ordering::Relaxed);
    root.join(format!("{PREFIX}{pid}-{who}-{n}"))
}

#[cfg(test)]
thread_local! {
    /// Makes this thread's copies name no identity, as a host that cannot tell one does.
    pub(super) static NO_IDENTITY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Removes every copy under `root` whose maker is gone: no process has its id, or another
/// process took it.
pub(super) fn sweep(root: &Path) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some((pid, who)) = name.to_str().and_then(maker) else {
            continue;
        };
        let gone =
            craft_store::process_identity::query(pid).is_ok_and(|now| now.as_deref() != Some(who));
        if gone {
            drop(std::fs::remove_dir_all(entry.path()));
        }
    }
}

/// The process id and identity a copy's name gives, when it gives both.
fn maker(name: &str) -> Option<(u32, &str)> {
    let mut parts = name.strip_prefix(PREFIX)?.splitn(3, '-');
    let pid = parts.next()?.parse().ok()?;
    let who = parts.next().filter(|w| *w != "unknown")?;
    parts.next()?;
    Some((pid, who))
}

#[cfg(test)]
mod tests;

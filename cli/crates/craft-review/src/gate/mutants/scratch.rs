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
//! as the reviewer); any local user can also take every name a worker would try there. So every
//! directory from `/` down to the copies' root is checked before each use ([`ready`]): the user's
//! own or root's, and writable by no one else — only a sticky directory open to all is let pass, so
//! a root under the temp directory (a test's) is not refused, though there anyone could still plant
//! a cargo config above it. A directory open to a group, `~/.craft` among them, stops the step with
//! the `chmod` that closes it: craft changes no mode itself, but makes `~/.craft` 0700 when it is
//! the one to make it. The copy holds what the checkout holds — an untracked file nobody ignored,
//! a `.env` among them — so its directories are made with mode 0700 by the `mkdir` that makes
//! each: a umask only takes bits away from that, never gives another user any. A name where
//! anything already stands is never taken over, nor removed: the next name is tried.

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

/// Where the copies are made under `home`.
pub(super) fn home_root(home: &Path) -> PathBuf {
    home.join(".craft").join("scratch").join("mutants")
}

/// Makes `root` where it is missing, each directory it makes private to the user, then checks every
/// directory from `/` down to `root`, as written and as it resolves: none a link but on the way
/// to `root`, each the user's own or root's, and none writable by others than its owner but a
/// sticky one. `Err` names the first that is not and how to close it; nothing is changed that this
/// user did not make.
pub(super) fn ready(root: &Path) -> Result<(), String> {
    let at = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    private_root(root).map_err(|e| at(root, e))?;
    if std::fs::symlink_metadata(root)
        .map_err(|e| at(root, e))?
        .is_symlink()
    {
        return Err(format!("{} is a link, not a directory", root.display()));
    }
    let real = std::fs::canonicalize(root).map_err(|e| at(root, e))?;
    for dir in root.ancestors().chain(real.ancestors()) {
        let meta = std::fs::symlink_metadata(dir).map_err(|e| at(dir, e))?;
        if meta.is_symlink() {
            // Its own entry is its parent's, checked in turn; where it leads, along `real`.
            continue;
        }
        if let Some(why) = unsafe_dir(dir, &meta) {
            return Err(why);
        }
    }
    Ok(())
}

#[cfg(unix)]
fn unsafe_dir(dir: &Path, meta: &std::fs::Metadata) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let me = nix::unistd::geteuid().as_raw();
    judge_dir(meta.is_dir(), meta.uid(), meta.mode(), me).map(|why| {
        format!(
            "{} {why}, so another user could replace the copy or plant a cargo config above it",
            dir.display()
        )
        .replace("{dir}", &dir.display().to_string())
    })
}

/// The mutants run only on Unix hosts ([`super::launch`]).
#[cfg(not(unix))]
fn unsafe_dir(dir: &Path, meta: &std::fs::Metadata) -> Option<String> {
    (!meta.is_dir()).then(|| format!("{} is no directory", dir.display()))
}

/// What is wrong with a directory of `uid` and `mode` on the copies' way, for the user `me`; the
/// fix it names spells the directory as `{dir}`.
fn judge_dir(is_dir: bool, uid: u32, mode: u32, me: u32) -> Option<String> {
    if !is_dir {
        return Some("is no directory".into());
    }
    if uid != me && uid != 0 {
        return Some(format!(
            "belongs to another user (uid {uid}): the copies' way must be the user's own or root's"
        ));
    }
    let open = match (mode & 0o020 != 0, mode & 0o002 != 0) {
        _ if mode & 0o1000 != 0 => return None,
        (true, true) => ("its group and others", "go"),
        (true, false) => ("its group", "g"),
        (false, true) => ("others", "o"),
        (false, false) => return None,
    };
    Some(format!(
        "is writable by {} (run `chmod {}-w {{dir}}` to close it)",
        open.0, open.1
    ))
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
    let more = more(left.len());
    format!(
        "{} copies of a checkout under {} were left as they are: made on another host, in another process namespace or by a worker that could not tell its own identity, so no worker here can tell they are unused — remove each by hand once nothing uses it: {}{more}",
        left.len(),
        root.display(),
        named.join(", ")
    )
}

/// What a note naming at most [`NAMED`] of `n` adds for the rest.
fn more(n: usize) -> String {
    let rest = n.saturating_sub(NAMED);
    if rest > 0 {
        format!(" and {rest} more")
    } else {
        String::new()
    }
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

/// What a sweep left: the copies it may not judge, and those whose maker is gone that it could not
/// remove, each with why.
#[derive(Debug, Default)]
pub(super) struct Swept {
    pub unjudged: Vec<PathBuf>,
    pub failed: Vec<(PathBuf, String)>,
}

impl Swept {
    /// What the report says of them, none when it left none.
    pub(super) fn notes(&self, root: &Path) -> Vec<String> {
        let mut notes = Vec::new();
        if !self.unjudged.is_empty() {
            notes.push(others_note(root, &self.unjudged));
        }
        if !self.failed.is_empty() {
            let named: Vec<String> = self
                .failed
                .iter()
                .take(NAMED)
                .map(|(p, e)| format!("{} ({e})", p.display()))
                .collect();
            notes.push(format!(
                "{} copies of a checkout under {} whose workers are gone could not be removed — remove each by hand: {}{}",
                self.failed.len(),
                root.display(),
                named.join(", "),
                more(self.failed.len())
            ));
        }
        notes
    }
}

/// Removes every copy under `root` whose maker is gone from this host and namespace; what it left
/// is returned, as it stands.
pub(super) fn sweep(root: &Path) -> Swept {
    let mut swept = Swept::default();
    let Ok(entries) = std::fs::read_dir(root) else {
        return swept;
    };
    let here = Here::now();
    for entry in entries.flatten() {
        match entry.file_name().to_str().map(|n| name::judge(n, &here)) {
            Some(Judged::Gone) => {
                if let Err(e) = std::fs::remove_dir_all(entry.path()) {
                    swept.failed.push((entry.path(), e.to_string()));
                }
            }
            Some(Judged::Unjudged) => swept.unjudged.push(entry.path()),
            _ => {}
        }
    }
    swept.unjudged.sort();
    swept.failed.sort();
    swept
}

#[cfg(test)]
mod tests;

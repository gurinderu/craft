//! Where the checkout's copy is made, and how one a killed worker left is removed (realm
//! @nick/craft, node #653): in the OS temp directory, where cargo-mutants makes its own copies,
//! each named for the worker that made it — its process id and the store's identity of that
//! process (`craft_store::process_identity`), which a reused process id does not share. A worker
//! that panics removes its copy as it unwinds ([`Scratch`]); one killed outright (SIGKILL, the OOM
//! killer) cannot, so each worker first removes every copy whose maker is gone. A copy that names
//! no identity — the host could not tell it — is never removed by another: no one can tell its
//! maker is gone.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// What every copy's name starts with.
const PREFIX: &str = "craft-mutants-";

/// The copy's directory, removed when it is dropped — a worker that panics still removes it.
/// `remove_dir_all` removes a link, never what it points at.
pub(super) struct Scratch(pub PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

/// A new copy's path under `root`, named for this process.
pub(super) fn path(root: &Path) -> PathBuf {
    static MADE: AtomicU64 = AtomicU64::new(0);
    let pid = std::process::id();
    let who = craft_store::process_identity::query(pid)
        .ok()
        .flatten()
        .unwrap_or_else(|| "unknown".into());
    let n = MADE.fetch_add(1, Ordering::Relaxed);
    root.join(format!("{PREFIX}{pid}-{who}-{n}"))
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

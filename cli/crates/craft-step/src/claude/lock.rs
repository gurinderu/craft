//! The run's lock on what the Claude Code driver's steps keep in it (`<run>/host-observed.lock`):
//! a note step and a submit each read the kept observations and notes, lay theirs over them and
//! write both back, and the driver may run a late note beside its round's submit (realm
//! @nick/craft, node #841). One holds the lock for the few file operations that takes; a holder
//! that died leaves a lock older than [`STALE`], which the next one takes over.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::handoff::HandoffError;

/// A lock this old is a dead holder's: a live one holds it for milliseconds.
const STALE: Duration = Duration::from_secs(30);
const WAIT: Duration = Duration::from_millis(5);
/// How long a step waits for the lock: past a stale holder's age, so one is always taken over.
const TIMEOUT: Duration = Duration::from_secs(45);

/// The lock while held; released when dropped.
#[derive(Debug)]
pub struct Held(Option<PathBuf>);

impl Drop for Held {
    fn drop(&mut self) {
        if let Some(path) = self.0.take() {
            let _gone = std::fs::remove_file(path);
        }
    }
}

/// `<run>/host-observed.lock`.
#[must_use]
pub fn file(dir: &Path) -> PathBuf {
    dir.join("host-observed.lock")
}

/// Holds the run's lock, waiting while another step holds it. A directory that is no run holds
/// nothing to guard: its step says why it is no run.
///
/// # Errors
/// When the lock cannot be made, or another holds it past the wait.
pub fn hold(dir: &Path) -> Result<Held, HandoffError> {
    hold_within(dir, TIMEOUT)
}

fn hold_within(dir: &Path, timeout: Duration) -> Result<Held, HandoffError> {
    if !dir.is_dir() {
        return Ok(Held(None));
    }
    let path = file(dir);
    let began = Instant::now();
    loop {
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(_) => return Ok(Held(Some(path))),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(source) => return Err(HandoffError::Unwritable { path, source }),
        }
        if stale(&path) {
            let _gone = std::fs::remove_file(&path);
            continue;
        }
        if began.elapsed() >= timeout {
            let source = std::io::Error::new(
                ErrorKind::TimedOut,
                format!("another step held it for over {}s", timeout.as_secs()),
            );
            return Err(HandoffError::Unwritable { path, source });
        }
        std::thread::sleep(WAIT);
    }
}

/// Whether the lock at `path` is a dead holder's.
fn stale(path: &Path) -> bool {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .is_ok_and(|t| t.elapsed().is_ok_and(|age| age >= STALE))
}

#[cfg(test)]
mod tests;

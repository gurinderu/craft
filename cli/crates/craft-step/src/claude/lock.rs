//! The run's lock on what the Claude Code driver's steps keep in it (`<run>/host-observed.lock`):
//! a note step and a submit each read the kept observations and notes, lay theirs over them and
//! write both back, and the driver may run a late note beside its round's submit (realm
//! @nick/craft, node #841). A note holds it for the few file operations that takes; a submit, from
//! taking the observations through the kind's step — its record filing and a PR post included —
//! to forgetting them, so a note landing meanwhile waits rather than write what the step forgets. The lock is the operating system's on that file (`File::try_lock`;
//! on Unix `flock`, held by the open file and not the process), so it is freed when its holder
//! drops it or dies, and never by another; the file itself is never deleted. The native host
//! drivers (`craft <kind> run`) hold it over each step that saves the run's state too, so a
//! recovery run by hand on such a run and its step wait for each other.

use std::fs::{File, TryLockError};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::handoff::HandoffError;

const WAIT: Duration = Duration::from_millis(5);
/// How long a step waits for another to let the lock go: a note keeps it for milliseconds, a
/// submit for its whole step, which a slow record filing or PR post can carry past this.
pub const TIMEOUT: Duration = Duration::from_secs(45);

/// The lock while held; released when its file is dropped, closed with it.
#[derive(Debug)]
pub struct Held {
    _file: Option<File>,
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
/// When the lock's file cannot be opened or locked; [`HandoffError::Busy`] when another holds it
/// past the wait.
pub fn hold(dir: &Path) -> Result<Held, HandoffError> {
    hold_within(dir, bound())
}

/// [`hold`] waiting at most `timeout` for another holder: [`TIMEOUT`] where a caller's own tests
/// bound the wait it allows.
///
/// # Errors
/// As [`hold`].
pub fn hold_within(dir: &Path, timeout: Duration) -> Result<Held, HandoffError> {
    if !dir.is_dir() {
        return Ok(Held { _file: None });
    }
    let path = file(dir);
    let refused = |source| HandoffError::Unwritable {
        path: path.clone(),
        source,
    };
    let lock = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .map_err(refused)?;
    let began = Instant::now();
    loop {
        match lock.try_lock() {
            Ok(()) => return Ok(Held { _file: Some(lock) }),
            Err(TryLockError::WouldBlock) => {}
            Err(TryLockError::Error(source)) => return Err(refused(source)),
        }
        if began.elapsed() >= timeout {
            return Err(HandoffError::Busy {
                path,
                source: std::io::Error::new(
                    ErrorKind::TimedOut,
                    format!(
                        "another step held it for over {}s",
                        timeout.as_secs_f64().ceil()
                    ),
                ),
            });
        }
        std::thread::sleep(WAIT);
    }
}

#[cfg(test)]
thread_local! {
    /// A shorter wait for the steps this test thread runs.
    static BOUND: std::cell::Cell<Option<Duration>> = const { std::cell::Cell::new(None) };
}

/// The wait [`hold`] allows.
fn bound() -> Duration {
    #[cfg(test)]
    if let Some(b) = BOUND.with(std::cell::Cell::get) {
        return b;
    }
    TIMEOUT
}

/// Runs `f` with [`hold`] waiting at most `wait` on this thread.
#[cfg(test)]
pub(crate) fn bounded<T>(wait: Duration, f: impl FnOnce() -> T) -> T {
    BOUND.with(|b| b.set(Some(wait)));
    let out = f();
    BOUND.with(|b| b.set(None));
    out
}

#[cfg(test)]
mod tests;

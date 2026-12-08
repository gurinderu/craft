//! What a worker left that the report names (realm @nick/craft, node #653): the copies its sweep
//! could not judge, and its own copy of the checkout when it still stands — a worker killed
//! between making it and removing it, or a removal that failed. The join and the abandoning of a
//! run unjoined read it alike, so no copy stays that no report names.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::scratch;
use super::worker::{COPY, NOTES, RESULT};

const POLL: Duration = Duration::from_millis(200);

/// The notes on what the worker in `dir` left; a worker that answered is given `wait` to finish
/// removing its copy, which it does once its result is written.
pub(super) fn said(dir: &Path, wait: Duration) -> Vec<String> {
    let mut notes: Vec<String> = std::fs::read_to_string(dir.join(NOTES))
        .ok()
        .filter(|n| !n.trim().is_empty())
        .into_iter()
        .collect();
    let Some(copy) = recorded(dir) else {
        return notes;
    };
    let wait = if dir.join(RESULT).exists() {
        wait
    } else {
        Duration::ZERO
    };
    let until = Instant::now() + wait;
    while copy.exists() && Instant::now() < until {
        std::thread::sleep(POLL);
    }
    if copy.exists() {
        let failed = recorded_failure(dir);
        notes.push(scratch::remains_note(&copy, failed.as_deref()));
    }
    notes
}

/// The copy's path the worker recorded before making it.
fn recorded(dir: &Path) -> Option<PathBuf> {
    let bytes = std::fs::read(dir.join(COPY)).ok()?;
    let first = bytes.split(|b| *b == b'\n').next()?;
    if first.is_empty() {
        return None;
    }
    #[cfg(unix)]
    let path = PathBuf::from(<std::ffi::OsStr as std::os::unix::ffi::OsStrExt>::from_bytes(first));
    #[cfg(not(unix))]
    let path = PathBuf::from(String::from_utf8_lossy(first).into_owned());
    Some(path)
}

/// Why the worker's removal of its copy failed, when it wrote that it did.
fn recorded_failure(dir: &Path) -> Option<String> {
    let text = std::fs::read(dir.join(COPY)).ok()?;
    let text = String::from_utf8_lossy(&text);
    let (_, failed) = text.split_once('\n')?;
    let failed = crate::plain::line(failed);
    (!failed.is_empty()).then_some(failed)
}

#[cfg(test)]
mod tests;

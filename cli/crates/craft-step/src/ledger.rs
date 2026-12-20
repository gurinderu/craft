//! A run's ledger of its tasks, `<run>/tasks.jsonl` (realm @nick/craft, nodes #892, #954): one
//! JSON line per event, appended and never rewritten. A host driver writes a `launched` line
//! before spawning each process and a matching `attempt` line once it returns — the tokens and the
//! price the host said it spent, the models it said answered —; the binary writes a `settled` line
//! for each task as it leaves the pending set — what it was given, how it ended and the findings
//! it raised —; a finished review writes its findings' `verified` tiers. Unknown is absent
//! (`null`), never zero. A run without the file, every run before it, has no ledger and reads as
//! one with no line.

mod line;
mod settle;

pub use line::{Attempt, Launched, Line, Outcome, Raised, Settled, Size, Tokens, Verified};
pub use settle::{Extra, newly_settled, pending_ids, record, settled, unwritten};

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The ledger's file in a run directory.
pub const FILE: &str = "tasks.jsonl";

/// `<run>/tasks.jsonl`.
#[must_use]
pub fn file(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

/// Milliseconds since the epoch, `None` on a clock before it.
#[must_use]
pub fn now_ms() -> Option<u64> {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(since.as_millis()).ok()
}

/// Appends `lines` to the ledger of the run in `dir`, in one write.
///
/// # Errors
/// When the file cannot be opened or written, or a line encoded.
pub fn append(dir: &Path, lines: &[Line]) -> std::io::Result<()> {
    if lines.is_empty() {
        return Ok(());
    }
    let mut text = String::new();
    for line in lines {
        text.push_str(&serde_json::to_string(line)?);
        text.push('\n');
    }
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file(dir))?;
    f.write_all(text.as_bytes())?;
    f.sync_data()
}

/// Launches whose `(id, attempt_id)` has no matching `Attempt` line in `lines`, in appearance
/// order.
///
/// Each non-empty [`Attempt::attempt_id`] cancels at most one [`Launched`] line carrying the same
/// task `id` and `attempt_id`, so an interrupted process or lost completion append stays
/// identifiable as an unknown spend even when a later retry succeeds — and a malformed ledger
/// reusing an `attempt_id` across tasks cannot cancel the wrong task's launch (realm @nick/craft,
/// node #954).
#[must_use]
pub fn unmatched_launches(lines: &[Line]) -> Vec<&Launched> {
    let mut completed: HashMap<(&str, &str), usize> = HashMap::new();
    for line in lines {
        if let Line::Attempt(a) = line
            && let Some(attempt_id) = a.attempt_id.as_deref().filter(|s| !s.is_empty())
        {
            *completed.entry((a.id.as_str(), attempt_id)).or_default() += 1;
        }
    }
    lines
        .iter()
        .filter_map(|line| {
            let Line::Launched(l) = line else {
                return None;
            };
            if !l.attempt_id.is_empty()
                && let Some(left) = completed.get_mut(&(l.id.as_str(), l.attempt_id.as_str()))
                && *left > 0
            {
                *left -= 1;
                return None;
            }
            Some(l)
        })
        .collect()
}

/// A ledger as read: its lines, and how many did not read as one.
#[derive(Debug, Default, PartialEq)]
pub struct Read {
    pub lines: Vec<Line>,
    pub skipped: usize,
}

/// The ledger of the run in `dir`; none at all when the run has no ledger.
///
/// # Errors
/// When the file is there and cannot be read.
pub fn read(dir: &Path) -> std::io::Result<Read> {
    let text = match std::fs::read_to_string(file(dir)) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Read::default()),
        Err(e) => return Err(e),
    };
    let mut read = Read::default();
    for l in text.lines().filter(|l| !l.trim().is_empty()) {
        match serde_json::from_str(l) {
            Ok(line) => read.lines.push(line),
            Err(_) => read.skipped += 1,
        }
    }
    Ok(read)
}

#[cfg(test)]
mod tests;

//! A run's ledger of its tasks, `<run>/tasks.jsonl` (realm @nick/craft, node #892): one JSON line
//! per event, appended and never rewritten. A host driver writes an `attempt` for each process it
//! ran — the tokens and the price the host said it spent, the models it said answered —; the binary
//! writes a `settled` line for each task as it leaves the pending set — what it was given, how it
//! ended and the findings it raised —; a finished review writes its findings' `verified` tiers.
//! Unknown is absent (`null`), never zero. A run without the file, every run before it, has no
//! ledger and reads as one with no line.

mod line;
mod settle;

pub use line::{Attempt, Line, Outcome, Raised, Settled, Size, Tokens, Verified};
pub use settle::{Extra, newly_settled, pending_ids, record, settled, unwritten};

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
    f.write_all(text.as_bytes())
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

//! The findings of the branch's newest round a run started `fresh` does not carry: named in its
//! report and record, so a round that judged none of them does not read as though it had (realm
//! @nick/craft, node #982).

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::chain::{self, Key};
use crate::ledger::LedgerRow;

/// A finding a report names without having judged it: its site and what it says.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Unread {
    pub severity: String,
    pub file: String,
    pub line: i64,
    pub title: String,
}

impl Unread {
    #[must_use]
    pub fn of(row: &LedgerRow) -> Self {
        Self {
            severity: row.severity.clone(),
            file: row.file.clone(),
            line: row.line,
            title: row.title.clone(),
        }
    }
}

/// The open findings a `fresh` run left behind: the round that holds them and those at Medium or
/// above, by name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NotCarried {
    /// The run directory of that round.
    pub run: String,
    pub round: u32,
    pub head: String,
    /// How many of its findings were open.
    pub open: usize,
    /// Those at Medium or above.
    pub severe: Vec<Unread>,
}

/// Whether `severity` is Medium or above.
#[must_use]
pub fn severe(severity: &str) -> bool {
    matches!(
        severity.to_lowercase().as_str(),
        "critical" | "high" | "medium"
    )
}

/// The open findings of the newest round of `key` under `runs` on `cwd`'s history, named and as
/// their rows; `None` when it holds none, or there is no such round.
pub(super) fn of(runs: &Path, cwd: &Path, key: Key<'_>) -> Option<(NotCarried, Vec<LedgerRow>)> {
    let prior = chain::newest(runs, cwd, key)?;
    let open: Vec<&LedgerRow> = prior
        .record
        .ledger
        .iter()
        .filter(|r| r.disposition == "open")
        .collect();
    if open.is_empty() {
        return None;
    }
    let named = NotCarried {
        run: prior.dir.display().to_string(),
        round: prior.record.round,
        head: prior.record.head.clone(),
        open: open.len(),
        severe: open
            .iter()
            .filter(|r| severe(&r.severity))
            .copied()
            .map(Unread::of)
            .collect(),
    };
    Some((named, open.into_iter().cloned().collect()))
}

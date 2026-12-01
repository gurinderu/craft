//! What a run remembers between steps of how its tasks ran on Claude Code
//! (`<run>/host-plan.json`): the agents that could not launch, so later tasks of theirs are
//! planned straight onto the default agent (realm @nick/craft, node #152) until another Workflow
//! session resumes the run, what each agent's last failure said, and the last round submitted. A run without the file — an older one, still in flight — remembers nothing.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::handoff::HandoffError;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Memo {
    /// The agents that could not launch, by Claude Code's name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub retired: Vec<String>,
    /// What each agent's last failure said, for a round of it that failed nothing new.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub last_failure: BTreeMap<String, String>,
    /// The agent tokens this plugin does not ship that the driver's log has named.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unshipped: Vec<String>,
    /// The last of this Workflow session's rounds a submit took: a note of it or an earlier one
    /// lands late and is not kept. A resume starts another session, whose rounds count from one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submitted_round: Option<u32>,
}

impl Memo {
    /// Whether `agent` could not launch earlier in the run.
    #[must_use]
    pub fn is_retired(&self, agent: &str) -> bool {
        self.retired.iter().any(|r| r == agent)
    }

    /// Whether the round `round` of this session was submitted already.
    #[must_use]
    pub fn is_submitted(&self, round: u32) -> bool {
        self.submitted_round.is_some_and(|s| round <= s)
    }
}

/// `<run>/host-plan.json`.
#[must_use]
pub fn file(dir: &Path) -> PathBuf {
    dir.join("host-plan.json")
}

/// The run's memo; an empty one when the file is missing or unreadable.
#[must_use]
pub fn load(dir: &Path) -> Memo {
    std::fs::read_to_string(file(dir))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Writes `memo` as the run's.
///
/// # Errors
/// When the file cannot be written.
pub fn save(dir: &Path, memo: &Memo) -> Result<(), HandoffError> {
    crate::claude::write_json(&file(dir), memo)
}

//! What a round read, kept for the round after it (realm @nick/craft, node #89): each lens task's
//! files as its profile was given them, the brief it judged by, its model and whether its read was
//! complete — its answer came, its dispatch left no hole, it read its rubric and marked every line
//! of its consumers list it was shown. The binary keeps
//! an entry as each lens task settles and files the round's read in `round.json`, with each file's
//! blob at the head read; a later round of the branch compares its own reads against it to say
//! what it would have skipped ([`shadow`]), and skips nothing.

use serde::{Deserialize, Serialize};

mod answered;
mod blobs;
mod digest;
mod filed;
mod held;
mod keep;
pub mod shadow;
#[cfg(test)]
mod tests;

pub use answered::{Answered, Asked};
pub use digest::{brief_digest, memory_digest, rule_sources};
pub use filed::filed;
pub(crate) use keep::keep;
pub use shadow::Shadow;

/// The records the launcher gave the run (`priorDecisions`), as a round's read keeps its own, from
/// its `memory` before any recall; `None` when its list could not be read.
pub(crate) fn given(memory: &crate::memory::Memory) -> Option<Vec<Held>> {
    memory.unread.is_none().then(|| held::all(memory))
}

/// Every record of the run's `memory`, recalled or passed.
pub(crate) fn records(memory: &crate::memory::Memory) -> Vec<Held> {
    held::all(memory)
}

/// One file a lens read: its path, its blob at the head read (empty: none there, a file the change
/// deleted, or git could not say), the digest of the memory records over it the lens was handed
/// (empty: none) and those records as the shadow judges them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReadFile {
    pub path: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub blob: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub memory: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub records: Vec<Held>,
}

/// A memory record of a round: its id — a label, derived where the store named none —, the store's
/// own ids it is known by from round to round, the date it names, and what it is — its kind,
/// scope, the lenses a rule names, whether it records a deferral, the digest of its text and
/// whether the launcher passed it (`priorDecisions`) —, which a later round tells it and an edit
/// of it by ([`shadow`]).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Held {
    pub id: String,
    /// The store's own ids; empty when it named none, and the record is known by its id alone.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stores: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub when: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub kind: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub scope: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub lens: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub deferred: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub passed: bool,
}

impl Held {
    /// What the record is known by from round to round: the store's own ids, else its id.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        let own = self.stores.is_empty().then_some(self.id.as_str());
        self.stores.iter().map(String::as_str).chain(own)
    }

    /// Whether `other` is the same record: one key of theirs in common.
    #[must_use]
    pub fn same(&self, other: &Self) -> bool {
        self.keys().any(|k| other.keys().any(|o| o == k))
    }

    /// The digest of what the record says and where, by whatever id it came.
    #[must_use]
    pub fn digest(&self) -> String {
        let (kind, scope, lens) = (&self.kind, &self.scope, &self.lens);
        crate::chain::hash(&(kind, scope, lens, self.deferred, &self.text))
    }

    /// The record as a reason names it: its first store id, else its id.
    #[must_use]
    pub fn label(&self) -> &str {
        self.keys().next().unwrap_or_default()
    }
}

/// What one profile's lens read in one task.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ReadEntry {
    pub profile: String,
    pub lens: String,
    /// The task that read it, by its id, which the run's task ledger prices.
    pub task: String,
    /// The lens round it was dispatched in; 0 for a lens the completeness critic admitted.
    pub round: u32,
    /// The key of the slice it judged under unit mode; empty, its profile's whole part.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub slice: String,
    pub files: Vec<ReadFile>,
    /// The digest of what it was briefed by: its template, its brief, its rubric and craft's
    /// version ([`brief_digest`]).
    pub brief: String,
    /// The model tier the task asked for.
    pub model: String,
    /// What answered it, from the run's task ledger ([`Answered`]); `None`, unknown — a read
    /// whose answering is unknown never repeats another.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answered: Option<Answered>,
    /// Its answer came, it read its rubric and marked every line of its consumers list; [`filed`]
    /// clears it for a dispatch left a hole.
    pub complete: bool,
}

/// What a run keeps of its reads between steps: an entry for each settled lens task, and its
/// shadow.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reads {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub entries: Vec<ReadEntry>,
    #[serde(skip_serializing_if = "Shadow::is_empty")]
    pub shadow: Shadow,
    /// What the task ledger held of each lens task not answered at the last submit — pending,
    /// failed or abandoned —: its answer, when it settles, is the one attempt answered since
    /// ([`keep`]).
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub asked: std::collections::BTreeMap<String, Asked>,
}

impl Reads {
    /// None read yet, under `shadow`.
    #[must_use]
    pub fn new(shadow: Shadow) -> Self {
        Self {
            entries: Vec::new(),
            shadow,
            asked: std::collections::BTreeMap::new(),
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty() && self.shadow.is_empty() && self.asked.is_empty()
    }
}

/// A round's read, as its `round.json` carries it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Read {
    /// The head the round read, and the commit its lenses' diff started from: the merge-base of
    /// its base, the prior head of a re-review of fixes, or a delta's synthetic base
    /// ([`crate::git::Diff::since`]). Reads from different starts read different ranges.
    pub head: String,
    pub since: String,
    /// The UTC day the round started, `YYYY-MM-DD`: a memory record dated on or after it may be
    /// one the round did not have. Empty in a read filed before it was kept.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub at: String,
    /// Tracked files differed from the head: the blobs do not name what the lenses read.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dirty: bool,
    /// Every record of the round's memory, recalled or passed, over a file a lens read or not;
    /// `None` in a read filed before it was kept, which the shadow judges by the records' digest.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory: Option<Vec<Held>>,
    /// Why the round's memory is not the store's — its recall died, failed a query, was cut short
    /// or could not reach a pinned store —; empty when it read the store, or asked none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub memory_unread: String,
    pub entries: Vec<ReadEntry>,
    /// The lens dispatches that never returned, what did not run, the coverage gaps and the lenses
    /// a light pass cut, as the round's report names them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub not_run: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub capped: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub light_skipped: Vec<String>,
}

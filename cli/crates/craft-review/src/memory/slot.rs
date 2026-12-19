//! The records a lens is handed as claims to check (realm @nick/craft, node #874): every decision,
//! deferred question and project rule in force whose scope holds a changed file, each with the
//! changed files it holds and its history ([`super::history`]), read once after the recall and
//! kept in the run's prompt context; each lens prompt takes those of its own slice ([`block`]).

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::anchor::{Repo, today};
use super::apply::Scope;
use super::history::{self, History};
use super::matching::in_scope;
use super::{Memory, PriorDecision, RecordKind, priors, scope_parts};

mod block;
mod pathspec;
#[cfg(test)]
mod tests;

pub use block::{lens_block, lens_shown};
pub(in crate::memory) use block::{shows_reason_whole, shows_title_whole};
pub(crate) use pathspec::shows;

/// How the records' histories are read, in the repository their scope check ran in.
type Histories<'a> = dyn Fn(&Repo<'_>, &[&PriorDecision], &Scope) -> Vec<History> + 'a;

/// One record as the lenses are handed it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SlotRecord {
    pub id: String,
    pub kind: RecordKind,
    pub title: String,
    pub reason: String,
    pub scope: String,
    pub link: String,
    pub when: String,
    /// The lenses a rule names; '' for a rule of every lens and for any other record.
    pub lens: String,
    /// The changed files inside its scope.
    pub files: Vec<String>,
    pub history: History,
}

impl SlotRecord {
    /// Whether it is a project rule of the whole repository (scope `.`), which goes last.
    fn whole_rule(&self) -> bool {
        self.kind == RecordKind::Rule && scope_parts(&self.scope).is_empty()
    }
}

/// The records of a run the lenses are handed; none before the recall and in a state written
/// before it was kept.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Slot {
    pub records: Vec<SlotRecord>,
}

impl Slot {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// The record known by `id`.
    #[must_use]
    pub fn record(&self, id: &str) -> Option<&SlotRecord> {
        self.records.iter().find(|r| r.id == id)
    }
}

/// A lens's answer `schema` with `setAside` required: [] says nothing was set aside, never silence.
#[must_use]
pub fn requiring_set_aside(mut schema: Value) -> Value {
    if let Some(Value::Array(required)) = schema.get_mut("required") {
        required.push(Value::from("setAside"));
    }
    schema
}

/// Whether a record is handed to a lens: a decision, a question recording a deferral, a rule —
/// and none another record supersedes or answers.
fn handed(d: &PriorDecision, all: &[PriorDecision]) -> bool {
    let replaced = all.iter().flat_map(|o| &o.supersedes);
    let gone = replaced
        .into_iter()
        .any(|s| *s == d.id || d.stores.contains(s));
    !gone && (d.kind != RecordKind::Question || d.deferred)
}

impl Memory {
    /// The records whose scope holds one of the change's `files`, each with its history read by
    /// git in `repo`.
    #[must_use]
    pub fn slot(&self, repo: &Path, files: &[String]) -> Slot {
        self.slot_with(repo, files, &history::of_all)
    }

    /// [`Memory::slot`], each record's history read by `read` in the repository its scope check
    /// ran in.
    pub(in crate::memory) fn slot_with(
        &self,
        repo: &Path,
        files: &[String],
        read: &Histories<'_>,
    ) -> Slot {
        let ds: Vec<(&PriorDecision, Vec<String>)> = self
            .decisions
            .iter()
            .filter(|d| handed(d, &self.decisions))
            .map(|d| {
                let held = files.iter().filter(|f| in_scope(f, &d.scope)).cloned();
                (d, held.collect::<Vec<_>>())
            })
            .filter(|(_, held)| !held.is_empty())
            .collect();
        if ds.is_empty() {
            return Slot::default();
        }
        let refs: Vec<&PriorDecision> = ds.iter().map(|(d, _)| *d).collect();
        // One repository for both: the history reads the merges the scope check found.
        let repo = Repo::new(repo);
        let scope = priors::scope_check_in(&repo, &refs, &today());
        let histories = read(&repo, &refs, &scope);
        let records = ds
            .into_iter()
            .zip(histories)
            .map(|((d, files), history)| SlotRecord {
                id: d.id.clone(),
                kind: d.kind,
                title: d.title.clone(),
                reason: d.reason.clone(),
                scope: d.scope.clone(),
                link: d.link.clone(),
                when: d.when.clone(),
                lens: if d.kind == RecordKind::Rule {
                    d.lens.clone()
                } else {
                    String::new()
                },
                files,
                history,
            })
            .collect();
        Slot { records }
    }
}

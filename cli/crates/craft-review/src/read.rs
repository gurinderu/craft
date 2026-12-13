//! What a round read, kept for the round after it (realm @nick/craft, node #89): each lens task's
//! files as its profile was given them, the brief it judged by, its model and whether its read was
//! complete — its answer came, its dispatch left no hole and it read its rubric. The binary keeps
//! an entry as each lens task settles and files the round's read in `round.json`, with each file's
//! blob at the head read; a later round of the branch compares its own reads against it to say
//! what it would have skipped ([`shadow`]), and skips nothing.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::profile::Profile;
use crate::state::{RunState, Task, TaskKind, TaskState};

mod blobs;
mod filed;
pub mod shadow;
#[cfg(test)]
mod tests;

pub use filed::filed;
pub use shadow::Shadow;

/// One file a lens read: its path, its blob at the head read (empty: none there, a file the change
/// deleted, or git could not say) and the digest of the memory records over it the lens was
/// handed (empty: none).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReadFile {
    pub path: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub blob: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub memory: String,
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
    pub model: String,
    /// Its answer came and it read its rubric; [`filed`] clears it for a dispatch left a hole.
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
}

impl Reads {
    /// None read yet, under `shadow`.
    #[must_use]
    pub fn new(shadow: Shadow) -> Self {
        Self {
            entries: Vec::new(),
            shadow,
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty() && self.shadow.is_empty()
    }
}

/// A round's read, as its `round.json` carries it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Read {
    /// The head the round read and where its change started.
    pub head: String,
    pub merge_base: String,
    /// Tracked files differed from the head: the blobs do not name what the lenses read.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dirty: bool,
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

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The digest of what `lens` of `profile` is briefed by: the template its prompt is rendered from,
/// its brief with its refinements, its rubric skill and craft's version. Empty when the lens is not
/// the profile's or a content file is missing.
#[must_use]
pub fn brief_digest(profile: &Profile, lens: &str, craft_version: &str) -> String {
    let Some(spec) = profile.lens(lens) else {
        return String::new();
    };
    let template = if spec.metrics {
        Ok(spec.brief.clone())
    } else if lens == "negative-space" {
        crate::content::text("lens-negative-space")
    } else {
        crate::content::text("lens")
    };
    let (Ok(template), Ok(brief)) = (template, spec.brief_text()) else {
        return String::new();
    };
    let briefed = json!([template, brief, profile.rubric_of(lens), craft_version]);
    hex(&Sha256::digest(briefed.to_string().as_bytes()))
}

/// The digest of the memory records over `file` among those the lenses were handed; empty when
/// none holds it.
#[must_use]
pub fn memory_digest(slot: &crate::memory::Slot, file: &str) -> String {
    let mut held: Vec<_> = slot
        .records
        .iter()
        .filter(|r| r.files.iter().any(|f| f == file))
        .map(|r| {
            json!([
                r.id, r.kind, r.title, r.reason, r.scope, r.link, r.when, r.lens
            ])
        })
        .collect();
    if held.is_empty() {
        return String::new();
    }
    held.sort_by_key(ToString::to_string);
    hex(&Sha256::digest(json!(held).to_string().as_bytes()))
}

/// The model a task was asked for, as its token.
fn model_of(task: &Task) -> String {
    serde_json::to_value(task.model)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// The entries of one settled lens `task`: one per profile it carries, each with the files of that
/// profile's part it was given; none for a task of another kind.
fn entries_of(run: &RunState, task: &Task, profiles: &[Profile]) -> Vec<ReadEntry> {
    let Some((lens, members)) = task.kind.lens_members() else {
        return Vec::new();
    };
    let (round, slice) = if let TaskKind::Lens { round, slice, .. } = &task.kind {
        (*round, slice.clone().unwrap_or_default())
    } else {
        (0, String::new())
    };
    let answered = task.state == TaskState::Answered;
    let rubric = !crate::rubric_read::judged_without(&run.context, task, profiles);
    members
        .into_iter()
        .map(|p| {
            let part = Some(slice.as_str()).filter(|s| !s.is_empty());
            let files = crate::task_ledger::own_files(run, p, part);
            let profile = profiles.iter().find(|x| x.id == p);
            ReadEntry {
                profile: p.to_owned(),
                lens: lens.to_owned(),
                task: task.id.clone(),
                round,
                slice: slice.clone(),
                files: files
                    .into_iter()
                    .map(|path| ReadFile {
                        memory: memory_digest(&run.context.memory, &path),
                        path,
                        blob: String::new(),
                    })
                    .collect(),
                brief: profile.map_or_else(String::new, |pr| {
                    brief_digest(pr, lens, run.context.craft_version.as_deref().unwrap_or(""))
                }),
                model: model_of(task),
                complete: answered && rubric,
            }
        })
        .collect()
}

/// Keeps an entry for each lens task this submit settled (`before`, the ids pending before it).
pub(crate) fn keep(run: &mut RunState, before: &[String]) {
    let settled: Vec<Task> = craft_step::ledger::newly_settled(before, &run.tasks)
        .into_iter()
        .filter(|t| t.kind.lens_members().is_some())
        .cloned()
        .collect();
    if settled.is_empty() {
        return;
    }
    let Ok(profiles) = Profile::all() else {
        return;
    };
    let kept: BTreeSet<String> = run.read.entries.iter().map(|e| e.task.clone()).collect();
    for t in settled.iter().filter(|t| !kept.contains(&t.id)) {
        let entries = entries_of(run, t, &profiles);
        run.read.entries.extend(entries);
    }
}

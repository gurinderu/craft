//! The review's part of its run's task ledger (`craft_step::ledger`; realm @nick/craft, node
//! #892): each task a submit settled, a lens with the changed files it was given as its own and
//! their lines; and once the run is done, the tier each finding settled at, by the key its lens
//! raised it under ([`crate::rounds::key`]). A ledger that cannot be written is noted, never a
//! failed submit.

use std::collections::BTreeMap;
use std::path::Path;

use craft_step::ledger::{self, Extra, Line, Size, Verified};
use serde_json::Value;

use crate::state::{Phase, RunState, Task, TaskKind};

/// The ids of the tasks still waiting for their answers.
#[must_use]
pub(crate) fn pending(run: &RunState) -> Vec<String> {
    ledger::pending_ids(&run.tasks)
}

/// The changed files of `profile`'s part a lens was given: its slice's (`slice`), else the
/// profile's whole part.
pub(crate) fn own_files(run: &RunState, profile: &str, slice: Option<&str>) -> Vec<String> {
    let own = match slice {
        Some(key) => run
            .units
            .slices(profile)
            .iter()
            .find(|s| s.key == key)
            .map(|s| s.files.clone()),
        None => run
            .tracks
            .iter()
            .find(|t| t.profile == profile)
            .map(|t| t.files.clone()),
    };
    own.unwrap_or_default()
}

/// The changed files a lens task was given as its own: its slice's, else its profiles' whole
/// parts; `None` for a task of another kind.
fn files_of(run: &RunState, task: &Task) -> Option<Vec<String>> {
    let (_, members) = task.kind.lens_members()?;
    let slice = if let TaskKind::Lens { slice, .. } = &task.kind {
        slice.as_deref()
    } else {
        None
    };
    let mut files: Vec<String> = members
        .into_iter()
        .flat_map(|p| own_files(run, p, slice))
        .collect();
    files.sort();
    files.dedup();
    Some(files)
}

/// Each changed file's lines, counted by git once per submit; `None` when it could not count.
fn numstat(run: &RunState) -> Option<BTreeMap<String, u64>> {
    let top = crate::git::toplevel(Path::new(run.context.top())).ok()?;
    crate::size::lines_by_file(&top, run.diff.since()).ok()
}

/// The size of what `files` are, their lines summed as git counted them.
fn size_of(files: &[String], lines: Option<&BTreeMap<String, u64>>) -> Size {
    Size {
        files: u64::try_from(files.len()).unwrap_or(u64::MAX),
        lines: lines.map(|n| files.iter().filter_map(|f| n.get(f)).sum()),
    }
}

/// Writes a `settled` line for each task the submit settled (`before`, the ids pending before it).
pub(crate) fn settle(dir: &Path, run: &mut RunState, before: &[String]) {
    let settled = ledger::newly_settled(before, &run.tasks);
    let given: Vec<Option<Vec<String>>> = settled.iter().map(|t| files_of(run, t)).collect();
    let lines = given
        .iter()
        .any(Option::is_some)
        .then(|| numstat(run))
        .flatten();
    let key = |f: &Value| crate::rounds::key(f);
    let out: Vec<Line> = settled
        .iter()
        .zip(&given)
        .map(|(t, files)| {
            let size = files.as_deref().map(|f| size_of(f, lines.as_ref()));
            ledger::settled(t, &Extra { size, key: &key })
        })
        .collect();
    write(dir, run, &out);
}

/// Once the run is done, the tier each settled finding is at, by its key — and by the key it had
/// before a move to its symbol's line, and by the key of each finding a dedup or a roll-up folded
/// into it, so a lens's finding is counted by the one it settled as.
pub(crate) fn verified(dir: &Path, run: &mut RunState) {
    if run.phase != Phase::Done {
        return;
    }
    let line = Line::Verified(Verified {
        tiers: tiers(run),
        at_ms: ledger::now_ms(),
    });
    write(dir, run, &[line]);
}

/// Each settled finding's tier by every key it was raised under.
fn tiers(run: &RunState) -> BTreeMap<String, String> {
    let mut tiers = BTreeMap::new();
    for f in &run.settled {
        let Some(tier) = f.get("tier").and_then(Value::as_str) else {
            continue;
        };
        tiers.insert(crate::rounds::key(f), tier.to_owned());
        if let Some(was) = crate::anchor::moved_from(f) {
            let mut at = f.clone();
            if let Some(o) = at.as_object_mut() {
                o.insert("line".into(), Value::from(was));
            }
            tiers
                .entry(crate::rounds::key(&at))
                .or_insert_with(|| tier.to_owned());
        }
    }
    for from in run.folded_keys.keys() {
        if tiers.contains_key(from) {
            continue;
        }
        // Folded again by a later dedup: followed to the end, at most once per fold.
        let mut onto = run.folded_keys.get(from);
        for _ in 0..run.folded_keys.len() {
            match onto {
                Some(k) if !tiers.contains_key(k) => onto = run.folded_keys.get(k),
                _ => break,
            }
        }
        if let Some(tier) = onto.and_then(|k| tiers.get(k)).cloned() {
            tiers.insert(from.clone(), tier);
        }
    }
    tiers
}

fn write(dir: &Path, run: &mut RunState, lines: &[Line]) {
    if let Some(note) = ledger::unwritten(dir, lines) {
        craft_step::take::note(&mut run.notes, &[note]);
    }
}

#[cfg(test)]
#[path = "task_ledger_tests.rs"]
mod tests;

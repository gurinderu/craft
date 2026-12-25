//! A finished round's read as its `round.json` carries it: the entries the lens tasks left, each
//! file with its blob at the head read and each entry complete only when its dispatch left no
//! hole, beside the round's holes, what did not run, its coverage gaps and the lenses a light pass
//! cut.

use std::path::Path;

use super::{Read, ReadEntry, blobs};
use crate::state::RunState;

/// The read of the finished `run`, and the degraded note of the files git named no blob for, when
/// it failed to.
#[must_use]
pub fn filed(run: &RunState) -> (Read, Option<String>) {
    let mut entries = run.read.entries.clone();
    let paths: Vec<&str> = {
        let mut p: Vec<&str> = entries
            .iter()
            .flat_map(|e| e.files.iter().map(|f| f.path.as_str()))
            .collect();
        p.sort_unstable();
        p.dedup();
        p
    };
    let blobs = blobs::at(Path::new(run.context.top()), &run.diff.head, &paths);
    for e in &mut entries {
        e.complete = entry_complete(run, e);
        for f in &mut e.files {
            f.blob = blobs.by_path.get(&f.path).cloned().unwrap_or_default();
        }
    }
    let note = blobs.note();
    let read = Read {
        head: run.diff.head.clone(),
        since: match run.diff.since() {
            crate::git::Since::Commit(c) | crate::git::Since::MergeBase(c) => c.to_owned(),
        },
        at: day_of(run.chain.started_at_ms),
        dirty: run.diff.dirty,
        memory: Some(super::held::all(&run.memory)),
        memory_unread: unread(&run.memory.source),
        entries,
        holes: run
            .tracks
            .iter()
            .flat_map(|t| {
                let p = t.profile.clone();
                run.rounds
                    .holes_of(&t.profile)
                    .into_iter()
                    .map(move |(_, line)| format!("{p}: {line}"))
            })
            .collect(),
        not_run: run.not_run.clone(),
        capped: run.capped.clone(),
        light_skipped: run
            .tracks
            .iter()
            .flat_map(|t| {
                let skipped = t.plan.as_ref().map(|p| p.light_skipped.clone());
                let p = t.profile.clone();
                skipped
                    .unwrap_or_default()
                    .into_iter()
                    .map(move |l| format!("{p}:{l}"))
            })
            .collect(),
    };
    (read, note)
}

/// Why the recall did not read the memory store whole, as its source says; empty when it did, or
/// none was asked.
fn unread(s: &crate::memory::MemorySource) -> String {
    [
        &s.recall_died,
        &s.query_error,
        &s.truncated,
        &s.recall_degraded,
        &s.pinned_unavailable,
    ]
    .into_iter()
    .find_map(Option::clone)
    .unwrap_or_default()
}

/// Whether `e`'s dispatch left no hole and completed cleanly.
pub(crate) fn entry_complete(run: &RunState, e: &ReadEntry) -> bool {
    e.complete && !hole(run, e)
}

/// Whether `e`'s dispatch never returned.
fn hole(run: &RunState, e: &ReadEntry) -> bool {
    let slice = Some(e.slice.as_str()).filter(|s| !s.is_empty());
    run.rounds.left_hole(&e.profile, &e.lens, slice)
}

/// The UTC day of `ms` since the epoch, `YYYY-MM-DD`; empty for 0, a run that kept no start.
fn day_of(ms: u64) -> String {
    let Ok(ms) = i64::try_from(ms) else {
        return String::new();
    };
    if ms == 0 {
        return String::new();
    }
    craft_store::time::iso(ms)
        .get(..10)
        .unwrap_or_default()
        .to_owned()
}

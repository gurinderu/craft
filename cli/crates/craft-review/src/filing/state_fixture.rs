//! A review's state kept in a test's run directory, so the run's telemetry reads where it stands.

use std::path::Path;

use serde_json::json;

use crate::state::{self, RunState, STATE_VERSION};

/// A run in `phase` kept in `dir`, its report written when it is done.
pub(super) fn kept_state(dir: &Path, phase: &str) {
    let run: RunState = serde_json::from_value(json!({
        "version": STATE_VERSION,
        "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false,
                 "files": [], "stat": "", "log": ""},
        "tracks": [], "uncovered": [], "light": false, "phase": phase, "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": [], "degraded": [], "verdict": "Approve"
    }))
    .unwrap();
    state::save(dir, &run).unwrap();
    if phase == "done" {
        std::fs::write(state::report_path(dir), "# craft review\n").unwrap();
    }
}

/// The run in `dir` moved on by a step: its state committed as `step`'s save commits it, the mark
/// of a segment a resume set aside cleared (`step::save_and_next_with`).
pub(super) fn committed(dir: &Path) {
    let mut run = state::load(dir).unwrap();
    run.aside.clear();
    state::save(dir, &run).unwrap();
}

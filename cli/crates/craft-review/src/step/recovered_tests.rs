//! A recovery's stop mark is cleared by the save that commits the step moving the run on: no state
//! is saved with that step and the mark beside it.

use std::cell::RefCell;
use std::path::Path;

use craft_step::Aside;
use serde_json::json;

use super::{Said, save_and_next_with};
use crate::state::{self, RunState, STATE_VERSION, StateError};

fn marked() -> RunState {
    serde_json::from_value(json!({
        "version": STATE_VERSION,
        "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false,
                 "files": ["src/lib.rs"], "stat": "", "log": ""},
        "tracks": [], "light": false, "phase": "verify", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": [], "recoveredStop": true
    }))
    .unwrap()
}

#[test]
fn a_state_written_before_the_mark_reads_unmarked_and_keeps_its_shape() {
    let mut run = marked();
    run.recovered_stop = false;
    let text = serde_json::to_string(&run).unwrap();
    assert!(!text.contains("recoveredStop"), "{text}");
    let back: RunState = serde_json::from_str(&text).unwrap();
    assert!(!back.recovered_stop);
}

#[test]
fn the_save_that_commits_a_step_clears_the_mark() {
    let d = tempfile::tempdir().unwrap();
    let mut run = marked();
    state::save(d.path(), &run).unwrap();
    assert!(craft_step::recovered::marked(d.path()));
    let saved = RefCell::new(Vec::new());
    let save = |dir: &Path, s: &RunState| -> Result<(), StateError> {
        saved.borrow_mut().push(s.recovered_stop);
        state::save(dir, s)
    };
    drop(save_and_next_with(
        d.path(),
        &mut run,
        &Said::default(),
        Aside::default(),
        &save,
    ));
    assert_eq!(
        *saved.borrow(),
        [false],
        "one save, with the step and no mark"
    );
    assert!(!craft_step::recovered::marked(d.path()));
}

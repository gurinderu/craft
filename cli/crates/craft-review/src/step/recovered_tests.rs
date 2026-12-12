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
    run.recovered_stop = None;
    let text = serde_json::to_string(&run).unwrap();
    assert!(!text.contains("recoveredStop"), "{text}");
    let back: RunState = serde_json::from_str(&text).unwrap();
    assert!(back.recovered_stop.is_none());
}

#[test]
fn a_saved_mark_keeps_what_it_names_and_its_bytes() {
    let d = tempfile::tempdir().unwrap();
    let mut run = marked();
    run.recovered_stop = None;
    state::save(d.path(), &run).unwrap();
    let unmarked = std::fs::read(d.path().join("state.json")).unwrap();
    for cause in ["limit", "harness", "step"] {
        let set = craft_step::recovered::with_mark(&unmarked, cause)
            .unwrap()
            .into_owned();
        std::fs::write(d.path().join("state.json"), &set).unwrap();
        let read = state::load(d.path()).unwrap();
        state::save(d.path(), &read).unwrap();
        assert_eq!(
            std::fs::read(d.path().join("state.json")).unwrap(),
            set,
            "{cause}: saved again as it was read"
        );
        let mark = craft_step::recovered::read(d.path()).unwrap();
        assert_eq!(mark.cause(), Some(cause));
    }
}

#[test]
fn the_save_that_commits_a_step_clears_the_mark() {
    let d = tempfile::tempdir().unwrap();
    let mut run = marked();
    state::save(d.path(), &run).unwrap();
    assert!(craft_step::recovered::marked(d.path()));
    let saved = RefCell::new(Vec::new());
    let save = |dir: &Path, s: &RunState| -> Result<(), StateError> {
        saved.borrow_mut().push(s.recovered_stop.clone());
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
        [None],
        "one save, with the step and no mark"
    );
    assert!(!craft_step::recovered::marked(d.path()));
}

/// The mark of a segment a resume set aside goes with it: the step that moves the run commits
/// without it, and a state that never had one keeps its shape (realm @nick/craft, node #883).
#[test]
fn the_save_that_commits_a_step_clears_a_resume_s_set_aside_mark() {
    let d = tempfile::tempdir().unwrap();
    let mut run = marked();
    run.recovered_stop = None;
    assert!(!serde_json::to_string(&run).unwrap().contains("\"aside\""));
    run.aside = "segment".into();
    state::save(d.path(), &run).unwrap();
    let saved = RefCell::new(Vec::new());
    let save = |dir: &Path, s: &RunState| -> Result<(), StateError> {
        saved.borrow_mut().push(s.aside.clone());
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
        [String::new()],
        "committed without the mark"
    );
    assert!(state::load(d.path()).unwrap().aside.is_empty());
}

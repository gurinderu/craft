//! A note step queued behind the run's last submit: once that submit has finished the run, the
//! note keeps nothing in it and says the run is done.

use std::time::Duration;

use serde_json::json;

use super::{NoteArgs, noted};

#[test]
fn a_note_waiting_behind_the_submit_that_finishes_the_run_writes_nothing_and_says_it_is_done() {
    let d = tempfile::tempdir().unwrap();
    let run = d.path().to_owned();
    std::fs::write(run.join("state.json"), r#"{"phase": "lens"}"#).unwrap();
    let args = NoteArgs {
        run: run.clone(),
        degraded: vec!["a word kept late".into()],
        replaces: Vec::new(),
        observed: Some(
            json!({"round": 1, "tasks": [
                {"id": "a", "on": "named", "agent": "craft:rust-reviewer", "got": "empty"},
                {"id": "a", "on": "default", "agent": "craft:rust-reviewer"},
            ]})
            .to_string(),
        ),
    };
    // The run's last submit holds the run; the note step arrives meanwhile.
    let submit = craft_step::claude::lock::hold(&run).unwrap();
    let said = std::thread::scope(|s| {
        let note = s.spawn(|| noted(&args));
        std::thread::sleep(Duration::from_millis(200));
        std::fs::write(run.join("state.json"), r#"{"phase": "done"}"#).unwrap();
        drop(submit);
        note.join().unwrap()
    });
    let refused = said.unwrap_err().to_string();
    assert!(refused.contains("is done"), "{refused}");
    assert!(!craft_step::noted::file(&run).exists(), "no note kept");
    assert!(
        !craft_step::claude::observed::file(&run).exists(),
        "no observation kept"
    );
}

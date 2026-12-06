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
        aside: false,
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

/// A note set aside goes on while another process holds the run, writing beside it, never in the
/// files that holder's step rewrites; a run that is done takes nothing aside.
#[test]
fn a_note_set_aside_goes_on_while_another_holds_the_run_and_refuses_a_done_run() {
    let d = tempfile::tempdir().unwrap();
    let run = d.path().to_owned();
    std::fs::write(run.join("state.json"), r#"{"phase": "lens"}"#).unwrap();
    let args = NoteArgs {
        run: run.clone(),
        degraded: Vec::new(),
        replaces: Vec::new(),
        observed: Some(
            json!({"round": 2, "tasks": [
                {"id": "a", "on": "default", "agent": "craft:rust-reviewer", "got": "answered"},
            ]})
            .to_string(),
        ),
        aside: true,
    };
    let holder = craft_step::claude::lock::hold(&run).unwrap();
    let said = noted(&args).unwrap();
    drop(holder);
    let aside = said["aside"].as_array().unwrap();
    assert_eq!(aside.len(), 1, "{said}");
    assert!(
        aside[0].as_str().unwrap().contains("host-observed.aside-"),
        "{said}"
    );
    assert!(!craft_step::claude::observed::file(&run).exists());
    assert!(!craft_step::noted::file(&run).exists());
    std::fs::write(run.join("state.json"), r#"{"phase": "done"}"#).unwrap();
    let refused = noted(&args).unwrap_err().to_string();
    assert!(refused.contains("is done"), "{refused}");
}

/// The round a busy submit's driver set aside reaches the resume that takes the run's answers: its
/// state names the note the round's fallback gives, and nothing is left set aside.
#[test]
fn a_round_set_aside_while_the_run_was_held_reaches_the_resumed_triage_s_state() {
    let (dir, repo) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let run = dir.path().to_owned();
    crate::unfinished::tests::triage(&run, repo.path(), craft_triage::run::Phase::Validate, true);
    let holder = craft_step::claude::lock::hold(&run).unwrap();
    noted(&NoteArgs {
        run: run.clone(),
        degraded: Vec::new(),
        replaces: Vec::new(),
        observed: Some(
            json!({"round": 1, "tasks": [
                {"id": "a", "on": "named", "agent": "craft:rust-reviewer", "got": "empty"},
                {"id": "a", "on": "default", "agent": "craft:rust-reviewer", "got": "answered"},
            ]})
            .to_string(),
        ),
        aside: true,
    })
    .unwrap();
    drop(holder);
    crate::triage::submit_observed(&crate::triage::SubmitArgs {
        run: run.clone(),
        answers: None,
        degraded: Vec::new(),
        limit: None,
        resume: true,
        abandoned: Vec::new(),
        host_errors: Vec::new(),
        observed: None,
    })
    .unwrap();
    let state = craft_triage::state::load(&run).unwrap();
    assert!(
        state
            .degraded
            .iter()
            .any(|n| n.starts_with("round 1: 1 task(s) on `craft:rust-reviewer`")),
        "{:?}",
        state.degraded
    );
    assert_eq!(craft_step::noted::left(&run), None, "nothing left aside");
}

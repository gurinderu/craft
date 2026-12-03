//! A run its recovery fenced refuses a plain submit, under the run's lock, before anything is taken;
//! a `--resume` goes on and lifts the fence once its step committed, and one whose step failed
//! leaves it. A run moved past the stop its fence names: `moved`.

use std::cell::Cell;
use std::path::Path;

use anyhow::anyhow;
use serde_json::json;

use super::super::submit;
use super::{file, lift, mark};

fn fenced(run: &Path) {
    let held = craft_step::claude::lock::hold(run).unwrap();
    mark(&held, run).unwrap();
}

#[test]
fn a_plain_submit_of_a_fenced_run_is_refused_and_takes_nothing() {
    let d = tempfile::tempdir().unwrap();
    let run = d.path();
    fenced(run);
    for kind in ["review", "triage", "audit"] {
        let ran = Cell::new(false);
        let e = submit(
            run,
            kind,
            Some(r#"{"round": 1, "tasks": []}"#),
            false,
            |_| {
                ran.set(true);
                Ok(json!({}))
            },
        )
        .unwrap_err();
        assert!(!ran.get(), "no step runs on a fenced run");
        let said = format!("{e:#}");
        assert!(said.contains("was recovered as stopped"), "{said}");
        assert!(
            !said.contains("record is filed"),
            "no claim of the filing: {said}"
        );
        assert!(
            said.contains(&format!("craft {kind} submit --run '")),
            "{said}"
        );
        assert!(said.ends_with("' --resume`"), "{said}");
        assert!(file(run).exists(), "the fence stays");
    }
    assert!(
        craft_step::claude::observed::kept(run).is_empty(),
        "the refused submit kept none of its observations"
    );
}

#[test]
fn the_refusal_names_a_run_whose_path_holds_a_quote_whole_and_quoted() {
    let d = tempfile::tempdir().unwrap();
    let run = d.path().join("it's");
    std::fs::create_dir(&run).unwrap();
    fenced(&run);
    let e = submit(&run, "audit", None, false, |_| Ok(json!({}))).unwrap_err();
    let said = format!("{e:#}");
    let quoted = format!("{}/it'\\''s", d.path().display());
    assert!(
        said.ends_with(&format!(
            "continue it with `craft audit submit --run '{quoted}' --resume`"
        )),
        "{said}"
    );
}

#[test]
fn a_resume_goes_on_and_lifts_the_fence_once_its_step_committed() {
    let d = tempfile::tempdir().unwrap();
    let run = d.path();
    fenced(run);
    drop(submit(run, "review", None, true, |_| Err(anyhow!("refused"))).unwrap_err());
    assert!(file(run).exists(), "a resume whose step failed leaves it");
    submit(run, "review", None, true, |_| Ok(json!({}))).unwrap();
    assert!(!file(run).exists(), "lifted by the resume that committed");
    let ran = Cell::new(false);
    submit(run, "review", None, false, |_| {
        ran.set(true);
        Ok(json!({}))
    })
    .unwrap();
    assert!(
        ran.get(),
        "a plain submit goes on once the resume lifted it"
    );
}

#[test]
fn an_unfenced_run_takes_a_plain_submit() {
    let d = tempfile::tempdir().unwrap();
    let ran = Cell::new(false);
    submit(d.path(), "triage", None, false, |_| {
        ran.set(true);
        Ok(json!({}))
    })
    .unwrap();
    assert!(ran.get());
}

#[test]
fn a_fence_is_lifted_silently_when_gone_and_said_when_it_cannot_be() {
    let d = tempfile::tempdir().unwrap();
    let run = d.path();
    let held = craft_step::claude::lock::hold(run).unwrap();
    assert_eq!(lift(&held, run), None, "no fence: nothing to say");
    mark(&held, run).unwrap();
    assert_eq!(lift(&held, run), None, "lifted");
    assert!(!file(run).exists());
    std::fs::create_dir(file(run)).unwrap();
    let said = lift(&held, run).expect("a fence that cannot be removed is said");
    assert!(said.contains("was not lifted"), "{said}");
}

mod moved;

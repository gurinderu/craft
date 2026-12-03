//! A run whose state carries a recovery's stop mark refuses a plain submit, under the run's lock,
//! before anything is taken; a `--resume` goes on. How the mark is set: `mark`.

use std::cell::Cell;
use std::path::Path;

use serde_json::json;

use super::super::submit;

/// A state carrying the mark, as a recovery leaves it.
fn marked(run: &Path) {
    std::fs::write(
        run.join("state.json"),
        json!({"version": 1, "recoveredStop": true}).to_string(),
    )
    .unwrap();
}

#[test]
fn a_plain_submit_of_a_marked_run_is_refused_and_takes_nothing() {
    let d = tempfile::tempdir().unwrap();
    let run = d.path();
    marked(run);
    let state = std::fs::read(run.join("state.json")).unwrap();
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
        assert!(!ran.get(), "no step runs on a marked run");
        let said = format!("{e:#}");
        assert!(
            said.starts_with(&format!(
                "a recovery marked the run in {} stopped: ",
                run.display()
            )),
            "{said}"
        );
        assert!(
            !said.contains("record is filed"),
            "no claim of the filing: {said}"
        );
        assert!(
            said.contains(&format!("craft {kind} submit --run '")),
            "{said}"
        );
        assert!(said.ends_with("' --resume`"), "{said}");
    }
    assert_eq!(std::fs::read(run.join("state.json")).unwrap(), state);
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
    marked(&run);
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
fn a_resume_of_a_marked_run_goes_on() {
    let d = tempfile::tempdir().unwrap();
    marked(d.path());
    let ran = Cell::new(false);
    submit(d.path(), "review", None, true, |_| {
        ran.set(true);
        Ok(json!({}))
    })
    .unwrap();
    assert!(ran.get());
}

#[test]
fn an_unmarked_run_takes_a_plain_submit() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("state.json"), r#"{"recoveredStop": false}"#).unwrap();
    let ran = Cell::new(false);
    submit(d.path(), "triage", None, false, |_| {
        ran.set(true);
        Ok(json!({}))
    })
    .unwrap();
    assert!(ran.get());
}

mod mark;

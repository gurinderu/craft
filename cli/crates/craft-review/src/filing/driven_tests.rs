//! A record that did not land says how to file it again by the command that drives the run: the
//! binary's own for a run `craft review run` drives, the step protocol's for any other (realm
//! @nick/craft, node #856).

use std::path::Path;

use craft_step::stop::Driven;
use serde_json::{Value, json};

use super::tests::{Fake, finished_run, published, stopped_unfiled};
use super::*;
use crate::state::{self, RunState, STATE_VERSION};

fn driven() -> Driven {
    Driven {
        backend: "codex".into(),
        flags: vec![("--concurrency".into(), "2".into())],
        switches: Vec::new(),
    }
}

/// A run in `dir` whose state says `driven` drives it.
fn driven_run(dir: &Path, driven: &Driven) {
    let run: RunState = serde_json::from_value(json!({
        "version": STATE_VERSION,
        "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false,
                 "files": [], "stat": "", "log": ""},
        "tracks": [], "uncovered": [], "light": false, "phase": "lenses", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": [], "driven": driven
    }))
    .unwrap();
    state::save(dir, &run).unwrap();
}

/// The step protocol's resume of the run in `dir`.
fn protocol(dir: &Path) -> String {
    format!("craft review submit --run '{}' --resume", dir.display())
}

#[test]
fn a_stopped_parts_record_still_pending_names_the_command_that_drives_the_run() {
    let pending = |resume: &str| {
        format!(
            "1 stopped part(s) of this run still have no record — resume the run again (`{resume}`) to file them"
        )
    };
    let refused = || ("finalize", Err(WriteError::Store("disk full".into())));
    let run = tempfile::tempdir().unwrap();
    let w = Fake::answering(vec![refused(), refused(), refused()]);
    stopped_unfiled(run.path(), &w);
    assert_eq!(resuming(run.path(), &w)[1], pending(&protocol(run.path())));
    driven_run(run.path(), &driven());
    assert_eq!(
        resuming(run.path(), &w)[1],
        pending(&driven().command("review", run.path()))
    );
}

#[test]
fn a_publication_over_an_unfiled_record_names_the_command_that_drives_the_run() {
    let failed = || Ok(json!({"ok": false, "reason": "store unwritable", "file": ""}));
    let lost = |resume: &str| {
        json!([
            "the run record — store unwritable",
            format!(
                "the publication in the run record — the record itself is not filed: publish again once `{resume}` has filed it"
            )
        ])
    };
    let w = Fake::answering(vec![
        ("finalize", failed()),
        ("finalize", failed()),
        ("finalize", failed()),
    ]);
    let run = finished_run(&w);
    let said: Value = republished(run.path(), &published(), &w).unwrap();
    assert_eq!(said["lost"], lost(&protocol(run.path())));
    driven_run(run.path(), &driven());
    let said = republished(run.path(), &published(), &w).unwrap();
    assert_eq!(said["lost"], lost(&driven().command("review", run.path())));
}

#[test]
fn an_unfiled_note_names_the_command_that_drives_the_run() {
    let run = tempfile::tempdir().unwrap();
    driven_run(run.path(), &driven());
    // A finished run's record, which a resume files again (a stopped part's it does not).
    let filing = Filing {
        record: Record::Failed,
        finished: Some(json!({"done": true})),
        ..Filing::default()
    };
    let note = unfiled::note(run.path(), &filing, &["the run record — disk full".into()]);
    assert_eq!(
        note.as_deref(),
        Some(
            format!(
                "the run record is not filed — disk full: file it again with `{}`",
                driven().command("review", run.path())
            )
            .as_str()
        )
    );
}

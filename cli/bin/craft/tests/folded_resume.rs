//! A stopped run that files its telemetry goes on only by a resume, and a plain submit is refused
//! naming the command that drives it: the step protocol's own, or the binary's for a run `craft
//! review run` drives (realm @nick/craft, node #856).
#![cfg(unix)]

mod store_fixture;

use std::path::Path;

use serde_json::{Value, json};
use store_fixture::{started, submit};

/// What a plain submit of the stopped run in `run` is refused with.
fn refused(run: &Path, home: &Path, path: &str) -> String {
    let out = submit(run, home, path, &[]);
    assert!(!out.status.success());
    String::from_utf8_lossy(&out.stderr).trim().to_owned()
}

#[test]
fn a_plain_submit_of_a_stopped_recording_run_names_the_command_that_drives_it() {
    let tmp = tempfile::tempdir().unwrap();
    let (run, home, path, out) = started(tmp.path());
    assert!(out.status.success());
    let stopped = submit(&run, &home, &path, &["--limit", "usage limit"]);
    assert!(stopped.status.success());
    let said = |resume: &str| {
        format!(
            "craft: the run in {} stopped and files its telemetry by segment: resume it with `{resume}`",
            run.display()
        )
    };
    let protocol = format!("craft review submit --run '{}' --resume", run.display());
    assert_eq!(refused(&run, &home, &path), said(&protocol));
    let file = run.join("state.json");
    let mut state: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    state["driven"] = json!({"backend": "pi", "flags": [["--concurrency", "2"]]});
    std::fs::write(&file, state.to_string()).unwrap();
    let driven = format!(
        "craft review run --backend pi --run '{}' --concurrency '2'",
        run.display()
    );
    assert_eq!(refused(&run, &home, &path), said(&driven));
}

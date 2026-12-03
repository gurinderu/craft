//! A fence names where the run's state stood when it was recovered — the stop it is at, and when
//! it was written: while the run still stands there a plain submit is refused, and once a step has
//! saved it anew, its content changed or not — a resume whose lift did not happen, a host driver of
//! the binary's own that never reads the fence — the fence is stale, shed by the next plain submit,
//! which goes on.

use std::cell::Cell;
use std::path::Path;

use serde_json::{Value, json};

use super::super::super::{submit, submit_then};
use super::super::{file, mark};

/// The run's state saved as a step saves it: whole, through a rename, a moment after the last.
fn state(run: &Path, round: u32) {
    std::thread::sleep(std::time::Duration::from_millis(20));
    let tmp = run.join("state.json.tmp");
    std::fs::write(&tmp, json!({"round": round}).to_string()).unwrap();
    std::fs::rename(tmp, run.join("state.json")).unwrap();
}

fn fenced_at(run: &Path, round: u32) {
    state(run, round);
    let held = craft_step::claude::lock::hold(run).unwrap();
    mark(&held, run).unwrap();
}

/// Whether a plain submit on `run` went on to its step.
fn plain_goes_on(run: &Path) -> bool {
    let ran = Cell::new(false);
    let got = submit(run, "review", None, false, |_| {
        ran.set(true);
        Ok(json!({}))
    });
    assert_eq!(got.is_ok(), ran.get(), "{got:?}");
    ran.get()
}

#[test]
fn the_fence_names_the_stop_the_run_s_state_stands_at() {
    let d = tempfile::tempdir().unwrap();
    fenced_at(d.path(), 1);
    let fence: Value =
        serde_json::from_str(&std::fs::read_to_string(file(d.path())).unwrap()).unwrap();
    let stop = fence["at"]["stop"].as_str().unwrap();
    assert!(stop.contains("#unfinished-"), "{fence}");
    assert!(
        fence["at"]["written"]
            .as_str()
            .unwrap()
            .parse::<u128>()
            .is_ok(),
        "{fence}"
    );
    assert_eq!(fence["resume"], json!("go on with --resume"), "{fence}");
}

#[test]
fn a_fenced_run_that_has_not_moved_is_still_refused() {
    let d = tempfile::tempdir().unwrap();
    fenced_at(d.path(), 1);
    assert!(!plain_goes_on(d.path()));
    assert!(!plain_goes_on(d.path()), "a refused submit saves nothing");
    assert!(file(d.path()).exists(), "the fence stays");
}

#[test]
fn a_resume_that_committed_but_did_not_lift_the_fence_leaves_it_stale() {
    let d = tempfile::tempdir().unwrap();
    let run = d.path();
    fenced_at(run, 1);
    let lifted = Cell::new(false);
    submit_then(
        run,
        "review",
        None,
        true,
        |_| {
            // A resume that took no answer saves the state as it was.
            state(run, 1);
            Ok(json!({}))
        },
        |_, _| {
            lifted.set(true);
            Some("the run's stop fence was not lifted (gone wrong)".to_owned())
        },
        |_| {},
    )
    .unwrap();
    assert!(lifted.get() && file(run).exists(), "the lift failed");
    assert!(plain_goes_on(run), "the run moved past the stop it fenced");
    assert!(!file(run).exists(), "the stale fence is shed");
}

#[test]
fn a_run_a_driver_moved_on_without_reading_the_fence_takes_a_plain_submit() {
    let d = tempfile::tempdir().unwrap();
    fenced_at(d.path(), 1);
    // `craft <kind> run`'s own step, which neither checks nor lifts the fence.
    state(d.path(), 2);
    assert!(plain_goes_on(d.path()));
    assert!(!file(d.path()).exists(), "the stale fence is shed");
    assert!(plain_goes_on(d.path()));
}

#[test]
fn a_fence_that_cannot_be_read_refuses_until_a_resume_lifts_it() {
    let d = tempfile::tempdir().unwrap();
    state(d.path(), 1);
    std::fs::write(file(d.path()), "not a fence").unwrap();
    assert!(!plain_goes_on(d.path()));
    submit(d.path(), "review", None, true, |_| Ok(json!({}))).unwrap();
    assert!(plain_goes_on(d.path()));
    // One that cannot be read at all (a directory in its place) guards the run as well.
    std::fs::create_dir(file(d.path())).unwrap();
    assert!(!plain_goes_on(d.path()));
}

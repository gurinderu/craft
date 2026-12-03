//! `craft review submit` on a review its recovery stopped: a plain submit — the lost step's, still
//! on its way — is refused, nothing taken and nothing filed beside the INCOMPLETE record; a
//! `--resume` goes on and lifts the fence, and a fence its lift left behind refuses nothing once
//! the resume has saved the run.

use serde_json::{Value, json};

use super::{craft, ending, incomplete, review_started, run_craft};

#[test]
fn a_review_recovered_stopped_refuses_a_plain_submit_and_goes_on_by_resume() {
    let tmp = tempfile::tempdir().unwrap();
    let run = review_started(tmp.path());
    let got = ending(&["review", "recover", "--run", &run], tmp.path());
    assert_eq!(got["filed"]["filed"], Value::Bool(true), "{got}");
    let dir = std::path::Path::new(&run);
    let state = std::fs::read(dir.join("state.json")).unwrap();
    let records = || {
        std::fs::read_to_string(tmp.path().join(".craft/runs/index.jsonl"))
            .unwrap()
            .lines()
            .count()
    };
    let filed = records();
    let plain = run_craft(&["review", "submit", "--run", &run], tmp.path());
    let said = String::from_utf8_lossy(&plain.stderr);
    assert!(!plain.status.success(), "{said}");
    assert!(said.contains("was recovered as stopped"), "{said}");
    assert!(
        said.contains(&format!("`craft review submit --run '{run}' --resume`")),
        "the refusal names the review's own resume: {said}"
    );
    assert_eq!(
        std::fs::read(dir.join("state.json")).unwrap(),
        state,
        "nothing taken"
    );
    assert_eq!(records(), filed, "nothing filed");
    incomplete(tmp.path());
    let fence = dir.join("host-recovered-stop");
    let fenced = std::fs::read(&fence).unwrap();
    // A moment, so the resume's save is told from the recovery's on any clock.
    std::thread::sleep(std::time::Duration::from_millis(20));
    let resumed: Value = serde_json::from_str(&craft(
        &["review", "submit", "--run", &run, "--resume"],
        tmp.path(),
    ))
    .unwrap();
    assert_ne!(resumed["done"], json!(true), "{resumed}");
    assert!(!fence.exists(), "lifted");
    // The resume took no answer: the state's content stands as recovered. Its lift undone, as a
    // crash between its commit and its lift leaves it: the next plain submit goes on all the same.
    assert_eq!(std::fs::read(dir.join("state.json")).unwrap(), state);
    std::fs::write(&fence, fenced).unwrap();
    craft(&["review", "submit", "--run", &run], tmp.path());
    assert!(!fence.exists(), "the stale fence is shed");
}

//! `craft review submit` on a review its recovery stopped: a plain submit — the lost step's, still
//! on its way — is refused, nothing taken and nothing filed beside the INCOMPLETE record, also when
//! that record did not land; a `--resume` goes on, and its save clears the stop mark.

use craft_step::recovered::marked;
use serde_json::{Value, json};

use super::{craft, ending, incomplete, review_started, run_craft};

#[test]
fn a_review_recovered_stopped_refuses_a_plain_submit_and_goes_on_by_resume() {
    let tmp = tempfile::tempdir().unwrap();
    let run = review_started(tmp.path());
    let got = ending(&["review", "recover", "--run", &run], tmp.path());
    assert_eq!(got["filed"]["filed"], Value::Bool(true), "{got}");
    let dir = std::path::Path::new(&run);
    assert!(marked(dir), "the stop is marked in the run's state");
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
    assert!(said.contains("a recovery marked the run in "), "{said}");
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
    let resumed: Value = serde_json::from_str(&craft(
        &["review", "submit", "--run", &run, "--resume"],
        tmp.path(),
    ))
    .unwrap();
    assert_ne!(resumed["done"], json!(true), "{resumed}");
    assert!(!marked(dir), "cleared by the resume's own save");
    craft(&["review", "submit", "--run", &run], tmp.path());
}

#[test]
fn a_review_whose_incomplete_record_did_not_land_still_refuses_a_plain_submit() {
    let tmp = tempfile::tempdir().unwrap();
    let run = review_started(tmp.path());
    // The store cannot be written: the INCOMPLETE record fails, and the review keeps a note of it.
    let store = tmp.path().join(".craft/runs");
    std::fs::remove_dir_all(&store).unwrap();
    std::fs::write(&store, "not a directory\n").unwrap();
    let got = ending(&["review", "recover", "--run", &run], tmp.path());
    assert_eq!(got["filed"]["filed"], Value::Bool(false), "{got}");
    let state = std::fs::read_to_string(std::path::Path::new(&run).join("state.json")).unwrap();
    assert!(
        state.contains("record is not filed"),
        "the filing saved its note: {state}"
    );
    let plain = run_craft(&["review", "submit", "--run", &run], tmp.path());
    let said = String::from_utf8_lossy(&plain.stderr);
    assert!(!plain.status.success(), "{said}");
    assert!(said.contains("a recovery marked the run in "), "{said}");
}

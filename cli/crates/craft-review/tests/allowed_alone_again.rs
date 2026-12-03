//! The repository's own reviewers running alone under the reviewer's allowed list (realm
//! @nick/craft, node #844) that die whole again on the resume of their own stop: handed out once
//! more they would die on every resume, so the run ends INCOMPLETE, naming them and what they last
//! wrote. A lens round dying whole stops the run on each resume, as before.
#![expect(
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::allowed::{declare, died, start};
use common::{fixture, ids, small_run};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

const SAID: &str = "Agent type 'reviewer' not found";

/// Submits, every pending task dying saying `said`, until the run stops or is done: that step.
fn die_whole(run: &Path, mut s: Value, said: &str) -> Value {
    for _ in 0..5 {
        if s.get("stopped").is_some() || s["done"] == json!(true) {
            break;
        }
        let died_: Vec<String> = ids(&s).iter().map(|id| format!("{id}={said}")).collect();
        let died_: Vec<&str> = died_.iter().map(String::as_str).collect();
        s = died(run, &json!({}), &died_);
    }
    s
}

#[test]
fn reviewers_running_alone_that_die_again_on_the_resume_of_their_stop_end_the_run_incomplete() {
    let repo = fixture(true);
    declare(repo.path(), "reviewer");
    let out = tempfile::tempdir().unwrap();
    let session = repo.path().to_path_buf();
    let listed: &[&str] = &["general:correctness", "extra:reviewer"];
    let (run, s) = start(repo.path(), out.path(), Some(listed), |o| StartOptions {
        session: Some(session),
        ..o
    });
    assert_eq!(ids(&s), ["extra-0-reviewer"], "{s}");
    let s = die_whole(&run, s, SAID);
    assert_eq!(
        s["stopped"]["cause"],
        json!("deaths"),
        "first: resumable: {s}"
    );
    assert!(s["resume"].as_str().unwrap().contains("--resume"), "{s}");

    let s = step::submit(&run, None).unwrap();
    assert_eq!(ids(&s), ["extra-0-reviewer"], "resumed: handed out again");
    let s = die_whole(&run, s, SAID);
    assert!(s.get("stopped").is_none(), "second: no stop again: {s}");
    assert_eq!(
        (&s["done"], &s["verdict"]),
        (&json!(true), &json!("INCOMPLETE")),
        "{s}"
    );
    let report = std::fs::read_to_string(s["report"].as_str().unwrap()).unwrap();
    assert!(
        report.contains(&format!(
            "every agent dispatched in the round of the repository's own reviewers died with no answer; of 1 agent(s), 1 said `{SAID}`, again on the resume of its stop (reviewer)"
        )),
        "{report}"
    );
}

#[test]
fn without_a_list_a_lens_round_dying_again_on_its_resume_stops_the_run_again() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let (run, s) = small_run(repo.path(), out.path());
    let s = die_whole(&run, s, "boom");
    assert_eq!(s["stopped"]["cause"], json!("deaths"), "{s}");
    let s = step::submit(&run, None).unwrap();
    let s = die_whole(&run, s, "boom");
    assert_eq!(s["stopped"]["cause"], json!("deaths"), "stopped again: {s}");
    assert!(s["resume"].as_str().unwrap().contains("--resume"), "{s}");
}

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
use common::{fixture, ids, lens, small_run, submit, titled};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

/// What the agent of the task `id` last wrote: that the host lacks its agent type.
fn lacked(id: &str) -> String {
    let agent = id.rsplit('-').next().unwrap_or(id);
    format!("Agent type '{agent}' not found")
}

/// Submits, every pending task dying saying what `said` makes of its id, until the run stops or is
/// done: that step.
fn die_whole(run: &Path, mut s: Value, said: fn(&str) -> String) -> Value {
    for _ in 0..5 {
        if s.get("stopped").is_some() || s["done"] == json!(true) {
            break;
        }
        let died_: Vec<String> = ids(&s)
            .iter()
            .map(|id| format!("{id}={}", said(id)))
            .collect();
        let died_: Vec<&str> = died_.iter().map(String::as_str).collect();
        s = died(run, &json!({}), &died_);
    }
    s
}

#[test]
fn reviewers_running_alone_that_die_again_on_the_resume_of_their_stop_end_the_run_incomplete() {
    let repo = fixture(true);
    declare(repo.path(), "alpha");
    declare(repo.path(), "beta");
    let out = tempfile::tempdir().unwrap();
    let session = repo.path().to_path_buf();
    let listed: &[&str] = &["general:correctness", "extra:alpha", "extra:beta"];
    let (run, s) = start(repo.path(), out.path(), Some(listed), |o| StartOptions {
        session: Some(session),
        ..o
    });
    assert_eq!(ids(&s), ["extra-0-alpha", "extra-1-beta"], "{s}");
    let s = die_whole(&run, s, lacked);
    assert_eq!(
        s["stopped"]["cause"],
        json!("deaths"),
        "first: resumable: {s}"
    );
    assert!(s["resume"].as_str().unwrap().contains("--resume"), "{s}");

    let s = step::submit(&run, None).unwrap();
    assert_eq!(
        ids(&s),
        ["extra-0-alpha", "extra-1-beta"],
        "resumed: handed out again"
    );
    let s = die_whole(&run, s, lacked);
    assert!(s.get("stopped").is_none(), "second: no stop again: {s}");
    assert_eq!(
        (&s["done"], &s["verdict"]),
        (&json!(true), &json!("INCOMPLETE")),
        "{s}"
    );
    let report = std::fs::read_to_string(s["report"].as_str().unwrap()).unwrap();
    let line = "every agent dispatched in the round of the repository's own reviewers died with no answer; of 2 agent(s), 1 said `Agent type 'alpha' not found`, 1 said `Agent type 'beta' not found`, again on the resume of its stop (alpha, beta)";
    assert!(report.contains(line), "{report}");
    assert_eq!(
        report.matches("again on the resume of its stop").count(),
        1,
        "{report}"
    );
}

fn boom(_: &str) -> String {
    "boom".to_owned()
}

#[test]
fn without_a_list_a_lens_round_dying_again_on_its_resume_stops_the_run_again() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let (run, s) = small_run(repo.path(), out.path());
    let s = die_whole(&run, s, boom);
    assert_eq!(s["stopped"]["cause"], json!("deaths"), "{s}");
    let s = step::submit(&run, None).unwrap();
    let s = die_whole(&run, s, boom);
    assert_eq!(s["stopped"]["cause"], json!("deaths"), "stopped again: {s}");
    assert!(s["resume"].as_str().unwrap().contains("--resume"), "{s}");
}

#[test]
fn a_later_round_dying_whole_after_the_alone_round_stopped_and_answered_stops_the_run_again() {
    let repo = fixture(true);
    declare(repo.path(), "reviewer");
    let out = tempfile::tempdir().unwrap();
    let session = repo.path().to_path_buf();
    let (run, s) = start(repo.path(), out.path(), Some(&["extra:reviewer"]), |o| {
        StartOptions {
            session: Some(session),
            ..o
        }
    });
    assert_eq!(ids(&s), ["extra-0-reviewer"], "{s}");
    let s = die_whole(&run, s, lacked);
    assert_eq!(s["stopped"]["cause"], json!("deaths"), "{s}");
    let s = step::submit(&run, None).unwrap();
    assert_eq!(ids(&s), ["extra-0-reviewer"], "resumed: {s}");
    let found = [titled("Medium", 1, "f returns 1 where callers need 2")];
    let s = submit(&run, json!({"extra-0-reviewer": lens("x", &found)}));
    assert!(
        ids(&s).iter().all(|id| id.starts_with("verify")),
        "the verification follows: {s}"
    );
    let s = die_whole(&run, s, boom);
    assert_eq!(
        s["stopped"]["cause"],
        json!("deaths"),
        "the verification's death stops the run: {s}"
    );
    assert!(s["resume"].as_str().unwrap().contains("--resume"), "{s}");
}

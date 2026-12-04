//! The repository's own reviewers the reviewer's allowed list names, running alone when no part has
//! a lens (realm @nick/craft, node #844), that die: when every one dies the run stops as a dead lens
//! round stops, resumable, naming what they last wrote; when some answer, the dead ones are said not
//! run with what they last wrote, a coverage gap. A listed name the project does not declare is
//! never handed out, one the run names too included.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::{Path, PathBuf};

use common::allowed::{declare, start};
use common::{fixture, ids, lens, submit, verdict};
use craft_review::step::{self, Said, StartOptions};
use serde_json::{Map, Value, json};

/// A run over a Rust change no listed lens reads, in a project declaring `declared`, under
/// `general:correctness` and `listed`, the run naming `named`: its directory and the start's step.
fn alone(
    out: &Path,
    listed: &[&str],
    declared: &[&str],
    named: Option<&str>,
) -> (tempfile::TempDir, PathBuf, Value) {
    let repo = fixture(true);
    for d in declared {
        declare(repo.path(), d);
    }
    let session = repo.path().to_path_buf();
    let mut all = vec!["general:correctness"];
    all.extend(listed);
    let (run, s) = start(repo.path(), out, Some(&all), |o| StartOptions {
        session: Some(session),
        extra_lenses: named.map(str::to_owned),
        ..o
    });
    (repo, run, s)
}

/// One submit answering `given`, each of `died` saying what its agent last wrote.
fn died(run: &Path, given: &Value, died: &[&str]) -> Value {
    let died: Vec<String> = died.iter().map(|d| (*d).to_owned()).collect();
    step::submit_with(
        run,
        given.as_object(),
        &Said {
            died: &died,
            ..Said::default()
        },
    )
    .unwrap()
}

/// The run to its end, every task answered with nothing.
fn to_the_end(run: &Path, mut s: Value) -> Value {
    while s.get("done") == Some(&json!(false)) {
        let all: Map<String, Value> = ids(&s)
            .into_iter()
            .map(|id| {
                let a = if id.starts_with("verify-") {
                    verdict(false)
                } else {
                    lens("x", &[])
                };
                (id, a)
            })
            .collect();
        s = submit(run, Value::Object(all));
    }
    s
}

fn report(s: &Value) -> String {
    std::fs::read_to_string(s["report"].as_str().unwrap()).unwrap()
}

const SAID: &str = "Agent type 'reviewer' not found";

#[test]
fn every_reviewer_running_alone_that_dies_stops_the_run_resumable() {
    let out = tempfile::tempdir().unwrap();
    let (_repo, run, s) = alone(out.path(), &["extra:reviewer"], &["reviewer"], None);
    assert_eq!(ids(&s), ["extra-0-reviewer"], "{s}");
    let mut s = s;
    for _ in 0..5 {
        if s.get("stopped").is_some() || s["done"] == json!(true) {
            break;
        }
        s = died(&run, &json!({}), &[&format!("extra-0-reviewer={SAID}")]);
    }
    assert_eq!(
        (&s["stopped"]["cause"], &s["verdict"]),
        (&json!("deaths"), &json!("INCOMPLETE")),
        "{s}"
    );
    let line = s["line"].as_str().unwrap();
    assert!(
        line.contains(&format!(
            "stopped: every agent dispatched in the round of the repository's own reviewers died with no answer; of 1 agent(s), 1 said `{SAID}`. Resume"
        )) && !line.contains("lens round 0"),
        "{line}"
    );
    assert!(s["resume"].as_str().unwrap().contains("--resume"), "{s}");
    assert!(report(&s).contains(SAID), "{}", report(&s));

    let s = step::submit(&run, None).unwrap();
    assert_eq!(ids(&s), ["extra-0-reviewer"], "resumed: handed out again");
    let s = submit(&run, json!({"extra-0-reviewer": lens("x", &[])}));
    let done = to_the_end(&run, s);
    assert_eq!(done["verdict"], json!("Warning"), "{done}");
    assert!(
        report(&done).contains("Ran: reviewer."),
        "{}",
        report(&done)
    );
}

#[test]
fn a_reviewer_running_alone_that_dies_beside_one_that_answers_is_said_with_what_it_wrote() {
    let out = tempfile::tempdir().unwrap();
    let (_repo, run, s) = alone(out.path(), &["extra:a", "extra:b"], &["a", "b"], None);
    assert_eq!(ids(&s), ["extra-0-a", "extra-1-b"], "{s}");
    let mut s = died(
        &run,
        &json!({"extra-0-a": lens("x", &[])}),
        &["extra-1-b=boom: the agent crashed"],
    );
    for _ in 0..5 {
        if s.get("stopped").is_some()
            || s["done"] == json!(true)
            || !ids(&s).contains(&"extra-1-b".to_owned())
        {
            break;
        }
        s = died(&run, &json!({}), &["extra-1-b=boom: the agent crashed"]);
    }
    assert!(s.get("stopped").is_none(), "{s}");
    let done = to_the_end(&run, s);
    assert_eq!(done["verdict"], json!("Warning"), "{done}");
    let report = report(&done);
    assert!(
        report.contains("Ran: a.")
            && report.contains("extra lens b the reviewer's allowed list names — returned nothing")
            && report.contains("it last wrote `boom: the agent crashed`"),
        "{report}"
    );
}

#[test]
fn a_reviewer_the_run_names_too_that_the_project_lacks_is_never_handed_out() {
    let out = tempfile::tempdir().unwrap();
    let (_repo, run, s) = alone(out.path(), &["extra:reviewer"], &[], Some("reviewer"));
    // Nothing else to run: the start is the finished step, no reviewer handed out.
    assert_eq!(s["done"], json!(true), "{s}");
    let done = to_the_end(&run, s);
    assert_eq!(done["verdict"], json!("Warning"), "{done}");
    let report = report(&done);
    assert!(
        report.contains("extra lens reviewer the reviewer's allowed list names — no agent file `reviewer` under .claude/agents"),
        "{report}"
    );
    // The section says it too, though no reviewer was handed out.
    assert!(
        report.contains("## Extra lenses\nChosen: named by the reviewer's allowed list.\nRan: none.\n- \u{26a0}\u{fe0f} coverage gap: reviewer -- no agent file `reviewer` under .claude/agents; its review did not happen."),
        "{report}"
    );
}

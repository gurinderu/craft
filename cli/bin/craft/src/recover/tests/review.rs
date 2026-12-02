//! A review's lost step recovered from its full status: a run the binary ended ends as it left it,
//! its record filed again when it did not land; one it finished with no step kept is unrecorded;
//! one it did not finish stops where it stands, the cause what the driver saw; a status that
//! cannot be read leaves completion unknown and files nothing (realm @nick/craft, node #731).

use std::cell::RefCell;
use std::path::Path;

use anyhow::{Result, anyhow};
use craft_review::filing::{Call, WriteError, Writer};
use serde_json::{Value, json};

use super::super::reviewed::{Binary, ended};
use super::super::{RecoverArgs, ReviewRecoverArgs};

/// The binary's answers, and what it was asked.
#[derive(Default)]
pub(super) struct Fake {
    pub(super) status: Option<Value>,
    /// Each brief status in turn; none left, it cannot be read.
    pub(super) briefs: RefCell<Vec<Value>>,
    pub(super) refiled: Option<Value>,
    pub(super) asked: RefCell<Vec<&'static str>>,
}

impl Binary for Fake {
    fn status(&self, _: &Path) -> Result<Value> {
        self.asked.borrow_mut().push("status");
        self.status
            .clone()
            .ok_or_else(|| anyhow!("reading the run state: gone"))
    }

    fn brief(&self, _: &Path) -> Result<Value> {
        self.asked.borrow_mut().push("brief");
        let mut briefs = self.briefs.borrow_mut();
        (!briefs.is_empty())
            .then(|| briefs.remove(0))
            .ok_or_else(|| anyhow!("reading the run state: gone"))
    }

    fn refile(&self, _: &Path) -> Option<Value> {
        self.asked.borrow_mut().push("refile");
        self.refiled.clone()
    }
}

/// A writer that must not be asked: nothing is filed.
pub(super) struct Unasked;

impl Writer for Unasked {
    #[expect(
        clippy::panic_in_result_fn,
        reason = "a write that must not happen fails the test where it is asked"
    )]
    fn write(&self, call: &Call<'_>) -> Result<Value, WriteError> {
        panic!("nothing is filed, but {} was", call.command)
    }
}

pub(super) fn args(harness: bool, limit: Option<&str>, brief: bool) -> ReviewRecoverArgs {
    ReviewRecoverArgs {
        lost: RecoverArgs {
            run: "/tmp/run-r".into(),
            harness,
            limit: limit.map(str::to_owned),
            output_tokens: None,
        },
        agents: None,
        output_tokens_scope: None,
        brief,
        paging: crate::paged::Paging::default(),
    }
}

fn finished(record: &str) -> Value {
    json!({"run": "/tmp/run-r", "done": true, "verdict": "Block", "report": "/tmp/run-r/report.md",
        "ledger": [{"title": "x"}], "filing": {"record": record}})
}

fn status(done: bool, record: &str, kept: Option<&Value>) -> Value {
    json!({"run": "/tmp/run-r", "done": done, "phase": if done { "done" } else { "verify" },
        "round": 2, "verdict": "Block", "report": "/tmp/run-r/report.md",
        "filing": {"record": record, "finished": kept}})
}

#[test]
fn a_run_the_binary_finished_and_filed_ends_as_it_left_it_with_nothing_refiled() {
    let f = Fake {
        status: Some(status(true, "filed", Some(&finished("filed")))),
        ..Fake::default()
    };
    let got = ended(&args(false, Some("weekly"), false), &f, &Unasked).unwrap();
    assert_eq!(got["ending"], json!("finished"), "{got}");
    assert_eq!(got["step"]["verdict"], json!("Block"));
    assert!(
        got["step"].get("ledger").is_none(),
        "printed for the host: {got}"
    );
    assert_eq!(got["run"], json!("/tmp/run-r"));
    assert_eq!(*f.asked.borrow(), ["status"]);
}

#[test]
fn a_finished_run_whose_record_did_not_land_is_refiled_and_ends_as_the_refile_left_it() {
    for (refiled, verdict) in [
        (Some(json!({"done": true, "verdict": "Refiled"})), "Refiled"),
        (Some(json!({"done": false, "tasks": []})), "Block"),
        (None, "Block"),
    ] {
        let f = Fake {
            status: Some(status(true, "failed", Some(&finished("failed")))),
            refiled,
            ..Fake::default()
        };
        let got = ended(&args(false, None, false), &f, &Unasked).unwrap();
        assert_eq!(got["step"]["verdict"], json!(verdict), "{got}");
        assert_eq!(*f.asked.borrow(), ["status", "refile"]);
    }
}

#[test]
fn a_held_stop_is_never_refiled() {
    let f = Fake {
        status: Some(status(false, "none", Some(&finished("none")))),
        ..Fake::default()
    };
    let got = ended(&args(false, None, false), &f, &Unasked).unwrap();
    assert_eq!(got["ending"], json!("finished"), "{got}");
    assert_eq!(*f.asked.borrow(), ["status"]);
}

#[test]
fn a_finished_run_that_kept_no_step_is_unrecorded_and_files_nothing() {
    let f = Fake {
        status: Some(status(true, "none", None)),
        ..Fake::default()
    };
    let got = ended(&args(false, None, false), &f, &Unasked).unwrap();
    assert_eq!(
        (&got["ending"], &got["verdict"], &got["report"]),
        (
            &json!("unrecorded"),
            &json!("Block"),
            &json!("/tmp/run-r/report.md")
        )
    );
}

#[test]
fn a_status_that_cannot_be_read_leaves_completion_unknown_and_files_nothing() {
    for (harness, limit, cause) in [
        (false, None, "step"),
        (false, Some("weekly"), "limit"),
        (true, Some("weekly"), "harness"),
    ] {
        for brief in [false, true] {
            let got = ended(&args(harness, limit, brief), &Fake::default(), &Unasked).unwrap();
            assert_eq!(
                (&got["ending"], &got["cause"]),
                (&json!("unknown"), &json!(cause)),
                "{got}"
            );
            let failure = got["failure"].as_str().unwrap();
            assert!(failure.contains("reading the run state: gone"), "{got}");
        }
    }
}

#[test]
fn a_run_the_binary_did_not_finish_stops_where_it_stands_and_is_filed_for_its_cause() {
    for (harness, limit, cause) in [
        (false, None, "step"),
        (false, Some("weekly"), "limit"),
        (true, Some("weekly"), "harness"),
    ] {
        for record in [None, Some(json!({"phase": "verify", "round": 2}))] {
            let f = Fake {
                status: Some(
                    record
                        .clone()
                        .unwrap_or_else(|| status(false, "none", None)),
                ),
                ..Fake::default()
            };
            let got = ended(&args(harness, limit, false), &f, &Unasked).unwrap();
            assert_eq!(
                (
                    &got["ending"],
                    &got["cause"],
                    &got["standing"],
                    &got["phase"]
                ),
                (
                    &json!("stopped"),
                    &json!(cause),
                    &json!("round 2, phase verify"),
                    &json!("verify")
                ),
                "{got}"
            );
            // No state.json under the fake run: the filing says the record lost, never silently.
            let lost = got["filed"]["lost"][0].as_str().unwrap();
            assert!(lost.starts_with("the run record — "), "{got}");
        }
    }
}

#[test]
fn a_standing_names_only_the_round_and_phase_the_status_reports() {
    use super::super::review::standing;
    assert_eq!(standing(&json!({"round": 0, "phase": ""})), "");
    assert_eq!(standing(&json!({"round": 3})), "round 3");
    assert_eq!(standing(&json!({"phase": "dedup"})), "phase dedup");
    assert_eq!(standing(&json!({"phase": "x\u{7}"})), "");
    assert_eq!(standing(&json!({"phase": "p".repeat(61)})), "");
    assert_eq!(
        standing(&json!({"phase": "p".repeat(60)})),
        format!("phase {}", "p".repeat(60))
    );
}

mod brief;

//! A review's lost step recovered from its full status: a run the binary ended ends as it left it,
//! its record filed again when it did not land; one it finished with no step kept is unrecorded;
//! one it did not finish stops where it stands, the cause what the driver saw; a status that
//! cannot be read leaves completion unknown and files nothing (realm @nick/craft, node #731).

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use anyhow::{Result, anyhow};
use craft_review::filing::{Call, WriteError, Writer};
use craft_step::claude::lock::Held;
use serde_json::{Value, json};

use super::super::reviewed::{Binary, ended};
use super::super::{RecoverArgs, ReviewRecoverArgs};

/// The binary's answers, and what it was asked.
#[derive(Default)]
pub(super) struct Fake {
    pub(super) status: Option<Value>,
    /// Each brief status in turn; none left, it cannot be read.
    pub(super) briefs: RefCell<Vec<Value>>,
    /// What the refile printed; none, it failed.
    pub(super) refiled: Option<Value>,
    /// The run's lock cannot be had.
    pub(super) locked: bool,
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

    fn refile(&self, _: &Path) -> Result<Value> {
        self.asked.borrow_mut().push("refile");
        self.refiled
            .clone()
            .ok_or_else(|| anyhow!("the store is down"))
    }

    fn hold(&self, run: &Path) -> Result<Held> {
        self.asked.borrow_mut().push("hold");
        if self.locked {
            return Err(anyhow!("another step held it for over 45s"));
        }
        Ok(craft_step::claude::lock::hold(run)?)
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

thread_local! {
    /// The run directory of this thread's tests: a directory of its own that holds no run.
    static NOWHERE: tempfile::TempDir = tempfile::tempdir().unwrap();
}

/// This thread's run directory, which holds no run.
pub(super) fn nowhere() -> PathBuf {
    NOWHERE.with(|d| d.path().to_path_buf())
}

pub(super) fn args(harness: bool, limit: Option<&str>, brief: bool) -> ReviewRecoverArgs {
    ReviewRecoverArgs {
        lost: RecoverArgs {
            run: nowhere(),
            harness,
            limit: limit.map(str::to_owned),
            output_tokens: None,
        },
        agents: None,
        output_tokens_scope: None,
        brief,
        paging: crate::paged::Paging::default(),
        record_root: None,
    }
}

pub(super) fn finished(record: &str) -> Value {
    json!({"run": "/tmp/run-r", "done": true, "verdict": "Block", "report": "/tmp/run-r/report.md",
        "ledger": [{"title": "x"}], "filing": {"record": record}})
}

pub(super) fn status(done: bool, record: &str, kept: Option<&Value>) -> Value {
    json!({"run": "/tmp/run-r", "done": done, "phase": if done { "done" } else { "verify" },
        "round": 2, "verdict": "Block", "report": "/tmp/run-r/report.md",
        "filing": {"record": record, "finished": kept}})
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

#[test]
fn a_run_whose_lock_cannot_be_had_is_unknown_and_nothing_is_read_or_filed() {
    for brief in [false, true] {
        let f = Fake {
            status: Some(status(false, "none", None)),
            briefs: vec![json!({"done": false})].into(),
            locked: true,
            ..Fake::default()
        };
        let got = ended(&args(false, Some("weekly"), brief), &f, &Unasked, None).unwrap();
        assert_eq!(
            (&got["ending"], &got["cause"]),
            (&json!("unknown"), &json!("limit")),
            "{got}"
        );
        assert_eq!(got["failed"], json!("lock"), "{got}");
        assert!(got["failure"].as_str().unwrap().contains("45s"), "{got}");
        assert_eq!(*f.asked.borrow(), ["hold"]);
    }
}

mod brief;
mod finished;
mod lock;
mod stopped;

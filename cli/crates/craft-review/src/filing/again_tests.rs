//! A stopped segment's INCOMPLETE record filed again: sent when never attempted, sent again as a
//! retry when its last attempt failed, never sent once filed or for a segment the binary ended.

use std::cell::{Cell, RefCell};

use serde_json::{Value, json};

use super::{Again, Call, Ctx, Record, WriteError, Writer, open, unfinished, unfinished_again};

/// Keeps each record request and answers it landed, or failed while `down` is set.
#[derive(Default)]
struct Store {
    down: Cell<bool>,
    records: RefCell<Vec<Value>>,
}

impl Writer for Store {
    fn write(&self, call: &Call<'_>) -> Result<Value, WriteError> {
        if call.command == "finalize" {
            self.records.borrow_mut().push(call.request.clone());
        }
        if self.down.get() {
            return Err(WriteError::Broken("the store is down".into()));
        }
        Ok(json!({"ok": true, "reason": "", "file": "/store/r.json", "runDir": "/store/d"}))
    }
}

fn opened(run: &std::path::Path, w: &Store) {
    let ctx = Ctx {
        repo: "/r".into(),
        root: Some("/plugin".into()),
        craft_version: "0.62.0".into(),
        ..Ctx::default()
    };
    let step = json!({"run": "/run", "done": false, "tasks": [], "phase": "verify"});
    open(run, ctx, "", &step, w);
}

fn record_of(run: &std::path::Path) -> Record {
    super::kept::load(run).unwrap().record
}

#[test]
fn a_stop_whose_record_failed_is_sent_again_as_a_retry_then_left_alone() {
    let run = tempfile::tempdir().unwrap();
    let w = Store::default();
    opened(run.path(), &w);
    w.down.set(true);
    let lost = unfinished(run.path(), &["stopped"], &w).unwrap();
    assert_eq!(lost.len(), 1, "{lost:?}");
    assert_eq!(record_of(run.path()), Record::Failed);
    assert_eq!(
        unfinished(run.path(), &["stopped"], &w),
        None,
        "the stop's own filing files a segment once"
    );
    let failed = unfinished_again(run.path(), &["stopped"], &w);
    assert!(
        matches!(&failed, Again::Failed(l) if l.iter().any(|l| l.contains("the store is down"))),
        "{failed:?}"
    );
    w.down.set(false);
    assert_eq!(
        unfinished_again(run.path(), &["stopped"], &w),
        Again::Landed(Vec::new())
    );
    assert_eq!(record_of(run.path()), Record::Filed);
    let records = w.records.borrow();
    let retries: Vec<&Value> = records.iter().map(|r| &r["retry"]).collect();
    assert_eq!(retries, [&json!(false), &json!(true), &json!(true)]);
    assert!(
        records.iter().all(|r| r["step"] == records[0]["step"]),
        "every attempt sends the same record: {records:?}"
    );
    drop(records);
    assert_eq!(
        unfinished_again(run.path(), &["stopped"], &w),
        Again::FiledAlready
    );
    assert_eq!(w.records.borrow().len(), 3, "nothing sent once it is filed");
}

#[test]
fn a_stop_never_attempted_is_filed_at_once() {
    let run = tempfile::tempdir().unwrap();
    let w = Store::default();
    opened(run.path(), &w);
    assert_eq!(
        unfinished_again(run.path(), &["stopped"], &w),
        Again::Landed(Vec::new())
    );
    assert_eq!(w.records.borrow()[0]["retry"], json!(false));
}

#[test]
fn a_segment_the_binary_ended_or_a_run_with_no_telemetry_sends_nothing() {
    let run = tempfile::tempdir().unwrap();
    let w = Store::default();
    assert_eq!(unfinished_again(run.path(), &["x"], &w), Again::NoRecord);
    let ended = json!({"run": "/run", "done": true, "verdict": "Approve", "findings": []});
    let ctx = Ctx {
        repo: "/r".into(),
        root: Some("/plugin".into()),
        ..Ctx::default()
    };
    w.down.set(true);
    open(run.path(), ctx, "", &ended, &w);
    assert_eq!(record_of(run.path()), Record::Failed);
    w.down.set(false);
    let sent = w.records.borrow().len();
    assert_eq!(unfinished_again(run.path(), &["x"], &w), Again::Ended);
    assert_eq!(w.records.borrow().len(), sent);
}

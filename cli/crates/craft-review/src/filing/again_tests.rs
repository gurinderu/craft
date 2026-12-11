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

/// Writes into a real store, and loses the answer of a write that landed while `lose` is set, as
/// a writer cut off after its commit does.
struct Lossy {
    store: super::StoreWriter,
    lose: Cell<bool>,
}

impl Writer for Lossy {
    fn write(&self, call: &Call<'_>) -> Result<Value, WriteError> {
        let answer = self.store.write(call)?;
        if self.lose.get() && call.command == "finalize" {
            return Err(WriteError::Broken("the answer was lost".into()));
        }
        Ok(answer)
    }
}

fn indexed(store: &std::path::Path) -> Vec<Value> {
    std::fs::read_to_string(store.join("index.jsonl"))
        .unwrap_or_default()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

/// A retry of a stop whose first attempt landed, its answer lost, finds that record by the stop's
/// identity once every proof is gone, as an hour's age leaves them, and says it found it.
#[test]
fn a_late_retry_of_a_stop_that_landed_finds_it_by_its_identity() {
    let (run, repo, store) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let w = Lossy {
        store: super::StoreWriter {
            store: Some(store.path().to_path_buf()),
        },
        lose: Cell::new(false),
    };
    let ctx = Ctx {
        repo: repo.path().display().to_string(),
        root: Some(String::new()),
        craft_version: "0.62.0".into(),
        ..Ctx::default()
    };
    let step = json!({"run": run.path(), "done": false, "tasks": [], "phase": "verify"});
    open(run.path(), ctx, "", &step, &w);
    w.lose.set(true);
    let lost = unfinished(run.path(), &["stopped"], &w).unwrap();
    assert!(
        lost.iter().any(|l| l.contains("the answer was lost")),
        "{lost:?}"
    );
    assert_eq!(record_of(run.path()), Record::Failed);
    let first = indexed(store.path());
    assert_eq!(first.len(), 1, "the record landed: {first:?}");
    let id = first[0]["filingId"].as_str().unwrap_or_default().to_owned();
    assert!(id.contains("#unfinished-"), "named by its stop: {first:?}");
    w.lose.set(false);
    std::fs::remove_dir_all(store.path().join(".finalize-proofs")).unwrap();
    assert_eq!(
        unfinished_again(run.path(), &["stopped"], &w),
        Again::Found(Vec::new()),
        "found with every proof gone"
    );
    let rows = indexed(store.path());
    assert_eq!(rows.len(), 1, "no second record: {rows:?}");
    assert_eq!(rows[0]["filingId"], json!(id));
}

/// Every attempt at a stop's record sends the identity its first attempt named; a finished run's
/// record sends none.
#[test]
fn every_attempt_at_a_stop_names_the_same_identity_and_a_finished_record_none() {
    let run = tempfile::tempdir().unwrap();
    let w = Store::default();
    opened(run.path(), &w);
    w.down.set(true);
    unfinished(run.path(), &["stopped"], &w);
    unfinished_again(run.path(), &["stopped"], &w);
    w.down.set(false);
    unfinished_again(run.path(), &["stopped"], &w);
    let records = w.records.borrow();
    let id = records[0]["identity"].as_str().unwrap_or_default();
    assert!(id.contains("#unfinished-"), "{records:?}");
    assert!(
        records.iter().all(|r| r["identity"] == json!(id)),
        "{records:?}"
    );
    drop(records);
    let done = tempfile::tempdir().unwrap();
    let ended = json!({"run": "/run", "done": true, "verdict": "Approve", "findings": []});
    let ctx = Ctx {
        repo: "/r".into(),
        root: Some("/plugin".into()),
        ..Ctx::default()
    };
    open(done.path(), ctx, "", &ended, &w);
    let records = w.records.borrow();
    assert!(
        records.last().unwrap().get("identity").is_none(),
        "{records:?}"
    );
}

/// A stop first attempted before stops were named — in a segment opened before segments were
/// named, attempted, its identity empty — is sent again with none, so the store matches it to that attempt by its content's proof.
#[test]
fn a_stop_first_attempted_before_stops_were_named_is_retried_with_none() {
    let run = tempfile::tempdir().unwrap();
    let w = Store::default();
    opened(run.path(), &w);
    let mut kept = super::kept::load(run.path()).unwrap();
    kept.segment.clear();
    kept.attempts = 1;
    kept.record = Record::Failed;
    let mut said = Vec::new();
    super::kept::save(run.path(), &kept, &mut said);
    assert!(said.is_empty(), "{said:?}");
    assert_eq!(
        unfinished_again(run.path(), &["stopped"], &w),
        Again::Landed(Vec::new())
    );
    let records = w.records.borrow();
    let sent = records.last().unwrap();
    assert_eq!(sent["retry"], json!(true), "{sent}");
    assert!(sent.get("identity").is_none(), "{sent}");
    assert!(super::kept::load(run.path()).unwrap().identity.is_empty());
}

/// A segment opened before segments were named, its stop never attempted, is named by its run's
/// directory, not sent under none.
#[test]
fn a_stop_of_a_segment_opened_before_segments_were_named_is_named_by_its_directory() {
    let run = tempfile::tempdir().unwrap();
    let w = Store::default();
    opened(run.path(), &w);
    let mut kept = super::kept::load(run.path()).unwrap();
    kept.segment.clear();
    let mut said = Vec::new();
    super::kept::save(run.path(), &kept, &mut said);
    assert!(said.is_empty(), "{said:?}");
    assert_eq!(unfinished(run.path(), &["stopped"], &w), Some(Vec::new()));
    let records = w.records.borrow();
    let dir = std::fs::canonicalize(run.path()).unwrap();
    let id = records.last().unwrap()["identity"]
        .as_str()
        .unwrap_or_default();
    assert!(
        id.starts_with(&format!("{}#unfinished-", dir.display())),
        "{records:?}"
    );
}

/// A stop whose record failed, the segment then moved on past it by a plain submit, names the
/// next stop anew — never sent under none, as a stop attempted before stops were named is.
#[test]
fn a_stop_after_a_failed_one_the_segment_moved_past_is_named_anew() {
    let run = tempfile::tempdir().unwrap();
    let w = Store::default();
    opened(run.path(), &w);
    w.down.set(true);
    unfinished(run.path(), &["stopped"], &w).unwrap();
    w.down.set(false);
    let step = json!({"run": "/run", "done": false, "tasks": [], "phase": "verify"});
    super::submitted(run.path(), &step, &super::Host::default(), Vec::new(), &w).unwrap();
    assert_eq!(
        unfinished_again(run.path(), &["stopped"], &w),
        Again::Landed(Vec::new())
    );
    let records = w.records.borrow();
    let ids: Vec<&str> = records
        .iter()
        .map(|r| r["identity"].as_str().unwrap_or_default())
        .collect();
    // The plain submit filed the failed stop again, as a retry under its own identity (realm
    // @nick/craft, node #875), before the next stop.
    assert_eq!(ids.len(), 3, "{records:?}");
    assert!(ids.iter().all(|i| i.contains("#unfinished-")), "{ids:?}");
    assert_eq!(ids[0], ids[1], "{ids:?}");
    assert_eq!(records[1]["retry"], json!(true));
    assert_ne!(ids[0], ids[2], "{ids:?}");
}

/// A real store, as a test reads it.
fn real(store: &std::path::Path) -> super::StoreWriter {
    super::StoreWriter {
        store: Some(store.to_path_buf()),
    }
}

/// A review run opened in `run` for the repository `repo`, its first step not done.
fn opened_in(run: &std::path::Path, repo: &std::path::Path, w: &dyn Writer) {
    let ctx = Ctx {
        repo: repo.display().to_string(),
        root: Some(String::new()),
        craft_version: "0.62.0".into(),
        ..Ctx::default()
    };
    let step = json!({"run": run, "done": false, "tasks": [], "phase": "verify"});
    open(run, ctx, "", &step, w);
}

fn telemetry(run: &std::path::Path) -> Vec<u8> {
    std::fs::read(super::kept::state_path(run)).unwrap()
}

/// A stop whose first attempt landed, its answer lost and the save that counted it lost too, is
/// named the same by the next attempt — the segment's identity, not anything minted at filing nor
/// the state, which the failed attempt's note changed — and found, not filed twice.
#[test]
fn a_stop_whose_first_attempt_landed_unsaved_is_found_by_the_same_identity() {
    let (run, repo, store) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let w = Lossy {
        store: real(store.path()),
        lose: Cell::new(false),
    };
    opened_in(run.path(), repo.path(), &w);
    std::fs::write(run.path().join("state.json"), r#"{"a": 1}"#).unwrap();
    let before = telemetry(run.path());
    w.lose.set(true);
    unfinished(run.path(), &["stopped"], &w).unwrap();
    assert_eq!(indexed(store.path()).len(), 1, "the record landed");
    // The save before the write lost, the state moved on, every proof gone.
    std::fs::write(super::kept::state_path(run.path()), &before).unwrap();
    std::fs::write(run.path().join("state.json"), r#"{"a": 2}"#).unwrap();
    std::fs::remove_dir_all(store.path().join(".finalize-proofs")).unwrap();
    w.lose.set(false);
    assert_eq!(
        unfinished_again(run.path(), &["stopped"], &w),
        Again::Found(Vec::new())
    );
    assert_eq!(indexed(store.path()).len(), 1, "no second record");
}

/// Each segment of a review names its own stop: a stop, a resume and a stop again file two
/// records under two identities; the second stop sent again names its own once more.
#[test]
fn each_segment_s_stop_files_its_own_record_and_a_repeat_names_the_same() {
    let (run, repo, store) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let w = real(store.path());
    opened_in(run.path(), repo.path(), &w);
    assert_eq!(unfinished(run.path(), &["stopped"], &w), Some(Vec::new()));
    let host = super::Host {
        resume: true,
        ..super::Host::default()
    };
    let step = json!({"run": run.path(), "done": false, "tasks": [], "phase": "verify"});
    super::submitted(run.path(), &step, &host, Vec::new(), &w).unwrap();
    let resumed = telemetry(run.path());
    assert_eq!(unfinished(run.path(), &["stopped"], &w), Some(Vec::new()));
    let ids: Vec<Value> = indexed(store.path())
        .iter()
        .map(|r| r["filingId"].clone())
        .collect();
    assert_eq!(ids.len(), 2, "{ids:?}");
    assert!(
        ids.iter()
            .all(|i| i.as_str().is_some_and(|i| i.contains("#unfinished-")))
    );
    assert_ne!(ids[0], ids[1], "each segment's own");
    // The second stop again, as a process that never saw its first attempt sends it.
    std::fs::write(super::kept::state_path(run.path()), &resumed).unwrap();
    std::fs::remove_dir_all(store.path().join(".finalize-proofs")).unwrap();
    assert_eq!(
        unfinished_again(run.path(), &["stopped"], &w),
        Again::Found(Vec::new())
    );
    assert_eq!(indexed(store.path()).len(), 2, "the same stop's identity");
    assert_eq!(super::kept::load(run.path()).unwrap().identity, ids[1]);
}

/// Every resume opens a segment of its own: three segments of one run, each stopped at its first
/// step, file three records under three identities.
#[test]
fn every_resume_names_its_segment_s_stop_apart() {
    let (run, repo, store) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let w = real(store.path());
    opened_in(run.path(), repo.path(), &w);
    let host = super::Host {
        resume: true,
        ..super::Host::default()
    };
    let step = json!({"run": run.path(), "done": false, "tasks": [], "phase": "verify"});
    for resume in [true, true, false] {
        assert_eq!(unfinished(run.path(), &["stopped"], &w), Some(Vec::new()));
        if resume {
            super::submitted(run.path(), &step, &host, Vec::new(), &w).unwrap();
        }
    }
    let ids: std::collections::BTreeSet<String> = indexed(store.path())
        .iter()
        .map(|r| r["filingId"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(ids.len(), 3, "{ids:?}");
}

/// A segment a plain submit moves on past its stop files its finished record as its own, under
/// no identity, beside the stop's.
#[test]
fn a_finished_record_after_a_stop_carries_no_stop_identity() {
    let (run, repo, store) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let w = real(store.path());
    opened_in(run.path(), repo.path(), &w);
    assert_eq!(unfinished(run.path(), &["stopped"], &w), Some(Vec::new()));
    let done = json!({"run": run.path(), "done": true, "report": run.path().join("report.md"),
                      "verdict": "Approve", "findings": []});
    let said = super::submitted(run.path(), &done, &super::Host::default(), Vec::new(), &w);
    assert_eq!(said.unwrap()["record"], json!("filed"));
    let rows = indexed(store.path());
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!(rows[1]["verdict"], json!("Approve"), "{rows:?}");
    assert!(rows[1].get("filingId").is_none(), "{rows:?}");
    assert!(super::kept::load(run.path()).unwrap().identity.is_empty());
}

/// A finished record sent again is sent under no identity, even from a filing that kept one: only
/// a stop's record is named by its stop.
#[test]
fn a_finished_record_filed_again_never_sends_a_kept_identity() {
    let run = tempfile::tempdir().unwrap();
    let w = Store::default();
    let ctx = Ctx {
        repo: "/r".into(),
        root: Some("/plugin".into()),
        ..Ctx::default()
    };
    let ended = json!({"run": "/run", "done": true, "report": "/run/report.md",
                       "verdict": "Approve", "findings": []});
    w.down.set(true);
    open(run.path(), ctx, "", &ended, &w);
    w.down.set(false);
    let mut kept = super::kept::load(run.path()).unwrap();
    kept.identity = "run#unfinished-1".into();
    let mut said = Vec::new();
    super::kept::save(run.path(), &kept, &mut said);
    super::file_again(run.path(), Vec::new(), &w).unwrap();
    let records = w.records.borrow();
    assert_eq!(records.len(), 2, "{records:?}");
    assert!(records[1].get("identity").is_none(), "{records:?}");
}

/// A run directory a later run starts in again names that run's stop apart from the earlier
/// run's, though both stopped at their first step: each run's segment is its own.
#[test]
fn a_run_started_again_in_the_same_directory_files_its_own_stop() {
    let (run, repo, store) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let w = real(store.path());
    for _ in 0..2 {
        opened_in(run.path(), repo.path(), &w);
        assert_eq!(unfinished(run.path(), &["stopped"], &w), Some(Vec::new()));
    }
    let rows = indexed(store.path());
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_ne!(rows[0]["filingId"], rows[1]["filingId"], "{rows:?}");
}

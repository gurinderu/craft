//! A stopped segment's INCOMPLETE record that did not land, filed again exactly once by whatever
//! moves the run on — a resume, a resume refused after it set the stop aside, a plain submit past
//! the stop (realm @nick/craft, node #875) — into a real store, never twice.

use std::cell::{Cell, RefCell};
use std::path::Path;

use serde_json::{Value, json};

use super::{
    Again, Call, Ctx, Host, Record, StoreWriter, WriteError, Writer, open, resuming, submitted,
    unfinished, unfinished_again,
};

/// How a [`Flaky`] store answers a record.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Up,
    /// Nothing is written: the write fails.
    Down,
    /// The record is written, its answer lost.
    Lose,
}

/// A real store whose record writes fail or lose their answer as `mode` says, keeping each
/// record request.
struct Flaky {
    store: StoreWriter,
    mode: Cell<Mode>,
    sent: RefCell<Vec<Value>>,
}

impl Flaky {
    fn new(store: &Path) -> Self {
        Self {
            store: StoreWriter {
                store: Some(store.to_path_buf()),
            },
            mode: Cell::new(Mode::Up),
            sent: RefCell::default(),
        }
    }
}

impl Writer for Flaky {
    fn write(&self, call: &Call<'_>) -> Result<Value, WriteError> {
        let record = call.command == "finalize";
        if record {
            self.sent.borrow_mut().push(call.request.clone());
        }
        let mode = if record { self.mode.get() } else { Mode::Up };
        if mode == Mode::Down {
            return Err(WriteError::Broken("the store is down".into()));
        }
        let answer = self.store.write(call)?;
        if mode == Mode::Lose {
            return Err(WriteError::Broken("the answer was lost".into()));
        }
        Ok(answer)
    }
}

/// A run, its checkout and its store.
struct At {
    run: tempfile::TempDir,
    store: tempfile::TempDir,
    _repo: tempfile::TempDir,
    w: Flaky,
}

impl At {
    fn run(&self) -> &Path {
        self.run.path()
    }
}

fn going(run: &Path) -> Value {
    json!({"run": run, "done": false, "tasks": [], "phase": "verify"})
}

/// A run opened into a real store, then stopped by its driver while the store answers as
/// `mode` says.
fn stopped_with(mode: Mode) -> At {
    let (run, repo, store) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let w = Flaky::new(store.path());
    super::state_fixture::kept_state(run.path(), "verify");
    let ctx = Ctx {
        repo: repo.path().display().to_string(),
        root: Some(String::new()),
        craft_version: "0.65.1".into(),
        ..Ctx::default()
    };
    open(run.path(), ctx, "", &going(run.path()), &w);
    w.mode.set(mode);
    unfinished(
        run.path(),
        &["stopped: the host could not run the tasks"],
        &w,
    )
    .unwrap();
    w.mode.set(Mode::Up);
    At {
        run,
        store,
        _repo: repo,
        w,
    }
}

/// The identities of the stop records in the store's index.
fn stops(store: &Path) -> Vec<String> {
    std::fs::read_to_string(store.join("index.jsonl"))
        .unwrap_or_default()
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .filter_map(|r| r["filingId"].as_str().map(str::to_owned))
        .filter(|id| id.contains("#unfinished-"))
        .collect()
}

/// The record requests sent for the stop the first attempt named.
fn sent_for(w: &Flaky) -> Vec<Value> {
    let sent = w.sent.borrow();
    let first = sent[0]["identity"].clone();
    sent.iter()
        .filter(|r| r["identity"] == first)
        .cloned()
        .collect()
}

fn resumed() -> Host {
    Host {
        resume: true,
        ..Host::default()
    }
}

fn pending(run: &Path) -> usize {
    super::kept::load(run).unwrap().pending.len()
}

/// Each attempt at one stop sends the same record, under the same identity, every retry marked so.
fn assert_one_stop_sent(at: &At, attempts: usize) {
    let sent = sent_for(&at.w);
    assert_eq!(sent.len(), attempts, "{sent:?}");
    assert!(
        sent.iter().all(|r| r["step"] == sent[0]["step"]),
        "every attempt sends the same record: {sent:?}"
    );
    let retries: Vec<&Value> = sent.iter().skip(1).map(|r| &r["retry"]).collect();
    assert!(retries.iter().all(|r| **r == json!(true)), "{sent:?}");
}

#[test]
fn a_resume_files_a_failed_stop_record_once() {
    let at = stopped_with(Mode::Down);
    assert!(stops(at.store.path()).is_empty());
    let said = resuming(at.run(), &at.w);
    assert!(said.is_empty(), "{said:?}");
    submitted(at.run(), &going(at.run()), &resumed(), Vec::new(), &at.w).unwrap();
    assert_eq!(stops(at.store.path()).len(), 1);
    assert_eq!(pending(at.run()), 0);
    resuming(at.run(), &at.w);
    assert_one_stop_sent(&at, 2);
    assert_eq!(stops(at.store.path()).len(), 1, "never twice");
}

/// A resume refused after it set the stop aside — `resuming` ran, no step followed — files the stop
/// all the same and nothing of its own: the run stands stopped as it was, so the stop it set aside
/// is its one INCOMPLETE record (realm @nick/craft, node #883), whether that resume's refile landed
/// or the stop's own filing sent it.
#[test]
fn a_refused_resume_files_a_failed_stop_record_once() {
    for up in [true, false] {
        let at = stopped_with(Mode::Down);
        at.w.mode.set(if up { Mode::Up } else { Mode::Down });
        resuming(at.run(), &at.w);
        at.w.mode.set(Mode::Up);
        assert_eq!(
            unfinished(
                at.run(),
                &["stopped: the run could not start or resume"],
                &at.w
            ),
            // The part the resume could not file is filed now; one it filed leaves nothing to send.
            if up { None } else { Some(Vec::new()) },
            "up: {up}"
        );
        assert!(super::stands_aside(at.run()), "up: {up}");
        assert_eq!(
            unfinished_again(
                at.run(),
                &["stopped: the run could not start or resume"],
                &at.w
            ),
            Again::Aside,
            "up: {up}"
        );
        resuming(at.run(), &at.w);
        let ids = stops(at.store.path());
        assert_eq!(ids.len(), 1, "up: {up}: {ids:?}");
        assert_eq!(pending(at.run()), 0, "up: {up}");
        let sent = at.w.sent.borrow();
        assert!(
            sent.iter().all(|r| r["identity"] == sent[0]["identity"]),
            "up: {up}: only the first stop is ever sent: {sent:?}"
        );
    }
}

#[test]
fn a_plain_submit_past_the_stop_files_its_failed_record_once() {
    let at = stopped_with(Mode::Down);
    let filed = submitted(
        at.run(),
        &going(at.run()),
        &Host::default(),
        Vec::new(),
        &at.w,
    )
    .unwrap();
    assert_eq!(filed["lost"], json!([]), "{filed}");
    assert_eq!(stops(at.store.path()).len(), 1);
    submitted(
        at.run(),
        &going(at.run()),
        &Host::default(),
        Vec::new(),
        &at.w,
    )
    .unwrap();
    resuming(at.run(), &at.w);
    assert_one_stop_sent(&at, 2);
    assert_eq!(stops(at.store.path()).len(), 1, "never twice");
}

/// A plain submit past the stop whose re-file fails again keeps it pending, and the next resume
/// files it.
#[test]
fn a_stop_still_unfiled_after_a_plain_submit_is_filed_by_the_next_resume() {
    let at = stopped_with(Mode::Down);
    at.w.mode.set(Mode::Down);
    let filed = submitted(
        at.run(),
        &going(at.run()),
        &Host::default(),
        Vec::new(),
        &at.w,
    )
    .unwrap();
    let lost = filed["lost"].to_string();
    assert!(
        lost.contains("the record of a stopped part of this run"),
        "{lost}"
    );
    assert!(lost.contains("--resume"), "{lost}");
    assert_eq!(pending(at.run()), 1);
    at.w.mode.set(Mode::Up);
    resuming(at.run(), &at.w);
    assert_eq!(pending(at.run()), 0);
    assert_eq!(stops(at.store.path()).len(), 1);
    assert_one_stop_sent(&at, 3);
}

/// A stop record that landed with its answer lost is found by the re-file, not filed again.
#[test]
fn a_stop_record_that_landed_unanswered_is_found_not_filed_twice() {
    for resume in [true, false] {
        let at = stopped_with(Mode::Lose);
        assert_eq!(stops(at.store.path()).len(), 1);
        std::fs::remove_dir_all(at.store.path().join(".finalize-proofs")).unwrap();
        if resume {
            resuming(at.run(), &at.w);
        } else {
            submitted(
                at.run(),
                &going(at.run()),
                &Host::default(),
                Vec::new(),
                &at.w,
            )
            .unwrap();
        }
        assert_eq!(pending(at.run()), 0, "resume: {resume}");
        assert_eq!(stops(at.store.path()).len(), 1, "resume: {resume}");
        assert_one_stop_sent(&at, 2);
    }
}

/// The stop is kept apart from the finished step, so a plain submit refused on a recovery's mark
/// still files it again rather than reading it as the binary's own end.
#[test]
fn a_failed_stop_kept_is_not_read_as_the_binary_s_own_end() {
    let at = stopped_with(Mode::Down);
    let kept = super::kept::load(at.run()).unwrap();
    assert!(kept.finished.is_none());
    assert!(kept.stop.is_some());
    assert_eq!(kept.record, Record::Failed);
    assert_eq!(
        unfinished_again(
            at.run(),
            &["stopped: the host could not run the tasks"],
            &at.w
        ),
        Again::Landed(Vec::new())
    );
    resuming(at.run(), &at.w);
    assert_eq!(stops(at.store.path()).len(), 1);
}

/// A stop that landed is left alone by a resume: no part is set aside (realm @nick/craft, node #883).
#[test]
fn a_landed_stop_is_not_sent_again() {
    let at = stopped_with(Mode::Up);
    resuming(at.run(), &at.w);
    submitted(
        at.run(),
        &going(at.run()),
        &Host::default(),
        Vec::new(),
        &at.w,
    )
    .unwrap();
    assert_eq!(sent_for(&at.w).len(), 1);
    assert_eq!(stops(at.store.path()).len(), 1);
}

/// The stop set aside by a plain submit is kept as it stood, apart from the parts already pending:
/// none of them is nested in it, so each is filed again on its own.
#[test]
fn a_stop_set_aside_by_a_plain_submit_nests_no_earlier_part() {
    let at = stopped_with(Mode::Down);
    let mut kept = super::kept::load(at.run()).unwrap();
    let earlier = super::Filing {
        stop: kept.stop.clone(),
        identity: "earlier#unfinished-0".into(),
        record: Record::Failed,
        attempts: 1,
        ..super::Filing::default()
    };
    kept.pending.push(earlier);
    let mut said = Vec::new();
    super::kept::save(at.run(), &kept, &mut said);
    assert!(said.is_empty(), "{said:?}");
    at.w.mode.set(Mode::Down);
    submitted(
        at.run(),
        &going(at.run()),
        &Host::default(),
        Vec::new(),
        &at.w,
    )
    .unwrap();
    let pending = super::kept::load(at.run()).unwrap().pending;
    assert_eq!(pending.len(), 2, "{pending:?}");
    assert!(pending.iter().all(|p| p.pending.is_empty()), "{pending:?}");
}

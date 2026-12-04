//! A stop's record named apart from every other stop and alike at every attempt at it: a refused
//! resume's, a segment's next stop after one it moved past, a stop an earlier build named.

use std::cell::{Cell, RefCell};
use std::path::Path;

use serde_json::{Value, json};

use super::{
    Again, Call, Ctx, Host, StoreWriter, WriteError, Writer, open, resuming, submitted, unfinished,
    unfinished_again,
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

fn opened(run: &Path, repo: &Path, w: &dyn Writer) {
    let ctx = Ctx {
        repo: repo.display().to_string(),
        root: Some(String::new()),
        craft_version: "0.62.0".into(),
        ..Ctx::default()
    };
    open(run, ctx, "", &going(run), w);
}

fn going(run: &Path) -> Value {
    json!({"run": run, "done": false, "tasks": [], "phase": "verify"})
}

/// The step of a segment the binary stopped itself, the run not finished.
fn stopped(run: &Path) -> Value {
    json!({"run": run, "done": true, "report": run.join("report.md"),
           "verdict": "INCOMPLETE", "findings": []})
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

fn telemetry(run: &Path) -> Vec<u8> {
    std::fs::read(super::kept::state_path(run)).unwrap()
}

fn drop_proofs(store: &Path) {
    std::fs::remove_dir_all(store.join(".finalize-proofs")).unwrap();
}

/// The binary stops the segment, its record does not land, and the next resume is refused: the
/// refused resume's stop is filed.
fn refused_resume(run: &Path, w: &Flaky) -> Vec<u8> {
    w.mode.set(Mode::Down);
    let resumed = Host {
        resume: true,
        ..Host::default()
    };
    submitted(run, &stopped(run), &Host::default(), Vec::new(), w).unwrap();
    w.mode.set(Mode::Up);
    resuming(run, w);
    let before = telemetry(run);
    assert_eq!(unfinished(run, &["stopped"], w), Some(Vec::new()));
    // The resume that goes on.
    resuming(run, w);
    submitted(run, &going(run), &resumed, Vec::new(), w).unwrap();
    before
}

/// Two resumes of one run refused at different points file two stop records; the second sent
/// again, as a process that never saw its first attempt sends it, is found, not filed twice.
#[test]
fn refused_resumes_at_different_points_each_file_their_own_stop() {
    let (run, repo, store) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let w = Flaky::new(store.path());
    opened(run.path(), repo.path(), &w);
    refused_resume(run.path(), &w);
    let before = refused_resume(run.path(), &w);
    let ids = stops(store.path());
    assert_eq!(ids.len(), 2, "{ids:?}");
    assert_ne!(ids[0], ids[1], "{ids:?}");
    std::fs::write(super::kept::state_path(run.path()), before).unwrap();
    drop_proofs(store.path());
    assert_eq!(
        unfinished_again(run.path(), &["stopped"], &w),
        Again::Found(Vec::new())
    );
    assert_eq!(stops(store.path()), ids, "the same stop, found");
}

/// A segment that moved on past a stop files its next one, whether the first landed or failed,
/// and sends it as a first attempt.
#[test]
fn a_segment_moved_past_a_stop_files_its_next_one() {
    for first in [Mode::Up, Mode::Down] {
        let (run, repo, store) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        let w = Flaky::new(store.path());
        opened(run.path(), repo.path(), &w);
        w.mode.set(first);
        unfinished(run.path(), &["stopped"], &w).unwrap();
        w.mode.set(Mode::Up);
        submitted(
            run.path(),
            &going(run.path()),
            &Host::default(),
            Vec::new(),
            &w,
        )
        .unwrap();
        let before = stops(store.path()).len();
        assert_eq!(unfinished(run.path(), &["stopped"], &w), Some(Vec::new()));
        assert_eq!(stops(store.path()).len(), before + 1);
        let sent = w.sent.borrow();
        assert_eq!(sent.last().unwrap()["retry"], json!(false), "{sent:?}");
    }
}

/// A stop an earlier build attempted under an identity of its own, kept, with no segment named:
/// its retry sends that identity as kept, so a first attempt that landed is found.
#[test]
fn a_stop_attempted_under_a_kept_identity_is_retried_under_it() {
    let (run, repo, store) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let w = Flaky::new(store.path());
    opened(run.path(), repo.path(), &w);
    w.mode.set(Mode::Lose);
    unfinished(run.path(), &["stopped"], &w).unwrap();
    let ids = stops(store.path());
    assert_eq!(ids.len(), 1, "the first attempt landed: {ids:?}");
    let mut kept = super::kept::load(run.path()).unwrap();
    kept.segment.clear();
    let mut said = Vec::new();
    super::kept::save(run.path(), &kept, &mut said);
    assert!(said.is_empty(), "{said:?}");
    drop_proofs(store.path());
    w.mode.set(Mode::Up);
    assert_eq!(
        unfinished_again(run.path(), &["stopped"], &w),
        Again::Found(Vec::new())
    );
    assert_eq!(stops(store.path()), ids, "no second record");
}

/// A segment opened before segments were named, moved on past a stop attempted before stops were
/// named, names a segment of its own and files its next stop under it.
#[test]
fn a_segment_opened_before_segments_were_named_moved_past_a_stop_names_its_next_one() {
    let (run, repo, store) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let w = Flaky::new(store.path());
    opened(run.path(), repo.path(), &w);
    let mut kept = super::kept::load(run.path()).unwrap();
    kept.segment.clear();
    kept.attempts = 1;
    kept.record = super::Record::Failed;
    let mut said = Vec::new();
    super::kept::save(run.path(), &kept, &mut said);
    assert!(said.is_empty(), "{said:?}");
    submitted(
        run.path(),
        &going(run.path()),
        &Host::default(),
        Vec::new(),
        &w,
    )
    .unwrap();
    let segment = super::kept::load(run.path()).unwrap().segment;
    assert!(!segment.is_empty(), "a segment is named as it moves on");
    assert_eq!(unfinished(run.path(), &["stopped"], &w), Some(Vec::new()));
    let ids = stops(store.path());
    assert_eq!(ids.len(), 1, "{ids:?}");
    assert!(
        ids[0].starts_with(&format!("{segment}#unfinished-")),
        "{ids:?}"
    );
}

//! A driver's stop whose record did not land, at the edges of what moves the run on (realm
//! @nick/craft, node #875): a run whose state reached its end, a resume whose own save was lost, a
//! submit whose retry fails again, a submit's figures, and a stop an earlier craft kept no copy of.

use std::cell::{Cell, RefCell};
use std::path::Path;

use serde_json::{Value, json};

use super::{Call, Ctx, Host, Record, WriteError, Writer, open, resuming, submitted, unfinished};
use crate::state;

/// Keeps each record request; answers it landed, or failed while `down` is set.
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
        if self.down.get() && call.command == "finalize" {
            return Err(WriteError::Broken("the store is down".into()));
        }
        Ok(json!({"ok": true, "reason": "", "file": "/store/r.json", "runDir": "/store/d"}))
    }
}

/// A run in `phase` kept in `dir`, opened, then stopped by its driver while the store is down.
fn stopped_in(dir: &Path, phase: &str, w: &Store) {
    super::state_fixture::kept_state(dir, phase);
    let ctx = Ctx {
        repo: "/r".into(),
        root: Some("/plugin".into()),
        craft_version: "0.65.1".into(),
        ..Ctx::default()
    };
    open(dir, ctx, "", &going(dir), w);
    w.down.set(true);
    unfinished(dir, &["stopped"], w).unwrap();
    w.down.set(false);
}

fn going(run: &Path) -> Value {
    json!({"run": run, "done": false, "tasks": [], "phase": "verify"})
}

/// The record requests for the first stop's identity.
fn stop_sent(w: &Store) -> Vec<Value> {
    let records = w.records.borrow();
    let first = records[0]["identity"].clone();
    records
        .iter()
        .filter(|r| r["identity"] == first)
        .cloned()
        .collect()
}

fn note_of(run: &Path) -> Option<String> {
    state::load(run)
        .unwrap()
        .degraded
        .into_iter()
        .find(|n| n.starts_with("the run record is not filed"))
}

fn resumed() -> Host {
    Host {
        resume: true,
        ..Host::default()
    }
}

/// A stop the driver filed on a run whose state reached its end before its finished step was
/// kept is filed again by a resume, though `refile` has no finished step to send.
#[test]
fn a_stop_on_a_run_that_reached_its_end_is_filed_by_a_resume() {
    let (run, w) = (tempfile::tempdir().unwrap(), Store::default());
    stopped_in(run.path(), "done", &w);
    assert!(resuming(run.path(), &w).is_empty());
    let sent = stop_sent(&w);
    assert_eq!(sent.len(), 2, "{sent:?}");
    assert_eq!(sent[1]["retry"], json!(true));
    assert!(super::kept::load(run.path()).unwrap().pending.is_empty());
    assert_eq!(note_of(run.path()), None);
}

/// A resume whose own save was lost leaves the stop as the segment it ended: the submit that
/// opens the new segment sets it aside rather than dropping it, and files it again at once.
#[test]
fn a_stop_a_resume_could_not_keep_aside_is_filed_by_its_submit() {
    let (run, w) = (tempfile::tempdir().unwrap(), Store::default());
    stopped_in(run.path(), "verify", &w);
    submitted(run.path(), &going(run.path()), &resumed(), Vec::new(), &w).unwrap();
    assert!(super::kept::load(run.path()).unwrap().pending.is_empty());
    let sent = stop_sent(&w);
    assert_eq!(sent.len(), 2, "{sent:?}");
    assert_eq!(sent[1]["retry"], json!(true));
    resuming(run.path(), &w);
    assert_eq!(stop_sent(&w).len(), 2, "nothing more to send");
}

/// The same, its refile failing again: it stays pending for the next resume, which files it.
#[test]
fn a_stop_a_resume_could_not_keep_aside_and_could_not_file_waits_for_the_next() {
    let (run, w) = (tempfile::tempdir().unwrap(), Store::default());
    stopped_in(run.path(), "verify", &w);
    w.down.set(true);
    let said = submitted(run.path(), &going(run.path()), &resumed(), Vec::new(), &w).unwrap();
    w.down.set(false);
    assert!(
        said["lost"].to_string().contains("stopped part(s)"),
        "{said}"
    );
    assert_eq!(super::kept::load(run.path()).unwrap().pending.len(), 1);
    resuming(run.path(), &w);
    assert!(super::kept::load(run.path()).unwrap().pending.is_empty());
}

/// A plain submit whose retry of the stop fails again keeps the run's note, naming the resume that
/// files it; the resume that files it takes the note back.
#[test]
fn a_stop_still_pending_after_a_plain_submit_keeps_its_note() {
    let (run, w) = (tempfile::tempdir().unwrap(), Store::default());
    stopped_in(run.path(), "verify", &w);
    w.down.set(true);
    submitted(
        run.path(),
        &going(run.path()),
        &Host::default(),
        Vec::new(),
        &w,
    )
    .unwrap();
    let note = note_of(run.path()).unwrap();
    assert!(note.contains("1 stopped part(s) of this run"), "{note}");
    assert!(note.ends_with("' --resume`"), "{note}");
    w.down.set(false);
    resuming(run.path(), &w);
    assert_eq!(note_of(run.path()), None);
}

/// The stop a plain submit goes on past is sent as its first attempt sent it, not with that
/// submit's figures.
#[test]
fn a_stop_set_aside_by_a_plain_submit_is_sent_with_its_own_figures() {
    let (run, w) = (tempfile::tempdir().unwrap(), Store::default());
    stopped_in(run.path(), "verify", &w);
    let host = Host {
        output_tokens: Some(99),
        output_tokens_scope: Some("turn-delta".into()),
        ..Host::default()
    };
    submitted(run.path(), &going(run.path()), &host, Vec::new(), &w).unwrap();
    let sent = stop_sent(&w);
    assert_eq!(sent.len(), 2, "{sent:?}");
    assert_eq!(sent[1]["outputTokens"], sent[0]["outputTokens"], "{sent:?}");
}

/// A stop an earlier craft attempted kept no copy of its record: its note promises no resume, and
/// the resume says it goes on without it, whether or not the run's state reached its end.
#[test]
fn a_stop_an_earlier_craft_kept_no_copy_of_is_said_not_promised() {
    for phase in ["verify", "done"] {
        no_copy_said(phase);
    }
}

fn no_copy_said(phase: &str) {
    let (run, w) = (tempfile::tempdir().unwrap(), Store::default());
    stopped_in(run.path(), phase, &w);
    let mut kept = super::kept::load(run.path()).unwrap();
    kept.stop = None;
    assert_eq!(kept.record, Record::Failed);
    let mut said = Vec::new();
    super::kept::save(run.path(), &kept, &mut said);
    let said = resuming(run.path(), &w);
    assert!(
        said.iter()
            .any(|l| l.contains("kept no copy of it, so it is not filed again")),
        "{said:?}"
    );
    let note = note_of(run.path()).unwrap();
    assert!(!note.contains("--resume"), "{note}");
    assert!(note.ends_with("so no resume files it again"), "{note}");
    assert_eq!(stop_sent(&w).len(), 1, "nothing to send");
}

/// The binary's own stopped end whose record failed, left as the current segment by a resume
/// whose save was lost, is carried by the submit that opens the new segment and filed again at
/// once: an attempt of that resume's that landed is found by the store, never filed twice.
#[test]
fn the_binary_s_own_stop_carried_past_a_lost_save_is_filed_once() {
    for landed in [true, false] {
        own_stop_past_a_lost_save(landed);
    }
}

fn own_stop_past_a_lost_save(landed: bool) {
    let (run, repo, store) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let w = super::StoreWriter {
        store: Some(store.path().to_path_buf()),
    };
    super::state_fixture::kept_state(run.path(), "verify");
    let ctx = Ctx {
        repo: repo.path().display().to_string(),
        root: Some(String::new()),
        craft_version: "0.65.1".into(),
        ..Ctx::default()
    };
    open(run.path(), ctx, "", &going(run.path()), &w);
    let stop = json!({"run": run.path(), "done": true, "report": run.path().join("report.md"),
                      "verdict": "INCOMPLETE", "findings": []});
    let down = Store::default();
    down.down.set(true);
    submitted(run.path(), &stop, &Host::default(), Vec::new(), &down).unwrap();
    let before = std::fs::read(super::kept::state_path(run.path())).unwrap();
    // The resume's refile lands, or fails too; its save is lost either way.
    let first: &dyn Writer = if landed { &w } else { &down };
    resuming(run.path(), first);
    std::fs::write(super::kept::state_path(run.path()), before).unwrap();
    submitted(run.path(), &going(run.path()), &resumed(), Vec::new(), &w).unwrap();
    assert!(super::kept::load(run.path()).unwrap().pending.is_empty());
    let rows = std::fs::read_to_string(store.path().join("index.jsonl")).unwrap();
    assert_eq!(rows.lines().count(), 1, "landed: {landed}: {rows}");
}

/// An accepted resume whose own save was lost — the run's state moved, its telemetry still the
/// resume's empty segment — is not read as a refused one: a stop of it files its own record.
#[test]
fn a_stop_after_an_accepted_resume_whose_save_was_lost_files_its_record() {
    let (run, w) = (tempfile::tempdir().unwrap(), Store::default());
    stopped_in(run.path(), "verify", &w);
    resuming(run.path(), &w);
    assert!(super::stands_aside(run.path()));
    super::state_fixture::committed(run.path());
    assert!(!super::stands_aside(run.path()));
    let before = w.records.borrow().len();
    assert_eq!(unfinished(run.path(), &["stopped"], &w), Some(Vec::new()));
    assert_eq!(w.records.borrow().len(), before + 1);
}

/// A stop of a segment a resume set aside, whose part that resume could not file, files that part
/// now: the stop has its one record on this pass.
#[test]
fn a_stop_of_a_set_aside_segment_files_the_part_still_waiting() {
    let (run, w) = (tempfile::tempdir().unwrap(), Store::default());
    stopped_in(run.path(), "verify", &w);
    w.down.set(true);
    resuming(run.path(), &w);
    w.down.set(false);
    assert_eq!(super::kept::load(run.path()).unwrap().pending.len(), 1);
    assert_eq!(unfinished(run.path(), &["stopped"], &w), Some(Vec::new()));
    assert!(super::kept::load(run.path()).unwrap().pending.is_empty());
    let sent = stop_sent(&w);
    assert_eq!(sent.len(), 3, "first, the resume's, now: {sent:?}");
    assert_eq!(unfinished(run.path(), &["stopped"], &w), None);
    assert_eq!(stop_sent(&w).len(), 3, "never again");
}

/// A run its driver re-drives before a refused resume saves its state without moving it: the
/// segment still stands for the stop set aside, and its stop files nothing of its own.
#[test]
fn a_state_saved_without_a_step_keeps_the_segment_set_aside() {
    let (run, w) = (tempfile::tempdir().unwrap(), Store::default());
    stopped_in(run.path(), "verify", &w);
    resuming(run.path(), &w);
    let mut state = state::load(run.path()).unwrap();
    state.notes.push("the plugin root changed".into());
    state.context.craft_root = Some("/elsewhere".into());
    state::save(run.path(), &state).unwrap();
    assert!(super::stands_aside(run.path()));
    let before = w.records.borrow().len();
    assert_eq!(unfinished(run.path(), &["stopped"], &w), None);
    assert_eq!(w.records.borrow().len(), before);
}

/// A refused plain submit's filing again of a set-aside segment's stop sends the part still
/// waiting: failed while the store is down, landed once it is up, then nothing more.
#[test]
fn a_refused_submit_files_the_set_aside_part_still_waiting() {
    let (run, w) = (tempfile::tempdir().unwrap(), Store::default());
    stopped_in(run.path(), "verify", &w);
    w.down.set(true);
    resuming(run.path(), &w);
    let failed = super::unfinished_again(run.path(), &["stopped"], &w);
    assert!(
        matches!(&failed, super::Again::Failed(l) if !l.is_empty()),
        "{failed:?}"
    );
    w.down.set(false);
    assert_eq!(
        super::unfinished_again(run.path(), &["stopped"], &w),
        super::Again::Landed(Vec::new())
    );
    assert_eq!(
        super::unfinished_again(run.path(), &["stopped"], &w),
        super::Again::Aside
    );
    assert_eq!(
        stop_sent(&w).len(),
        4,
        "first, the resume's, failed, landed"
    );
}

/// A resume that cannot keep the mark of the stop it would set aside sets nothing aside: the stop
/// stays where it stood and is sent again there, under its own identity, by that resume and the
/// next until it lands; a refused resume's stop files nothing apart, and once it landed nothing
/// sends it again.
#[test]
fn a_resume_that_cannot_mark_the_stop_sets_nothing_aside() {
    let (run, w) = (tempfile::tempdir().unwrap(), Store::default());
    stopped_in(run.path(), "verify", &w);
    let before = super::kept::load(run.path()).unwrap();
    std::fs::create_dir_all(run.path().join("state.json.tmp")).unwrap();
    w.down.set(true);
    let said = resuming(run.path(), &w);
    w.down.set(false);
    assert!(said.iter().any(|l| l.contains("not set aside")), "{said:?}");
    // Its retry in place failed too, and says so: the record is lost for now, and the run's note
    // names the resume that files it.
    assert!(
        said.iter()
            .any(|l| l.starts_with("the run record — ") && l.contains("the store is down")),
        "{said:?}"
    );
    assert!(
        note_of(run.path()).is_some_and(|n| n.contains("--resume")),
        "{:?}",
        note_of(run.path())
    );
    let after = super::kept::load(run.path()).unwrap();
    assert_eq!(after.segment, before.segment, "no segment opened");
    assert!(after.pending.is_empty());
    assert_eq!(
        unfinished(run.path(), &["stopped"], &w),
        None,
        "nothing filed apart"
    );
    let sent = stop_sent(&w);
    assert_eq!(sent.len(), 2, "sent again where it stood: {sent:?}");
    assert_eq!(sent[1]["retry"], json!(true));
    resuming(run.path(), &w);
    assert_eq!(stop_sent(&w).len(), 3, "and by the next resume");
    assert_eq!(super::kept::load(run.path()).unwrap().record, Record::Filed);
    std::fs::remove_dir(run.path().join("state.json.tmp")).unwrap();
    submitted(run.path(), &going(run.path()), &resumed(), Vec::new(), &w).unwrap();
    assert_eq!(stop_sent(&w).len(), 3, "never again once it landed");
}

/// A set-aside segment over a state this binary never moves — gone, or one it cannot parse —
/// stands for the stop set aside; over one whose read failed otherwise, which may pass the next
/// time, it does not, and a resume over such a state sets nothing aside.
#[test]
fn a_state_this_binary_never_moves_stands_still_and_a_passing_failure_does_not() {
    for (how, still) in [("gone", true), ("malformed", true), ("unreadable", false)] {
        let (run, w) = (tempfile::tempdir().unwrap(), Store::default());
        stopped_in(run.path(), "verify", &w);
        resuming(run.path(), &w);
        let path = state::state_path(run.path());
        std::fs::remove_file(&path).unwrap();
        match how {
            "malformed" => std::fs::write(&path, "{not json").unwrap(),
            "unreadable" => std::fs::create_dir(&path).unwrap(),
            _ => {}
        }
        assert_eq!(super::stands_aside(run.path()), still, "{how}");
    }
    let (run, w) = (tempfile::tempdir().unwrap(), Store::default());
    stopped_in(run.path(), "verify", &w);
    let segment = super::kept::load(run.path()).unwrap().segment;
    let path = state::state_path(run.path());
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    let said = resuming(run.path(), &w);
    assert!(said.iter().any(|l| l.contains("not set aside")), "{said:?}");
    assert_eq!(super::kept::load(run.path()).unwrap().segment, segment);
}

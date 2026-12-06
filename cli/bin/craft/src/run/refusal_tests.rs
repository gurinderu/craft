//! A plain native submit refused on a run a recovery marked stopped files that stop again under the
//! very hold of the run's lock that refused it: no resume can move the run on between the two, so
//! none is met by a stray INCOMPLETE record. A mark set before marks named a cause still refuses
//! the submit and files the stop as a lost step.

use std::cell::RefCell;
use std::path::Path;

use craft_review::filing::{StopCause, UNFINISHED, Writer};
use serde_json::{Value, json};

use super::super::Refusal;
use super::{KINDS, marked, not_run};
use crate::run::lock::submitting;
use crate::run::locked_tests::{held_now, holds};
use crate::unfinished::Kind;
use crate::unfinished::tests::{rows, store_of};

/// The store's writer, noting whether the run's lock was held at each write.
struct Probe<'a> {
    run: &'a Path,
    inner: craft_review::filing::StoreWriter,
    held: RefCell<Vec<bool>>,
}

impl Writer for Probe<'_> {
    fn write(
        &self,
        call: &craft_review::filing::Call<'_>,
    ) -> Result<Value, craft_review::filing::WriteError> {
        self.held.borrow_mut().push(held_now(self.run));
        self.inner.write(call)
    }
}

/// A plain submit of `kind` on `run`, whose step must not run: the refusal.
fn refused(kind: Kind, run: &Path, w: &dyn Writer) -> (anyhow::Error, Vec<bool>) {
    let (got, seen) = holds(|| {
        submitting(run, false, (kind, w), || -> anyhow::Result<()> {
            panic!("a marked run's plain submit takes nothing")
        })
    });
    (got.unwrap_err().error, seen)
}

#[test]
fn a_refused_submit_files_the_stop_under_the_hold_that_refused_it() {
    for kind in KINDS {
        let (dir, repo, store) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        let filing = store_of(store.path());
        marked(kind, (dir.path(), repo.path()), &filing, StopCause::Limit);
        let probe = Probe {
            run: dir.path(),
            inner: store_of(store.path()),
            held: RefCell::default(),
        };
        let (e, seen) = refused(kind, dir.path(), &probe);
        let refusal = e.downcast_ref::<Refusal>().expect("refused");
        assert!(
            refusal.filed.lost.is_empty(),
            "{kind:?}: {:?}",
            refusal.filed
        );
        assert_eq!(seen, [true, true], "{kind:?}: one hold of the lock");
        assert!(
            !probe.held.borrow().is_empty() && probe.held.borrow().iter().all(|h| *h),
            "{kind:?}: filed while the refusing hold stands: {:?}",
            probe.held.borrow()
        );
        assert_eq!(rows(store.path()).len(), 1, "{kind:?}");
        assert!(craft_step::recovered::marked(dir.path()), "{kind:?}");
    }
}

/// The run's state in `dir` marked as a binary before marks named a cause marked it.
fn marked_before_causes(dir: &Path) {
    let path = dir.join("state.json");
    let unmarked = craft_step::recovered::unmarked(&std::fs::read(&path).unwrap()).into_owned();
    let set = craft_step::recovered::with_mark(&unmarked, "gone").unwrap();
    let text = String::from_utf8(set.into_owned()).unwrap();
    let old = text.replace("\"recoveredStop\": \"gone\"", "\"recoveredStop\": true");
    assert_ne!(old, text);
    std::fs::write(&path, old).unwrap();
}

#[test]
fn a_mark_set_before_marks_named_a_cause_still_refuses_and_files_a_lost_step() {
    for kind in KINDS {
        let (dir, repo, store) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        let w = store_of(store.path());
        marked(kind, (dir.path(), repo.path()), &w, StopCause::Limit);
        marked_before_causes(dir.path());
        assert!(craft_step::recovered::marked(dir.path()), "{kind:?}");
        let (e, _) = refused(kind, dir.path(), &w);
        assert!(e.downcast_ref::<Refusal>().is_some(), "{kind:?}: {e:#}");
        assert_eq!(
            not_run(store.path()),
            [json!([UNFINISHED, StopCause::Step.note()])],
            "{kind:?}"
        );
    }
}

//! A recovery holds the run's step lock, which a submit still running on the lost step holds
//! across its whole step (realm @nick/craft, node #841): it waits for that submit, reads the
//! status, refiles the record and files the INCOMPLETE one all under it, and a lock it cannot have
//! leaves completion unknown, nothing read or filed (#731).

use std::cell::RefCell;
use std::path::Path;

use anyhow::Result;
use craft_step::claude::lock::Held;
use serde_json::{Value, json};

use super::super::super::reviewed::{Binary, ended};
use super::super::locked::{Watched, locked};
use super::{Fake, Unasked, args, finished, status};

#[test]
fn a_recovery_waits_while_a_submit_holds_the_run_s_lock() {
    let run = tempfile::tempdir().unwrap();
    let (taken, release) = (
        std::sync::mpsc::channel::<()>(),
        std::sync::mpsc::channel::<std::time::Instant>(),
    );
    let dir = run.path().to_path_buf();
    let submit = std::thread::spawn(move || {
        let held = craft_step::claude::lock::hold(&dir).unwrap();
        taken.0.send(()).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let released = std::time::Instant::now();
        drop(held);
        release.0.send(released).unwrap();
    });
    taken.1.recv().unwrap();
    let mut a = args(false, None, false);
    a.lost.run = run.path().to_path_buf();
    let f = Timed::new(Fake::default());
    let got = ended(&a, &f, &Unasked).unwrap();
    submit.join().unwrap();
    let released = release.1.recv().unwrap();
    assert!(
        f.read.borrow().is_some_and(|at| at >= released),
        "the status is read once the submit let the lock go: {got}"
    );
    assert_eq!(*f.under.borrow(), [("status", true)], "{got}");
}

#[test]
fn a_finished_run_s_record_is_refiled_under_the_run_s_lock() {
    let run = tempfile::tempdir().unwrap();
    let mut a = args(false, None, false);
    a.lost.run = run.path().to_path_buf();
    let f = Timed::new(Fake {
        status: Some(status(true, "failed", Some(&finished("failed")))),
        refiled: Some(json!({"done": true, "verdict": "Refiled"})),
        ..Fake::default()
    });
    let got = ended(&a, &f, &Unasked).unwrap();
    assert_eq!(got["step"]["verdict"], json!("Refiled"), "{got}");
    assert_eq!(*f.under.borrow(), [("status", true), ("refile", true)]);
}

#[test]
fn an_unfinished_run_s_incomplete_record_is_filed_under_the_run_s_lock() {
    let (run, repo, store) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    std::fs::write(run.path().join("state.json"), "{}").unwrap();
    let inner = crate::unfinished::tests::store_of(store.path());
    let ctx = craft_review::filing::Ctx {
        repo: repo.path().display().to_string(),
        root: Some(String::new()),
        craft_version: "0.62.0".into(),
        ..craft_review::filing::Ctx::default()
    };
    let step = json!({"run": run.path(), "done": false, "tasks": [], "phase": "scout"});
    craft_review::filing::open(run.path(), ctx, "", &step, &inner);
    let w = Watched {
        run: run.path(),
        inner: &inner,
        held: RefCell::new(Vec::new()),
    };
    let mut a = args(false, Some("weekly"), false);
    a.lost.run = run.path().to_path_buf();
    let f = Timed::new(Fake {
        status: Some(status(false, "none", None)),
        ..Fake::default()
    });
    let got = ended(&a, &f, &w).unwrap();
    assert_eq!(
        (&got["ending"], &got["filed"]["filed"]),
        (&json!("stopped"), &json!(true)),
        "{got}"
    );
    let held = w.held.borrow();
    assert!(
        !held.is_empty() && held.iter().all(|h| *h),
        "every write under the lock: {held:?}"
    );
    assert!(!locked(run.path()), "let go once the recovery is done");
}

/// [`Fake`] saying when its status was read, and whether the run's lock was held at its status
/// read and its refile.
struct Timed {
    read: RefCell<Option<std::time::Instant>>,
    under: RefCell<Vec<(&'static str, bool)>>,
    inner: Fake,
}

impl Timed {
    fn new(inner: Fake) -> Self {
        Self {
            read: RefCell::new(None),
            under: RefCell::new(Vec::new()),
            inner,
        }
    }
}

impl Binary for Timed {
    fn status(&self, run: &Path) -> Result<Value> {
        *self.read.borrow_mut() = Some(std::time::Instant::now());
        self.under.borrow_mut().push(("status", locked(run)));
        self.inner.status(run)
    }
    fn brief(&self, run: &Path) -> Result<Value> {
        self.inner.brief(run)
    }
    fn refile(&self, run: &Path) -> Result<Value> {
        self.under.borrow_mut().push(("refile", locked(run)));
        self.inner.refile(run)
    }
    fn hold(&self, run: &Path) -> Result<Held> {
        self.inner.hold(run)
    }
}

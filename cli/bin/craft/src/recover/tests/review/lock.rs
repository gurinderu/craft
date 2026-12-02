//! A recovery holds the run's step lock, which a submit still running on the lost step holds
//! across its whole step (realm @nick/craft, node #841): it waits for that submit, and a lock it
//! cannot have leaves completion unknown, nothing read or filed (#731).

use std::cell::RefCell;
use std::path::Path;

use anyhow::Result;
use craft_step::claude::lock::Held;
use serde_json::{Value, json};

use super::super::super::reviewed::{Binary, ended};
use super::{Fake, Unasked, args, status};

#[test]
fn a_run_whose_lock_cannot_be_had_is_unknown_and_nothing_is_read_or_filed() {
    for brief in [false, true] {
        let f = Fake {
            status: Some(status(false, "none", None)),
            briefs: vec![json!({"done": false})].into(),
            locked: true,
            ..Fake::default()
        };
        let got = ended(&args(false, Some("weekly"), brief), &f, &Unasked).unwrap();
        assert_eq!(
            (&got["ending"], &got["cause"]),
            (&json!("unknown"), &json!("limit")),
            "{got}"
        );
        assert!(got["failure"].as_str().unwrap().contains("45s"), "{got}");
        assert_eq!(*f.asked.borrow(), ["hold"]);
    }
}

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
    let read = RefCell::new(None);
    let held = RefCell::new(false);
    let f = Timed {
        read: &read,
        held: &held,
        inner: Fake::default(),
    };
    let got = ended(&a, &f, &Unasked).unwrap();
    submit.join().unwrap();
    let released = release.1.recv().unwrap();
    assert!(
        read.borrow().is_some_and(|at| at >= released),
        "the status is read once the submit let the lock go: {got}"
    );
    assert!(*held.borrow(), "and read with the lock held: {got}");
}

/// [`Fake`] saying when its status was read, and whether the run's lock was held then.
struct Timed<'a> {
    read: &'a RefCell<Option<std::time::Instant>>,
    held: &'a RefCell<bool>,
    inner: Fake,
}

impl Binary for Timed<'_> {
    fn status(&self, run: &Path) -> Result<Value> {
        *self.read.borrow_mut() = Some(std::time::Instant::now());
        let lock = std::fs::File::open(craft_step::claude::lock::file(run))?;
        *self.held.borrow_mut() = matches!(lock.try_lock(), Err(std::fs::TryLockError::WouldBlock));
        self.inner.status(run)
    }
    fn brief(&self, run: &Path) -> Result<Value> {
        self.inner.brief(run)
    }
    fn refile(&self, run: &Path) -> Result<Value> {
        self.inner.refile(run)
    }
    fn hold(&self, run: &Path) -> Result<Held> {
        self.inner.hold(run)
    }
}

//! A step whose response was lost, whose recovery then meets the run's lock another process holds
//! past the wait: the recovery never ran, so the run is answered busy — nothing filed or marked,
//! the run command exiting 75 for its caller to try again — never as of unknown completion.
use std::marker::PhantomData;

use craft_step::handoff::HandoffError;

use super::*;
use crate::run::protocol::Lifecycle;

/// [`Fake`]'s start, every step's response lost, its recovery kept from the run's lock — or,
/// `broken`, failing otherwise.
struct LostThenHeld<L> {
    inner: Fake,
    broken: bool,
    life: PhantomData<L>,
}

impl<L: Lifecycle> Protocol for LostThenHeld<L> {
    type Life = L;

    fn start(&self, cancel: &Cancel, taken: &dyn Fn()) -> Result<Value> {
        self.inner.start(cancel, taken)
    }
    fn submit(&self, _: &Path, _: &Said) -> Stepped<Value> {
        Err(anyhow::anyhow!("the step's response was lost").into())
    }
    fn recover(&self, run: &Path, _: &Seen<'_>, _: Option<Held>) -> Result<Value> {
        if self.broken {
            bail!("the lock file could not be written: read-only");
        }
        Err(crate::run::not_held(
            run,
            HandoffError::Busy {
                path: craft_step::claude::lock::file(run),
                source: std::io::Error::other("another step held it for over 45s"),
            },
        ))
    }
    fn comment(&self, _: &Path) -> Result<Value> {
        bail!("not asked")
    }
    fn unfinished(&self, _: &Path, not_run: &[&str]) -> Option<Vec<String>> {
        self.inner.filed.borrow_mut().push(not_run.join(" | "));
        Some(Vec::new())
    }
}

async fn a_recovery_kept_from_the_lock_ends_busy<L: Lifecycle>() {
    for resume in [false, true] {
        let bench = Bench::new(HostKind::Codex);
        let f = LostThenHeld::<L> {
            inner: bench.fake(vec![Spec("a", "do a", None)]),
            broken: false,
            life: PhantomData,
        };
        let run = bench.path("run");
        let (a, code) = bench
            .drive_exit_from(&f, resume.then_some(run.as_path()), false)
            .await;
        let name = L::NAME;
        assert_eq!(code, crate::run::BUSY_EXIT, "{name} {resume}: {}", a.text);
        assert!(
            a.text.contains(&format!(
                "{name} could not recover its lost step: another process holds the run in {} (taking the run's lock in ",
                run.display()
            )),
            "{name} {resume}: {}",
            a.text
        );
        assert!(!a.text.contains("unknown"), "{name} {resume}: {}", a.text);
        assert!(
            f.inner.filed.borrow().is_empty(),
            "{name} {resume}: nothing filed: {:?}",
            f.inner.filed.borrow()
        );
    }
}

#[tokio::test]
async fn a_review_recovery_kept_from_the_lock_ends_busy() {
    a_recovery_kept_from_the_lock_ends_busy::<crate::run::protocol::Review>().await;
}

#[tokio::test]
async fn a_triage_recovery_kept_from_the_lock_ends_busy() {
    a_recovery_kept_from_the_lock_ends_busy::<crate::run::triage::Triage>().await;
}

#[tokio::test]
async fn an_audit_recovery_kept_from_the_lock_ends_busy() {
    a_recovery_kept_from_the_lock_ends_busy::<crate::run::audit::Audit>().await;
}

/// A recovery that failed for any other reason is no busy run: its completion is unknown, and the
/// run command exits as a failure, never as one to try again.
#[tokio::test]
async fn a_recovery_that_failed_otherwise_is_not_busy() {
    let bench = Bench::new(HostKind::Codex);
    let f = LostThenHeld::<crate::run::triage::Triage> {
        inner: bench.fake(vec![Spec("a", "do a", None)]),
        broken: true,
        life: PhantomData,
    };
    let (a, code) = bench.drive_exit_from(&f, None, false).await;
    assert_eq!(code, 1, "{}", a.text);
    assert!(a.text.contains("read-only"), "{}", a.text);
    assert!(!a.text.contains("another process holds"), "{}", a.text);
}

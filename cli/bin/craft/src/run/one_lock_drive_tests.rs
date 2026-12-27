//! A native driver's step that fails under the run's lock hands that very hold to its recovery
//! (realm @nick/craft, node #893): another process trying the run's lock between the failed step
//! and the recovery's status read is kept out — busy —, so it cannot move the run on and have the
//! recovery mark and file a stop on a live run; the recovery takes no second lock of its own, its
//! review refile included; and the lock is let go once the recovery ends.
use std::marker::PhantomData;
use std::time::Duration;

use craft_review::filing::UNFINISHED;
use craft_step::handoff::HandoffError;

use super::*;
use crate::run::Waiting;
use crate::run::locked_tests::held_now;
use crate::run::protocol::Lifecycle;
use crate::unfinished::Kind;
use crate::unfinished::tests::{rows, store_of};

/// Every submit failing under the run's lock as a step whose response was lost does, and the
/// kind's real recovery filing into `store`, a contender trying the run's lock as it begins.
struct Gap<'a, L> {
    inner: Fake,
    kind: Kind,
    store: &'a Path,
    /// For each recovery, whether the contender was kept out of the run's lock as it began.
    kept_out: RefCell<Vec<bool>>,
    life: PhantomData<L>,
}

/// Whether another holder of `run`'s lock — a second driver, which `flock` tells apart by its
/// open file as it tells processes apart — is kept out of it now: busy at once.
fn contender_kept_out(run: &Path) -> bool {
    matches!(
        craft_step::claude::lock::hold_within(run, Duration::ZERO),
        Err(HandoffError::Busy { .. })
    )
}

/// Whether `run`'s lock is let go within a second: a process another test spawns meanwhile holds
/// every open file of this one until it execs, so a moment's hold is no hold of the driver's.
fn let_go(run: &Path) -> bool {
    (0..200).any(|_| {
        let free = !held_now(run);
        if !free {
            std::thread::sleep(Duration::from_millis(5));
        }
        free
    })
}

impl<L: Lifecycle> Protocol for Gap<'_, L> {
    type Life = L;

    fn start(&self, cancel: &Cancel, taken: &dyn Fn()) -> Result<Value> {
        self.inner.start(cancel, taken)
    }
    fn submit(&self, run: &Path, said: &Said) -> Stepped<Value> {
        self.inner.submits.borrow_mut().push(said.clone());
        let w = store_of(self.store);
        crate::run::lock::submitting(run, said.resume, (self.kind, &w), || -> Result<Value> {
            bail!("lost submit response")
        })
    }
    fn recover(&self, run: &Path, seen: &Seen<'_>, held: Option<Held>) -> Result<Value> {
        self.kept_out.borrow_mut().push(contender_kept_out(run));
        let w = store_of(self.store);
        match self.kind {
            Kind::Review => crate::recover::review_ending(
                &crate::run::protocol::review_told(None, run, seen),
                &w,
                held,
            ),
            Kind::Triage => crate::recover::triage_ending(&seen.told(run), &w, held),
            Kind::Audit => crate::recover::audit_ending(
                &crate::recover::AuditRecoverArgs {
                    lost: seen.told(run),
                    craft_root: None,
                },
                &w,
                held,
            ),
        }
    }
    fn comment(&self, _: &Path) -> Result<Value> {
        bail!("not asked")
    }
    fn unfinished(&self, _: &Path, _: &[&str]) -> Option<Vec<String>> {
        panic!("the recovery files the stop, never the loop")
    }
}

/// A lost submit of a `kind` run laid out unfinished in `run`: the contender kept out at the
/// recovery, which stops the run, files its INCOMPLETE record once and marks it — under the hold
/// the submit failed with, never waiting on a lock of its own —, the lock let go after.
async fn a_lost_submit_hands_its_lock_to_the_recovery<L: Lifecycle>(
    kind: Kind,
    lay: impl FnOnce(&Path, &Path, &Path),
) {
    // A recovery that tried the run's lock again would wait on the hold it was handed: busy.
    let _short = Waiting::at_most(Duration::from_millis(200));
    let bench = Bench::new(HostKind::Codex);
    let (repo, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let run = bench.path("run");
    lay(&run, repo.path(), store.path());
    let gap = Gap::<L> {
        inner: bench.fake(vec![Spec("a", "do a", None)]),
        kind,
        store: store.path(),
        kept_out: RefCell::default(),
        life: PhantomData,
    };
    let a = bench.drive(&gap).await;
    assert!(!a.finished, "{kind:?}: {}", a.text);
    assert_eq!(
        *gap.kept_out.borrow(),
        [true],
        "{kind:?}: another driver took the run between the failed step and its recovery"
    );
    assert!(
        !a.text.contains("another process holds"),
        "{kind:?}: {}",
        a.text
    );
    assert!(
        a.text.contains("lost submit response"),
        "{kind:?}: {}",
        a.text
    );
    let records = rows(store.path());
    assert_eq!(records.len(), 1, "{kind:?}: one record: {records:?}");
    assert!(
        craft_step::recovered::marked(&run),
        "{kind:?}: the stop marked"
    );
    assert!(let_go(&run), "{kind:?}: the lock let go once recovered");
}

#[tokio::test]
async fn a_lost_review_submit_hands_its_lock_to_the_recovery() {
    a_lost_submit_hands_its_lock_to_the_recovery::<crate::run::protocol::Review>(
        Kind::Review,
        |run, repo, store| {
            super::recovered_review::laid(run, repo, Some(&store_of(store)), "verify", None);
        },
    )
    .await;
}

#[tokio::test]
async fn a_lost_triage_submit_hands_its_lock_to_the_recovery() {
    a_lost_submit_hands_its_lock_to_the_recovery::<crate::run::triage::Triage>(
        Kind::Triage,
        |run, repo, _| super::recovered_real::lay(Kind::Triage, run, repo),
    )
    .await;
}

#[tokio::test]
async fn a_lost_audit_submit_hands_its_lock_to_the_recovery() {
    a_lost_submit_hands_its_lock_to_the_recovery::<crate::run::audit::Audit>(
        Kind::Audit,
        |run, repo, _| super::recovered_real::lay(Kind::Audit, run, repo),
    )
    .await;
}

/// A lost submit of a review the binary finished whose record did not land: its recovery files
/// the record again through `submit --resume` under the hold the submit failed with, taking no
/// lock of its own, and the loop ends on the finished step.
#[tokio::test]
async fn a_review_refiled_after_a_lost_submit_is_refiled_under_the_hold_it_was_handed() {
    let _short = Waiting::at_most(Duration::from_millis(200));
    let bench = Bench::new(HostKind::Codex);
    let (repo, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let run = bench.path("run");
    super::recovered_review::finished_unfiled(&run, repo.path());
    let gap = Gap::<crate::run::protocol::Review> {
        inner: bench.fake(vec![Spec("a", "do a", None)]),
        kind: Kind::Review,
        store: store.path(),
        kept_out: RefCell::default(),
        life: PhantomData,
    };
    let a = bench.drive(&gap).await;
    assert!(a.finished, "{}", a.text);
    assert_eq!(*gap.kept_out.borrow(), [true]);
    let step = a.step.as_ref().unwrap();
    assert_eq!(
        (&step["verdict"], &step["filing"]["record"]),
        (&json!("Approve"), &json!("filed")),
        "{step}"
    );
    assert_eq!(rows(store.path()).len(), 1);
    assert!(let_go(&run), "the lock let go once recovered");
    assert!(
        !rows(store.path())[0]["notRun"]
            .as_array()
            .is_some_and(|n| n.iter().any(|l| l == UNFINISHED)),
        "the finished run's own record"
    );
}

/// The round's degraded notes of a submit lost under the run's lock wait in the run's own notes
/// file — the one a recovery's refiling and a resume read —, not set aside where no step holding
/// the run reads them until its next snapshot.
#[tokio::test]
async fn a_lost_submit_s_notes_are_kept_in_the_run_s_own_file_under_its_hold() {
    let bench = Bench::new(HostKind::Codex);
    let (repo, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let run = bench.path("run");
    super::recovered_real::lay(Kind::Triage, &run, repo.path());
    let gap = Gap::<crate::run::triage::Triage> {
        inner: bench.fake(vec![Spec("n", "do n", Some("nix-reviewer"))]),
        kind: Kind::Triage,
        store: store.path(),
        kept_out: RefCell::default(),
        life: PhantomData,
    };
    let a = bench.drive(&gap).await;
    assert!(!a.finished, "{}", a.text);
    let said = gap.inner.submits.borrow();
    let notes = &said.last().unwrap().degraded;
    assert!(!notes.is_empty(), "the round said a note: {said:?}");
    assert_eq!(
        craft_step::noted::left(&run),
        Some(craft_step::noted::file(&run)),
        "kept in the run's own file"
    );
    let kept = craft_step::noted::kept(&run).unwrap();
    assert!(notes.iter().all(|n| kept.contains(n)), "{kept:?}");
}

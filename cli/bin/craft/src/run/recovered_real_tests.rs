//! The native loop over a real triage's and a real audit's state, its submit's response lost and
//! the run recovered by `craft <kind> recover`'s own code ([`crate::recover`]) into a real run
//! store: a run the binary did not end is stopped once, its INCOMPLETE record filed for the cause
//! the loop saw and its stop marked, so a later plain submit is refused and files nothing; a run
//! whose lock cannot be had is of unknown completion, nothing filed, nothing marked.
use std::marker::PhantomData;

use craft_review::filing::{StopCause, UNFINISHED};

use super::*;
use crate::run::protocol::Lifecycle;
use crate::run::refiled::Refusal;
use crate::unfinished::Kind;
use crate::unfinished::tests::{kinds, rows, store_of, triage};

/// [`Fake`]'s start over a run laid out in the kind's own state, every submit's response lost, and
/// the kind's real recovery filing into `store`.
struct Real<'a, L> {
    inner: Fake,
    kind: Kind,
    store: &'a Path,
    life: PhantomData<L>,
}

impl<L: Lifecycle> Protocol for Real<'_, L> {
    type Life = L;

    fn start(&self, cancel: &Cancel, taken: &dyn Fn()) -> Result<Value> {
        self.inner.start(cancel, taken)
    }
    fn submit(&self, _: &Path, said: &Said) -> Stepped<Value> {
        self.inner.submits.borrow_mut().push(said.clone());
        Err(anyhow::anyhow!("lost submit response").into())
    }
    fn recover(&self, run: &Path, seen: &Seen<'_>, held: Option<Held>) -> Result<Value> {
        let w = store_of(self.store);
        if self.kind == Kind::Audit {
            let a = crate::recover::AuditRecoverArgs {
                lost: seen.told(run),
                craft_root: None,
            };
            return crate::recover::audit_ending(&a, &w, held);
        }
        crate::recover::triage_ending(&seen.told(run), &w, held)
    }
    fn comment(&self, _: &Path) -> Result<Value> {
        bail!("not asked")
    }
    fn unfinished(&self, _: &Path, _: &[&str]) -> Option<Vec<String>> {
        panic!("no review fallback for a {:?}", self.kind)
    }
}

/// The bench's run laid out as a `kind` the binary has not ended, keyed to `repo`.
pub(super) fn lay(kind: Kind, run: &Path, repo: &Path) {
    if kind == Kind::Audit {
        kinds::audit(run, repo, craft_audit::state::Phase::Verify);
    } else {
        triage(run, repo, craft_triage::run::Phase::Validate, true);
    }
}

/// The one record file the store holds.
fn record(store: &Path) -> Value {
    let files: Vec<PathBuf> = std::fs::read_dir(store)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    assert_eq!(files.len(), 1, "{files:?}");
    serde_json::from_str(&std::fs::read_to_string(&files[0]).unwrap()).unwrap()
}

async fn stops_once_for_the_cause_seen<L: Lifecycle>(kind: Kind) {
    // The pace gives up on the request rate when every task in flight keeps being refused for it
    // (`paced_drive_tests.rs`): its stop is the rate's, never the usage limit (realm @nick/craft,
    // node #921).
    let rated = || {
        ["a", "b", "c"]
            .into_iter()
            .map(|id| Spec(id, "RATE-ALWAYS", None))
            .collect()
    };
    for (specs, cause) in [
        (vec![Spec("a", "do a", None)], StopCause::Step),
        (vec![Spec("a", "LIMIT", None)], StopCause::Limit),
        (rated(), StopCause::Rate),
    ] {
        let mut bench = Bench::new(HostKind::Codex);
        bench.concurrency = 2;
        let (repo, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let run = bench.path("run");
        lay(kind, &run, repo.path());
        let real = Real::<L> {
            inner: bench.fake(specs),
            kind,
            store: store.path(),
            life: PhantomData,
        };
        let a = bench.drive(&real).await;
        assert!(!a.finished, "{kind:?}: {}", a.text);
        for said in [
            "lost submit response; the binary reports phase ",
            "The stop's INCOMPLETE record is in the run store.",
        ] {
            assert!(a.text.contains(said), "{kind:?}: {said}: {}", a.text);
        }
        assert_eq!(rows(store.path()).len(), 1, "{kind:?}: one record");
        let rec = record(store.path());
        assert_eq!(
            (&rec["verdict"], &rec["notRun"]),
            (&json!("INCOMPLETE"), &json!([UNFINISHED, cause.note()])),
            "{kind:?}: the stop's cause is what the loop saw: {rec}"
        );
        let mark = craft_step::recovered::read(&run);
        assert_eq!(
            mark.as_ref().and_then(|m| m.cause()),
            Some(crate::unfinished::cause::key(cause)),
            "{kind:?}: the stop is marked for its cause"
        );
        // A plain submit still on its way is refused under the run's lock, and files the stop
        // once: the record already in the store stands for it.
        let refused = crate::run::lock::submitting(
            &run,
            false,
            (kind, &store_of(store.path())),
            || -> Result<Value> { panic!("a marked run takes no plain submit") },
        )
        .unwrap_err();
        assert!(
            refused.error.downcast_ref::<Refusal>().is_some(),
            "{refused:#}"
        );
        assert_eq!(
            rows(store.path()).len(),
            1,
            "{kind:?}: the refusal filed nothing new"
        );
        // A second recovery of the same stop files no second record.
        let again = bench.drive_from(&real, Some(&run)).await;
        assert!(!again.finished, "{kind:?}: {}", again.text);
        assert_eq!(
            rows(store.path()).len(),
            1,
            "{kind:?}: one record of one stop"
        );
    }
}

#[tokio::test]
async fn a_triage_the_binary_did_not_end_is_stopped_once_for_the_cause_seen() {
    stops_once_for_the_cause_seen::<crate::run::triage::Triage>(Kind::Triage).await;
}

#[tokio::test]
async fn an_audit_the_binary_did_not_end_is_stopped_once_for_the_cause_seen() {
    stops_once_for_the_cause_seen::<crate::run::audit::Audit>(Kind::Audit).await;
}

async fn unknown_when_its_lock_cannot_be_had<L: Lifecycle>(kind: Kind) {
    let bench = Bench::new(HostKind::Codex);
    let (repo, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let run = bench.path("run");
    lay(kind, &run, repo.path());
    // The lock's file cannot be opened: the recovery cannot have the run's lock.
    std::fs::create_dir(craft_step::claude::lock::file(&run)).unwrap();
    let real = Real::<L> {
        inner: bench.fake(vec![Spec("a", "do a", None)]),
        kind,
        store: store.path(),
        life: PhantomData,
    };
    let a = bench.drive(&real).await;
    assert!(!a.finished, "{kind:?}: {}", a.text);
    for said in [
        "lost submit response; lock unavailable: taking the run's lock in ",
        "completion could not be established; no fallback record was filed",
    ] {
        assert!(a.text.contains(said), "{kind:?}: {said}: {}", a.text);
    }
    assert!(rows(store.path()).is_empty(), "{kind:?}: nothing filed");
    assert!(
        !craft_step::recovered::marked(&run),
        "{kind:?}: nothing marked"
    );
}

#[tokio::test]
async fn a_triage_whose_lock_cannot_be_had_is_of_unknown_completion() {
    unknown_when_its_lock_cannot_be_had::<crate::run::triage::Triage>(Kind::Triage).await;
}

#[tokio::test]
async fn an_audit_whose_lock_cannot_be_had_is_of_unknown_completion() {
    unknown_when_its_lock_cannot_be_had::<crate::run::audit::Audit>(Kind::Audit).await;
}

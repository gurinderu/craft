//! A resume the binary refuses outright — the review's checkout moved, a state of another format, an
//! audit cut during its gate — took nothing of the run: it is answered as that
//! refusal, never recovered as a lost step, nothing filed or marked and no resume offered. An audit
//! cut during its gate is answered from the refusal itself, never from its state, which another
//! process may hold; one another process holds is answered busy, cut or not.
use std::marker::PhantomData;

use craft_step::handoff::HandoffError;

use super::*;
use crate::run::protocol::Lifecycle;
use crate::run::untaken::Untaken;

/// A resume's error as the real submit makes it when its step took nothing of the run.
fn untaken(e: impl Into<anyhow::Error>) -> anyhow::Error {
    Untaken(e.into()).into()
}

/// [`Fake`]'s start, every resume failing as `refusal` makes it.
struct Refusing<L> {
    inner: Fake,
    refusal: fn(&Path) -> anyhow::Error,
    recovered: std::cell::Cell<bool>,
    life: PhantomData<L>,
}

impl<L: Lifecycle> Protocol for Refusing<L> {
    type Life = L;

    fn start(&self, cancel: &Cancel, taken: &dyn Fn()) -> Result<Value> {
        self.inner.start(cancel, taken)
    }
    fn submit(&self, run: &Path, said: &Said) -> Stepped<Value> {
        self.inner.submits.borrow_mut().push(said.clone());
        Err((self.refusal)(run).into())
    }
    fn recover(&self, _: &Path, _: &Seen<'_>, _: Option<Held>) -> Result<Value> {
        self.recovered.set(true);
        bail!("a refused resume is not recovered")
    }
    fn comment(&self, _: &Path) -> Result<Value> {
        bail!("not asked")
    }
    fn unfinished(&self, _: &Path, not_run: &[&str]) -> Option<Vec<String>> {
        self.inner.filed.borrow_mut().push(not_run.join(" | "));
        Some(Vec::new())
    }
}

/// The resume of the bench's run through `refusal`: its answer, and whether it was recovered or
/// filed.
async fn resumed<L: Lifecycle>(
    bench: &Bench,
    refusal: fn(&Path) -> anyhow::Error,
) -> (Answer, bool, Vec<String>) {
    let f = Refusing::<L> {
        inner: bench.fake(vec![Spec("a", "do a", None)]),
        refusal,
        recovered: std::cell::Cell::new(false),
        life: PhantomData,
    };
    let a = bench.drive_from(&f, Some(&bench.path("run"))).await;
    let filed = f.inner.filed.borrow().clone();
    (a, f.recovered.get(), filed)
}

async fn a_refused_resume_is_answered_as_refused<L: Lifecycle>(
    refusal: fn(&Path) -> anyhow::Error,
    said: &str,
) {
    let bench = Bench::new(HostKind::Codex);
    let (a, recovered, filed) = resumed::<L>(&bench, refusal).await;
    let name = L::NAME;
    assert!(!a.finished, "{name}: {}", a.text);
    let refused = format!("{name} could not resume: {said}");
    assert!(a.text.contains(&refused), "{name}: {refused}: {}", a.text);
    assert!(!recovered, "{name}: a refused resume is not recovered");
    assert!(filed.is_empty(), "{name}: nothing filed: {filed:?}");
    assert!(
        !craft_step::recovered::marked(&bench.path("run")),
        "{name}: not marked"
    );
    for unsaid in ["To resume it", "Telemetry"] {
        assert!(!a.text.contains(unsaid), "{name}: {unsaid}: {}", a.text);
    }
    if name != "review" {
        assert!(
            a.text.contains(crate::run::stepped::DECLINED),
            "{name}: {}",
            a.text
        );
    }
}

#[tokio::test]
async fn a_review_resume_over_a_moved_checkout_is_answered_as_refused() {
    let moved = |_: &Path| {
        untaken(craft_review::Error::Step(
            craft_review::step::StepError::Moved {
                old: "aaa".into(),
                new: "bbb".into(),
            },
        ))
    };
    a_refused_resume_is_answered_as_refused::<crate::run::protocol::Review>(
        moved,
        "HEAD moved since this run stopped (aaa → bbb); start a new review",
    )
    .await;
}

#[tokio::test]
async fn a_triage_resume_of_a_state_of_another_format_is_answered_as_refused() {
    let other = |run: &Path| {
        untaken(craft_triage::TriageError::State(
            craft_triage::state::StateError::Version {
                path: run.join("state.json"),
                found: 999,
            },
        ))
    };
    a_refused_resume_is_answered_as_refused::<crate::run::triage::Triage>(other, "").await;
}

#[tokio::test]
async fn an_audit_resume_of_a_state_of_another_format_is_answered_as_refused() {
    let other = |run: &Path| {
        untaken(craft_audit::AuditError::State(
            craft_audit::state::StateError::Version {
                path: run.join("state.json"),
                found: 999,
            },
        ))
    };
    a_refused_resume_is_answered_as_refused::<crate::run::audit::Audit>(other, "").await;
}

#[tokio::test]
async fn an_audit_resume_refused_as_cut_during_its_gate_says_so_from_the_refusal() {
    let bench = Bench::new(HostKind::Codex);
    // The run's state says nothing of a cut: the answer is the refusal's, not the state's.
    let cut = |run: &Path| untaken(craft_audit::AuditError::GateCut(run.to_owned()));
    let (a, recovered, filed) = resumed::<crate::run::audit::Audit>(&bench, cut).await;
    assert!(!a.finished, "{}", a.text);
    assert!(
        a.text.starts_with(&format!(
            "Audit stopped: the run in {} was cut short while its mechanical gate ran",
            bench.path("run").display()
        )),
        "{}",
        a.text
    );
    assert!(a.text.contains("Start a new audit"), "{}", a.text);
    assert!(!recovered && filed.is_empty(), "{filed:?}");
    assert!(!craft_step::recovered::marked(&bench.path("run")));
}

#[tokio::test]
async fn an_audit_cut_during_its_gate_that_another_process_holds_is_answered_busy() {
    let bench = Bench::new(HostKind::Codex);
    let run = bench.path("run");
    let repo = tempfile::tempdir().unwrap();
    crate::unfinished::tests::kinds::audit(&run, repo.path(), craft_audit::state::Phase::Lens);
    let mut state = craft_audit::state::load(&run).unwrap();
    state.gate_cut = true;
    craft_audit::state::save(&run, &state).unwrap();
    let busy = |run: &Path| {
        crate::run::lock::not_held(
            run,
            HandoffError::Busy {
                path: craft_step::claude::lock::file(run),
                source: std::io::Error::other("another step held it for over 45s"),
            },
        )
    };
    let (a, recovered, filed) = resumed::<crate::run::audit::Audit>(&bench, busy).await;
    assert!(!a.finished, "{}", a.text);
    for said in [
        "audit could not resume: another process holds the run in ",
        crate::run::stepped::BUSY,
    ] {
        assert!(a.text.contains(said), "{said}: {}", a.text);
    }
    assert!(!a.text.contains("cut short"), "{}", a.text);
    assert!(!recovered && filed.is_empty(), "{filed:?}");
}

/// A resume whose step changed the run before it failed is no refusal: it is recovered as a lost
/// step, as is an audit the binary ended already, which its status answers.
#[tokio::test]
async fn a_resume_that_took_something_or_an_audit_already_ended_is_recovered() {
    let bench = Bench::new(HostKind::Codex);
    let lost = |_: &Path| anyhow::anyhow!("the state could not be saved");
    let (_, recovered, _) = resumed::<crate::run::triage::Triage>(&bench, lost).await;
    assert!(recovered, "a lost resume is recovered");
    let bench = Bench::new(HostKind::Codex);
    let done = |run: &Path| untaken(craft_audit::AuditError::Done(run.to_owned()));
    let (_, recovered, _) = resumed::<crate::run::audit::Audit>(&bench, done).await;
    assert!(recovered, "a done audit is answered by its status");
    let bench = Bench::new(HostKind::Codex);
    let done = |run: &Path| untaken(craft_triage::TriageError::Done(run.to_owned()));
    let (_, recovered, _) = resumed::<crate::run::triage::Triage>(&bench, done).await;
    assert!(recovered, "a done triage is answered by its status");
    let bench = Bench::new(HostKind::Codex);
    let other = |run: &Path| untaken(craft_triage::TriageError::OtherJudges(run.to_owned()));
    let (_, recovered, _) = resumed::<crate::run::triage::Triage>(&bench, other).await;
    assert!(
        recovered,
        "a triage another release's judges finished is answered by its status"
    );
}

//! A resume naming a directory that does not exist is no lost step: there is no run to recover,
//! file or resume, and the answer says so — no status asked, no record, no telemetry lost.
use std::marker::PhantomData;

use super::*;
use crate::run::protocol::Lifecycle;

/// Every submit refused, as one on a directory with no run is.
struct Absent<L> {
    inner: Fake,
    recovered: std::cell::Cell<bool>,
    life: PhantomData<L>,
}

impl<L: Lifecycle> Protocol for Absent<L> {
    type Life = L;

    fn start(&self, cancel: &Cancel) -> Result<Value> {
        self.inner.start(cancel)
    }
    fn submit(&self, run: &Path, said: &Said) -> Result<Value> {
        self.inner.submits.borrow_mut().push(said.clone());
        bail!("{} holds no run (no state.json)", run.display())
    }
    fn recover(&self, _: &Path, _: &Seen<'_>) -> Result<Value> {
        self.recovered.set(true);
        bail!("no run is recovered")
    }
    fn comment(&self, _: &Path) -> Result<Value> {
        bail!("not asked")
    }
    fn unfinished(&self, _: &Path, not_run: &[&str]) -> Option<Vec<String>> {
        self.inner.filed.borrow_mut().push(not_run.join(" | "));
        Some(Vec::new())
    }
}

async fn a_resume_of_no_run_is_answered_no_such_run<L: Lifecycle>() {
    // No directory at the path, and a file there.
    for file in [false, true] {
        a_resume_of_no_run_directory::<L>(file).await;
    }
}

async fn a_resume_of_no_run_directory<L: Lifecycle>(file: bool) {
    let bench = Bench::new(HostKind::Codex);
    let f = Absent::<L> {
        inner: bench.fake(vec![Spec("a", "do a", None)]),
        recovered: std::cell::Cell::new(false),
        life: PhantomData,
    };
    let absent = bench.path("absent");
    if file {
        std::fs::write(&absent, "not a run").unwrap();
    }
    let a = bench.drive_from(&f, Some(&absent)).await;
    let name = L::NAME;
    assert!(!a.finished, "{name}: {}", a.text);
    let said = format!(
        "{name} could not resume: there is no run directory at {} (",
        absent.display()
    );
    assert!(a.text.contains(&said), "{name} {file}: {said}: {}", a.text);
    for unsaid in [
        "Telemetry",
        "completion could not be established",
        "--run '",
    ] {
        assert!(!a.text.contains(unsaid), "{name}: {unsaid}: {}", a.text);
    }
    assert!(!f.recovered.get(), "{name}: no recovery is asked");
    assert!(
        f.inner.filed.borrow().is_empty(),
        "{name}: nothing filed: {:?}",
        f.inner.filed.borrow()
    );
    assert_eq!(a.run, None, "{name}: no run named");
    if name != "review" {
        assert!(
            a.text.contains(crate::run::stepped::NO_RUN),
            "{name}: {}",
            a.text
        );
    }
}

#[tokio::test]
async fn a_review_resume_of_no_run_is_answered_no_such_run() {
    a_resume_of_no_run_is_answered_no_such_run::<crate::run::protocol::Review>().await;
}

#[tokio::test]
async fn a_triage_resume_of_no_run_is_answered_no_such_run() {
    a_resume_of_no_run_is_answered_no_such_run::<crate::run::triage::Triage>().await;
}

#[tokio::test]
async fn an_audit_resume_of_no_run_is_answered_no_such_run() {
    a_resume_of_no_run_is_answered_no_such_run::<crate::run::audit::Audit>().await;
}

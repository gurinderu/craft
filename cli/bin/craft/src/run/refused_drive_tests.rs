//! A plain submit the binary refused because a recovery run by hand marked the run stopped ends the
//! native run stopped, in the refusal's words and with how to resume it: that recovery filed the
//! run's stop, so no status is asked and nothing more is filed, whatever the kind.
use std::marker::PhantomData;

use super::*;
use crate::observed::fence::Refused;
use crate::run::protocol::Lifecycle;

/// [`Fake`]'s start, then a submit refused as a marked run refuses it.
struct Refusing<L> {
    inner: Fake,
    statused: std::cell::Cell<bool>,
    life: PhantomData<L>,
}

impl<L: Lifecycle> Protocol for Refusing<L> {
    type Life = L;

    fn start(&self, cancel: &Cancel) -> Result<Value> {
        self.inner.start(cancel)
    }
    fn submit(&self, run: &Path, said: &Said) -> Result<Value> {
        self.inner.submits.borrow_mut().push(said.clone());
        Err(Refused(run.to_owned()).into())
    }
    fn status(&self, _: &Path) -> Result<Value> {
        self.statused.set(true);
        bail!("a refused submit asks no status")
    }
    fn comment(&self, _: &Path) -> Result<Value> {
        bail!("not asked")
    }
    fn unfinished(&self, _: &Path, not_run: &[&str]) -> Option<Vec<String>> {
        self.inner.filed.borrow_mut().push(not_run.join(" | "));
        Some(Vec::new())
    }
}

async fn ends_stopped_filing_nothing<L: Lifecycle>() {
    let bench = Bench::new(HostKind::Codex);
    let f = Refusing::<L> {
        inner: bench.fake(vec![Spec("a", "do a", None)]),
        statused: std::cell::Cell::new(false),
        life: PhantomData,
    };
    let a = bench.drive(&f).await;
    let name = L::NAME;
    assert!(!a.finished, "{name}: {}", a.text);
    assert!(
        a.text
            .contains("was recovered as stopped after its driver lost a step"),
        "{name}: the refusal's words: {}",
        a.text
    );
    let run = bench.path("run");
    assert!(
        a.text.contains(&format!(
            "`craft review run --backend codex --run '{}'`",
            run.display()
        )),
        "{name}: how to resume it: {}",
        a.text
    );
    assert!(
        f.inner.filed.borrow().is_empty(),
        "{name}: {:?}",
        f.inner.filed.borrow()
    );
    assert!(!f.statused.get(), "{name}: no status is asked");
    let submits = f.inner.submits.borrow();
    assert!(
        submits.len() == 1 && !submits[0].resume,
        "{name}: one plain submit, no resume after it: {submits:?}"
    );
}

#[tokio::test]
async fn a_refused_review_submit_ends_stopped_and_files_nothing() {
    ends_stopped_filing_nothing::<crate::run::protocol::Review>().await;
}

#[tokio::test]
async fn a_refused_triage_submit_ends_stopped_and_files_nothing() {
    ends_stopped_filing_nothing::<crate::run::triage::Triage>().await;
}

#[tokio::test]
async fn a_refused_audit_submit_ends_stopped_and_files_nothing() {
    ends_stopped_filing_nothing::<crate::run::audit::Audit>().await;
}

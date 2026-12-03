//! A plain submit the binary refused because a recovery run by hand marked the run stopped ends the
//! native run stopped, in the refusal's words and with how to resume it in the kind's own command:
//! no status is asked, and the recovery's stop is filed again once — in case its own filing did
//! not land —, what came of it said beside the refusal, whatever the kind.
use std::marker::PhantomData;

use super::*;
use crate::observed::fence::Refused;
use crate::run::protocol::Lifecycle;
use crate::run::refiled::Refiled;

/// [`Fake`]'s start, then a submit refused as a marked run refuses it.
struct Refusing<L> {
    inner: Fake,
    statused: std::cell::Cell<bool>,
    refiled: RefCell<Vec<PathBuf>>,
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
    fn refiled(&self, run: &Path) -> Refiled {
        self.refiled.borrow_mut().push(run.to_owned());
        Refiled {
            line: "THE STOP'S RECORD, AS FILED AGAIN".into(),
            lost: vec!["the run record — the store is down".into()],
        }
    }
}

async fn ends_stopped_filing_the_stop_again<L: Lifecycle>() {
    let bench = Bench::new(HostKind::Codex);
    let f = Refusing::<L> {
        inner: bench.fake(vec![Spec("a", "do a", None)]),
        statused: std::cell::Cell::new(false),
        refiled: RefCell::default(),
        life: PhantomData,
    };
    let a = bench.drive(&f).await;
    let name = L::NAME;
    assert!(!a.finished, "{name}: {}", a.text);
    let run = bench.path("run");
    assert!(
        a.text.contains(&format!(
            "a recovery marked the run in {} stopped: ",
            run.display()
        )),
        "{name}: the refusal's words: {}",
        a.text
    );
    let quoted = run.display().to_string();
    assert!(
        a.text.contains(&format!(
            "`craft {name} run --backend codex --run '{quoted}'`"
        )),
        "{name}: how to resume it, in its own command: {}",
        a.text
    );
    // Only the review's own hint names the binary's resume of a review.
    let binary = format!("`craft review submit --run '{quoted}' --resume`");
    assert_eq!(
        a.text.contains(&binary),
        name == "review",
        "{name}: the kind's own resume hint: {}",
        a.text
    );
    assert_eq!(
        f.refiled.borrow().as_slice(),
        std::slice::from_ref(&run),
        "{name}: filed again once"
    );
    for said in [
        "THE STOP'S RECORD, AS FILED AGAIN",
        "the run record — the store is down",
    ] {
        assert!(a.text.contains(said), "{name}: {said}: {}", a.text);
    }
    assert!(
        !a.text.contains("was established"),
        "{name}: the stop's record is said in place of what was not established: {}",
        a.text
    );
    assert!(
        f.inner.filed.borrow().is_empty(),
        "{name}: no other stop is filed: {:?}",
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
async fn a_refused_review_submit_ends_stopped_and_files_the_stop_again() {
    ends_stopped_filing_the_stop_again::<crate::run::protocol::Review>().await;
}

#[tokio::test]
async fn a_refused_triage_submit_ends_stopped_and_files_the_stop_again() {
    ends_stopped_filing_the_stop_again::<crate::run::triage::Triage>().await;
}

#[tokio::test]
async fn a_refused_audit_submit_ends_stopped_and_files_the_stop_again() {
    ends_stopped_filing_the_stop_again::<crate::run::audit::Audit>().await;
}

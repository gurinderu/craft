//! The audit's ending through the shared loop: a finished pass answered complete only when it read
//! every file, judged every finding it had to and its report can be read; a stop, an INCOMPLETE
//! pass and a lost step never answered as a clean audit, and no recovery opens a pass unasked.
use super::*;

/// [`Fake`]'s tasks, then the audit's steps as told: the first submit's step, or its response
/// lost; and what the recovery of a lost step prints — none, its run cannot be read.
pub(super) struct Audit {
    inner: Fake,
    pub(super) first: Option<Value>,
    pub(super) ended: Option<Value>,
    pub(super) calls: RefCell<Vec<Said>>,
    /// The `notRun` of each stop the loop filed.
    pub(super) filed: RefCell<Vec<Vec<String>>>,
    /// How often a kept stop on the limit was filed again.
    pub(super) kept: RefCell<usize>,
}

impl Protocol for Audit {
    type Life = crate::run::audit::Audit;

    fn start(&self, cancel: &Cancel) -> Result<Value> {
        self.inner.start(cancel)
    }
    fn submit(&self, _: &Path, said: &Said) -> Stepped<Value> {
        self.calls.borrow_mut().push(said.clone());
        match (self.calls.borrow().len(), &self.first) {
            (1, Some(step)) => Ok(step.clone()),
            _ => Err(anyhow::anyhow!("lost submit response").into()),
        }
    }
    fn recover(&self, _: &Path, _: &Seen<'_>, _: Option<Held>) -> Result<Value> {
        Ok(self
            .ended
            .clone()
            .unwrap_or_else(|| crate::run::recovered::tests::unknown("lost status response")))
    }
    fn comment(&self, _: &Path) -> Result<Value> {
        bail!("an audit must not publish a review")
    }
    fn unfinished(&self, _: &Path, not_run: &[&str]) -> Option<Vec<String>> {
        let lines = not_run.iter().map(|l| (*l).to_owned()).collect();
        self.filed.borrow_mut().push(lines);
        Some(Vec::new())
    }
    fn kept_stop(&self, _: &Path) -> Option<Value> {
        *self.kept.borrow_mut() += 1;
        Some(json!({"filed": true, "lost": []}))
    }
}

pub(super) fn audit(b: &Bench) -> Audit {
    Audit {
        inner: b.fake(vec![Spec("a", "do a", None)]),
        first: None,
        ended: None,
        calls: RefCell::default(),
        filed: RefCell::default(),
        kept: RefCell::default(),
    }
}

/// A finished pass's step, its report written.
pub(super) fn pass(b: &Bench, extra: &Value) -> Value {
    let report = b.path("run/report.md");
    std::fs::write(&report, "## Verdict\n").unwrap();
    let mut step = json!({"run": b.path("run"), "done": true, "phase": "done", "pass": 1,
        "verdict": "Approve", "report": report, "filing": {"record": "filed", "lost": []}});
    for (k, v) in extra.as_object().unwrap() {
        step[k] = v.clone();
    }
    step
}

#[tokio::test]
async fn a_complete_pass_is_answered_with_its_verdict_report_and_degraded_notes() {
    let b = Bench::new(HostKind::Codex);
    let mut f = audit(&b);
    f.first = Some(pass(
        &b,
        &json!({"degraded": ["ran on the bare prompt"], "unverifiedLow": {"count": 2, "file": "/u.md"}}),
    ));
    let a = b.drive(&f).await;
    assert!(a.finished, "{}", a.text);
    for said in [
        "The audit is complete. Its verdict: Approve.",
        "report.md",
        "2 unverified Low and Info finding(s) are held apart in /u.md.",
        "Part of the audit ran weaker than asked:\n- ran on the bare prompt",
    ] {
        assert!(a.text.contains(said), "{said}: {}", a.text);
    }
    assert_eq!(a.step.unwrap()["verdict"], "Approve");
}

#[tokio::test]
async fn a_complete_pass_whose_record_did_not_land_says_how_to_file_it_again() {
    let b = Bench::new(HostKind::Codex);
    let mut f = audit(&b);
    f.first = Some(pass(
        &b,
        &json!({"filing": {"record": "failed", "lost": ["the run record — read-only"]}}),
    ));
    let a = b.drive(&f).await;
    assert!(a.finished, "{}", a.text);
    assert!(a.text.contains("the run record — read-only"), "{}", a.text);
    assert!(
        a.text
            .contains("The run record can be filed again: this command again"),
        "{}",
        a.text
    );
}

#[path = "failed_tests.rs"]
mod failed;

#[path = "incomplete_tests.rs"]
mod incomplete;

#[path = "recovery_tests.rs"]
mod recovery;

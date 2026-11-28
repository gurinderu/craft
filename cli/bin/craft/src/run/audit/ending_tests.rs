//! The audit's ending through the shared loop: a finished pass answered complete only when it read
//! every file, judged every finding it had to and its report can be read; a stop, an INCOMPLETE
//! pass and a lost step never answered as a clean audit, and no recovery opens a pass unasked.
use super::*;

/// [`Fake`]'s tasks, then the audit's steps as told: the first submit's step, or its response
/// lost; `status`; and a later submit's step.
pub(super) struct Audit {
    inner: Fake,
    pub(super) first: Option<Value>,
    pub(super) status: Option<Value>,
    pub(super) refile: Option<Value>,
    pub(super) calls: RefCell<Vec<Said>>,
}

impl Protocol for Audit {
    type Life = crate::run::audit::Audit;

    fn start(&self, cancel: &Cancel) -> Result<Value> {
        self.inner.start(cancel)
    }
    fn submit(&self, _: &Path, said: &Said) -> Result<Value> {
        self.calls.borrow_mut().push(said.clone());
        let at = self.calls.borrow().len();
        match (at, &self.first, &self.refile) {
            (1, Some(step), _) | (2.., _, Some(step)) => Ok(step.clone()),
            _ => bail!("lost submit response"),
        }
    }
    fn status(&self, _: &Path) -> Result<Value> {
        self.status
            .clone()
            .ok_or_else(|| anyhow::anyhow!("lost status response"))
    }
    fn comment(&self, _: &Path) -> Result<Value> {
        bail!("an audit must not publish a review")
    }
    fn unfinished(&self, _: &Path, _: &[&str]) -> Option<Vec<String>> {
        panic!("no review fallback for an audit")
    }
}

pub(super) fn audit(b: &Bench) -> Audit {
    Audit {
        inner: b.fake(vec![Spec("a", "do a", None)]),
        first: None,
        status: None,
        refile: None,
        calls: RefCell::default(),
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
async fn an_incomplete_pass_unread_or_unjudged_is_never_answered_as_complete() {
    for extra in [
        json!({"verdict": "INCOMPLETE"}),
        json!({"unread": {"count": 3, "file": "/unread.txt"}}),
        json!({"unjudged": 1}),
    ] {
        let b = Bench::new(HostKind::Codex);
        let mut f = audit(&b);
        f.first = Some(pass(&b, &extra));
        let a = b.drive(&f).await;
        assert!(!a.finished, "{extra}: {}", a.text);
        assert!(a.text.contains("The audit is INCOMPLETE."), "{}", a.text);
        assert!(a.text.contains("To read what it left: "), "{}", a.text);
        assert!(!a.text.contains("filed again"), "{}", a.text);
    }
}

#[tokio::test]
async fn an_unjudged_pass_counts_its_unjudged_findings_and_a_whole_one_names_none() {
    for (unjudged, said) in [(1, true), (0, false)] {
        let b = Bench::new(HostKind::Codex);
        let mut f = audit(&b);
        f.first = Some(pass(&b, &json!({"unjudged": unjudged})));
        let a = b.drive(&f).await;
        assert_eq!(!a.finished, said, "{}", a.text);
        assert_eq!(
            a.text
                .contains("1 finding(s) at Medium or above were left unjudged."),
            said,
            "{}",
            a.text
        );
        assert_eq!(a.text.contains("left unjudged"), said, "{}", a.text);
    }
}

#[tokio::test]
async fn an_incomplete_pass_says_what_the_agents_that_gave_no_answer_wrote() {
    let b = Bench::new(HostKind::Codex);
    let mut f = audit(&b);
    f.inner = b.fake(vec![Spec("a", "FAIL", None)]);
    f.first = Some(pass(&b, &json!({"unread": {"count": 1, "file": "/u"}})));
    let a = b.drive(&f).await;
    assert!(!a.finished);
    assert!(a.text.contains("## What the agents said"), "{}", a.text);
    assert!(a.text.contains("`boom`"), "{}", a.text);
}

#[tokio::test]
async fn a_pass_whose_report_or_verdict_is_missing_advertises_neither() {
    for broken in ["no report file", "no verdict"] {
        let b = Bench::new(HostKind::Codex);
        let mut f = audit(&b);
        let mut step = pass(&b, &json!({}));
        if broken == "no verdict" {
            step.as_object_mut().unwrap().remove("verdict");
        } else {
            std::fs::remove_file(b.path("run/report.md")).unwrap();
        }
        f.first = Some(step);
        let a = b.drive(&f).await;
        assert!(!a.finished, "{}", a.text);
        assert!(a.text.starts_with("Audit incomplete: "), "{}", a.text);
        let step = a.step.unwrap();
        assert!(step.get("verdict").is_none() && step.get("report").is_none());
    }
}

#[tokio::test]
async fn a_stop_is_answered_with_how_to_resume_this_command_and_never_as_a_pass() {
    let b = Bench::new(HostKind::Codex);
    let mut f = audit(&b);
    f.first = Some(json!({"run": b.path("run"), "done": true, "phase": "lens",
        "stopped": {"cause": "limit", "text": "wait until tomorrow"}, "verdict": "STALE"}));
    let a = b.drive(&f).await;
    assert!(!a.finished);
    assert!(
        a.text.contains(
            "Audit stopped: stopped: usage limit reached (wait until tomorrow).\n\nTo resume it: this command again"
        ),
        "{}",
        a.text
    );
    assert!(!a.text.contains("STALE"));
    assert!(a.step.unwrap().get("verdict").is_none());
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

#[path = "recovery_tests.rs"]
mod recovery;

//! Lost step responses must recover triage state without review's fallback writer: the recovery's
//! ending, as `craft triage recover` prints it, read for the triage's answer.
use super::*;
use crate::run::recovered::tests::{finished, stopped, unknown, unrecorded};

struct Triage {
    inner: Fake,
    /// What the recovery prints; none, its run cannot be read.
    ended: Option<Value>,
    calls: RefCell<Vec<Said>>,
    /// What each recovery was told of the usage limit the loop saw.
    recovered: RefCell<Vec<Option<String>>>,
    /// The `notRun` of each stop the loop filed.
    filed: RefCell<Vec<Vec<String>>>,
    /// How often a kept stop on the limit was filed again.
    kept: RefCell<usize>,
    first: Option<Value>,
}

impl Protocol for Triage {
    type Life = crate::run::triage::Triage;
    fn start(&self, cancel: &Cancel) -> Result<Value> {
        self.first
            .clone()
            .map_or_else(|| self.inner.start(cancel), Ok)
    }
    fn submit(&self, _: &Path, said: &Said) -> Stepped<Value> {
        self.calls.borrow_mut().push(said.clone());
        Err(anyhow::anyhow!("lost submit response").into())
    }
    fn recover(&self, _: &Path, seen: &Seen<'_>, _: Option<Held>) -> Result<Value> {
        self.recovered
            .borrow_mut()
            .push(seen.limit.map(str::to_owned));
        Ok(self
            .ended
            .clone()
            .unwrap_or_else(|| unknown("lost status response")))
    }
    fn comment(&self, _: &Path) -> Result<Value> {
        bail!("triage must not publish a review")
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

fn fake(b: &Bench, ended: Option<Value>) -> Triage {
    Triage {
        inner: b.fake(vec![Spec("a", "do a", None)]),
        ended,
        calls: RefCell::default(),
        recovered: RefCell::default(),
        filed: RefCell::default(),
        kept: RefCell::default(),
        first: None,
    }
}

/// A plan the triage wrote at `run/plan.json`, its path.
fn plan(b: &Bench) -> std::path::PathBuf {
    let plan = b.path("run/plan.json");
    std::fs::write(
        &plan,
        r#"{"plan_markdown":"body","summary":"checked plan","ledger":[]}"#,
    )
    .unwrap();
    plan
}

#[path = "plain_tests.rs"]
mod plain;
#[path = "terminal_tests.rs"]
mod terminal;

#[tokio::test]
async fn lost_submit_and_lost_resume_recover_a_stop_before_a_stale_plan_even_with_done_false() {
    for resume in [false, true] {
        let b = Bench::new(HostKind::Codex);
        let f = fake(
            &b,
            Some(finished(
                &json!({"done": false, "stopped": {"text":"usage limit reached: wait until tomorrow"}, "planFile": "absent", "summary":"STALE"}),
            )),
        );
        let dir = b.path("run");
        let a = b.drive_from(&f, resume.then_some(dir.as_path())).await;
        assert!(!a.finished);
        assert!(a.text.contains("wait until tomorrow"), "{}", a.text);
        assert!(
            a.text
                .contains("the step whose response was lost — lost submit response"),
            "{}",
            a.text
        );
        assert!(!a.text.contains("final triage plan") && !a.text.contains("STALE"));
        assert!(a.step.as_ref().unwrap().get("planFile").is_none());
        assert_eq!(f.calls.borrow().len(), 1);
        assert_eq!(f.recovered.borrow().len(), 1);
        assert!(
            f.filed.borrow().is_empty(),
            "a stop naming no limit files none"
        );
    }
}

/// A stop on the host's limit the lost submit kept is filed again — in case that submit never
/// filed it, its one record whichever landed it — and said in the answer (realm @nick/craft, node
/// #946).
#[tokio::test]
async fn a_lost_submit_s_stop_on_the_limit_is_filed_again_and_said() {
    let b = Bench::new(HostKind::Codex);
    let f = fake(
        &b,
        Some(finished(
            &json!({"done": true, "stopped": {"cause": "limit", "text": "wait until tomorrow"}}),
        )),
    );
    let a = b.drive(&f).await;
    assert!(!a.finished);
    assert_eq!(*f.kept.borrow(), 1, "filed again under the run's lock");
    assert!(
        f.filed.borrow().is_empty(),
        "never from the status read before"
    );
    assert!(
        a.text
            .contains("The stop's INCOMPLETE record is in the run store."),
        "{}",
        a.text
    );
}

#[tokio::test]
async fn a_recovered_finished_plan_answers_for_the_lost_step_once_its_record_landed() {
    let b = Bench::new(HostKind::Codex);
    let plan = plan(&b);
    let f = fake(
        &b,
        Some(finished(
            &json!({"done":true,"planFile":plan,"filing":{"record":"filed","lost":[]}}),
        )),
    );
    let a = b.drive(&f).await;
    assert!(a.finished, "{}", a.text);
    assert!(a.text.contains("checked plan"));
    assert!(!a.text.contains("filed again"));
    assert!(
        !a.text.contains("the step whose response was lost"),
        "{}",
        a.text
    );
}

#[tokio::test]
async fn unavailable_status_keeps_the_usage_reason_and_never_fabricates_a_record() {
    let b = Bench::new(HostKind::Codex);
    let mut f = fake(&b, None);
    f.inner.tasks = vec![Spec("a", "LIMIT", None)];
    let a = b.drive(&f).await;
    assert!(!a.finished);
    for text in [
        "usage limit",
        "lost submit response",
        "status unavailable: lost status response",
        "The triage's completion could not be established",
        "no fallback record",
    ] {
        assert!(a.text.contains(text), "{}", a.text);
    }
    assert!(a.step.is_none());
    assert_eq!(f.calls.borrow().len(), 1);
}

#[tokio::test]
async fn a_triage_the_binary_did_not_finish_is_stopped_where_it_stands_its_stop_filed() {
    for (task, limit) in [("do a", false), ("LIMIT", true)] {
        let b = Bench::new(HostKind::Codex);
        let mut f = fake(
            &b,
            Some(stopped(
                &b.path("run"),
                "",
                "validate",
                &json!({"filed": true, "lost": []}),
            )),
        );
        f.inner.tasks = vec![Spec("a", task, None)];
        let a = b.drive(&f).await;
        assert!(!a.finished, "{}", a.text);
        let reason = if limit {
            "usage limit reached: ERROR: You've hit your usage limit. Try again in 3 hours.; "
        } else {
            ""
        };
        let said = format!(
            "Triage incomplete: {reason}lost submit response; the binary reports phase validate.\n\nTo resume it: this command again"
        );
        assert!(a.text.contains(&said), "{said}: {}", a.text);
        assert!(
            a.text
                .contains("The stop's INCOMPLETE record is in the run store."),
            "{}",
            a.text
        );
        assert!(!a.text.contains("No terminal triage record"), "{}", a.text);
        let told = f.recovered.borrow();
        assert_eq!(told.len(), 1);
        assert_eq!(
            told[0].is_some(),
            limit,
            "the recovery is told the limit seen"
        );
    }
}

#[tokio::test]
async fn failed_refiling_keeps_the_confirmed_plan_and_names_the_missing_record() {
    let b = Bench::new(HostKind::Codex);
    let plan = plan(&b);
    let f = fake(
        &b,
        Some(finished(
            &json!({"done":true,"planFile":plan,"filing":{"record":"failed","lost":["record — unavailable", "the record's refiling — refiling refused"]}}),
        )),
    );
    let a = b.drive(&f).await;
    assert!(a.finished, "{}", a.text);
    assert!(a.text.contains("record — unavailable") && a.text.contains("filed again"));
    for lost in [
        "the step whose response was lost — lost submit response",
        "the record's refiling — refiling refused",
    ] {
        assert!(a.text.contains(lost), "{}", a.text);
    }
}

#[tokio::test]
async fn a_refiling_that_hands_out_work_leaves_the_triage_unfinished_not_planned() {
    let b = Bench::new(HostKind::Codex);
    let plan = plan(&b);
    let f = fake(
        &b,
        Some(unrecorded(
            "",
            &plan.display().to_string(),
            crate::recover::stepped::HANDED_OUT,
        )),
    );
    let a = b.drive(&f).await;
    assert!(!a.finished, "{}", a.text);
    assert!(
        a.text.contains("Triage incomplete: lost submit response; filing the finished run's record again handed out new work instead"),
        "{}",
        a.text
    );
    assert!(!a.text.contains("The plan is"), "{}", a.text);
}

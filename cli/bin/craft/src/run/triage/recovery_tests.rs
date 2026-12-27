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
    /// What each such filing lost.
    filing: Vec<String>,
    /// A resume the binary refuses after it filed the stop its run held, saying so.
    declines: RefCell<Option<crate::unfinished::stop::FiledBefore>>,
    first: Option<Value>,
}

impl Protocol for Triage {
    type Life = crate::run::triage::Triage;
    fn start(&self, cancel: &Cancel, taken: &dyn Fn()) -> Result<Value> {
        self.first
            .clone()
            .map_or_else(|| self.inner.start(cancel, taken), Ok)
    }
    fn submit(&self, _: &Path, said: &Said) -> Stepped<Value> {
        self.calls.borrow_mut().push(said.clone());
        if let Some(filed) = self.declines.take() {
            let refused = anyhow::anyhow!("refused").context(filed);
            return Err(anyhow::Error::from(crate::run::untaken::Untaken(refused)).into());
        }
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
        Some(self.filing.clone())
    }
}

fn fake(b: &Bench, ended: Option<Value>) -> Triage {
    Triage {
        inner: b.fake(vec![Spec("a", "do a", None)]),
        ended,
        calls: RefCell::default(),
        recovered: RefCell::default(),
        filed: RefCell::default(),
        filing: Vec::new(),
        declines: RefCell::default(),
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
        // Nor does the recovery's step say it filed one: the answer names no stop's record.
        assert!(!a.text.contains("INCOMPLETE record"), "{}", a.text);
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
            &json!({"done": true, "stopped": {"cause": "limit", "text": "wait until tomorrow"},
                "stopFiling": {"filed": true, "lost": []}}),
        )),
    );
    let a = b.drive(&f).await;
    assert!(!a.finished);
    // The recovery files the stop on the limit under its hold, the loop nothing of its own (node
    // #946): what that filing did is said.
    assert!(f.filed.borrow().is_empty(), "{:?}", f.filed.borrow());
    assert!(
        a.text
            .contains("The stop's INCOMPLETE record is in the run store."),
        "{}",
        a.text
    );
}

/// What the recovery's filing of the stop on the limit did is said as it did it: a write that did
/// not land names what was lost, one that filed nothing says why — never that the record is in the
/// store (realm @nick/craft, node #946).
#[tokio::test]
async fn a_lost_submit_s_stop_filing_that_did_not_land_says_so() {
    for (filing, says, lost) in [
        (
            json!({"filed": false, "lost": ["the run record — read-only store"]}),
            craft_step::unfinished::NOT_LANDED,
            Some("the run record — read-only store"),
        ),
        (
            json!({"filed": false, "lost": [], "why": "the run files no record"}),
            "No INCOMPLETE record of the stop was filed now: the run files no record.",
            None,
        ),
    ] {
        let b = Bench::new(HostKind::Codex);
        let f = fake(
            &b,
            Some(finished(&json!({"done": true,
                "stopped": {"cause": "limit", "text": "wait until tomorrow"},
                "stopFiling": filing}))),
        );
        let a = b.drive(&f).await;
        assert!(!a.finished);
        assert!(a.text.contains(says), "{says}: {}", a.text);
        assert!(!a.text.contains("is in the run store"), "{}", a.text);
        if let Some(lost) = lost {
            assert!(a.text.contains(lost), "{lost}: {}", a.text);
        }
        assert!(f.filed.borrow().is_empty(), "{:?}", f.filed.borrow());
    }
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

/// A stopping signal while the binary opens the triage, once its start named the run: the stop is
/// filed INCOMPLETE, saying the signal, as a review's is (realm @nick/craft, node #946).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_signal_while_the_triage_started_files_its_stop_as_the_review_does() {
    let mut b = Bench::new(HostKind::Codex);
    b.stop_after = Some((std::time::Duration::from_millis(300), 130));
    let mut f = fake(&b, None);
    f.inner.slow_start = Some(std::cell::Cell::new(false));
    let a = b.drive(&f).await;
    assert!(!a.finished);
    assert!(f.calls.borrow().is_empty(), "nothing is submitted");
    assert_eq!(
        *f.filed.borrow(),
        [vec![
            "triage run was stopped by a signal (exit 130) while it started".to_owned()
        ]]
    );
    assert!(
        a.text
            .contains("The stop's INCOMPLETE record is in the run store."),
        "{}",
        a.text
    );
}

/// A loop stop whose INCOMPLETE record waits in a filing intent retained over a conflict is said
/// waiting, the store's remedy kept in the telemetry, never as filed already (realm @nick/craft,
/// node #946).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_loop_stop_whose_record_waits_says_it_waits_and_how_to_let_it_land() {
    let mut b = Bench::new(HostKind::Codex);
    b.stop_after = Some((std::time::Duration::from_millis(300), 130));
    let mut f = fake(&b, None);
    f.inner.slow_start = Some(std::cell::Cell::new(false));
    let waits = format!(
        "{} — waits at /s/x.json: run `jq . /s/x.json`",
        craft_store::lost::RECORD_WAITS
    );
    f.filing = vec![waits];
    let a = b.drive(&f).await;
    assert!(a.text.contains(craft_step::unfinished::WAITS), "{}", a.text);
    assert!(a.text.contains("run `jq . /s/x.json`"), "{}", a.text);
    assert!(!a.text.contains("filed already"), "{}", a.text);
}

/// A resume the binary refused after it filed the stop its run held says that filing, never that
/// no record of the stop was filed (realm @nick/craft, node #946).
#[tokio::test]
async fn a_declined_resume_that_filed_the_held_stop_says_it_did() {
    let b = Bench::new(HostKind::Codex);
    let f = fake(&b, None);
    *f.declines.borrow_mut() = Some(crate::unfinished::stop::FiledBefore {
        line: craft_step::unfinished::IN_STORE.to_owned(),
        lost: Vec::new(),
    });
    let dir = b.path("run");
    std::fs::create_dir_all(&dir).unwrap();
    let a = b.drive_from(&f, Some(dir.as_path())).await;
    assert!(!a.finished);
    assert!(
        a.text.contains(craft_step::unfinished::IN_STORE),
        "{}",
        a.text
    );
    assert!(
        !a.text.contains("No record of this stop was filed"),
        "{}",
        a.text
    );
    assert!(f.recovered.borrow().is_empty(), "declined, never recovered");
}

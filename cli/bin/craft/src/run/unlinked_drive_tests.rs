//! A review the loop stopped, or a lost step's recovery stopped, whose round link could not be
//! left says so apart, never as a record of the store that was lost (realm @nick/craft, node #982).

use craft_review::rereview::interrupted::NOT_LEFT;

use super::*;

/// [`Fake`], whose stop's record lands and whose round link is not left.
struct Unlinked(Fake);

impl Protocol for Unlinked {
    type Life = super::super::protocol::Review;
    fn start(&self, cancel: &Cancel, taken: &dyn Fn()) -> Result<Value> {
        self.0.start(cancel, taken)
    }
    fn submit(&self, run: &Path, said: &Said) -> Stepped<Value> {
        self.0.submit(run, said)
    }
    fn recover(&self, run: &Path, seen: &Seen<'_>, held: Option<Held>) -> Result<Value> {
        self.0.recover(run, seen, held)
    }
    fn comment(&self, run: &Path) -> Result<Value> {
        self.0.comment(run)
    }
    fn unfinished(&self, _: &Path, _: &[&str]) -> Option<Vec<String>> {
        Some(vec![format!("{NOT_LEFT}: disk full")])
    }
}

#[tokio::test]
async fn a_stopped_review_says_its_link_was_not_left_and_loses_no_record() {
    let bench = Bench::new(HostKind::Codex);
    let fake = Unlinked(bench.fake(vec![Spec("a", "NOLOGIN", None)]));
    let answer = bench.drive(&fake).await;
    let text = &answer.text;
    assert!(!answer.finished, "{text}");
    assert!(
        text.contains(&format!(
            "⚠️ {NOT_LEFT}: disk full: the branch's next round builds on an older round."
        )),
        "{text}"
    );
    assert!(!text.contains("Telemetry lost"), "{text}");
}

/// The same when a lost step's recovery filed the stop: its link not left is said apart.
#[tokio::test]
async fn a_recovered_stop_says_its_link_was_not_left_and_loses_no_record() {
    let bench = Bench::new(HostKind::Codex);
    let mut fake = bench.fake(vec![Spec("a", "do a", None)]);
    fake.broken = true;
    let lost = format!("{NOT_LEFT}: disk full");
    fake.ended = Some(crate::run::recovered::tests::stopped(
        &bench.path("run"),
        "",
        "",
        &json!({"filed": true, "lost": [], "unlinked": lost}),
    ));
    let answer = bench.drive(&fake).await;
    let text = &answer.text;
    assert!(!answer.finished, "{text}");
    assert!(
        text.contains(&format!(
            "⚠️ {NOT_LEFT}: disk full: the branch's next round builds on an older round."
        )),
        "{text}"
    );
    assert!(!text.contains("Telemetry lost"), "{text}");
}

/// A refused submit on a recovery-marked run surfaces `Refiled::unlinked` apart from Telemetry lost.
#[tokio::test]
async fn a_refused_submit_says_its_link_was_not_left_apart_from_telemetry() {
    struct RefusingUnlinked(Fake);
    impl Protocol for RefusingUnlinked {
        type Life = super::super::protocol::Review;
        fn start(&self, cancel: &Cancel, taken: &dyn Fn()) -> Result<Value> {
            self.0.start(cancel, taken)
        }
        fn submit(&self, run: &Path, _: &Said) -> Stepped<Value> {
            Err(anyhow::Error::new(crate::run::refiled::Refusal {
                refused: crate::observed::fence::Refused(run.to_owned()),
                filed: crate::run::refiled::Refiled {
                    line: crate::run::refiled::FILED_NOW.into(),
                    lost: Vec::new(),
                    unlinked: Some(format!("{NOT_LEFT}: read-only")),
                },
            })
            .into())
        }
        fn recover(&self, _: &Path, _: &Seen<'_>, _: Option<Held>) -> Result<Value> {
            bail!("not asked")
        }
        fn comment(&self, _: &Path) -> Result<Value> {
            bail!("not asked")
        }
        fn unfinished(&self, _: &Path, _: &[&str]) -> Option<Vec<String>> {
            None
        }
    }
    let bench = Bench::new(HostKind::Codex);
    let fake = RefusingUnlinked(bench.fake(vec![Spec("a", "do a", None)]));
    let answer = bench.drive(&fake).await;
    let text = &answer.text;
    assert!(!answer.finished, "{text}");
    assert!(
        text.contains(&format!(
            "⚠️ {NOT_LEFT}: read-only: the branch's next round builds on an older round."
        )),
        "{text}"
    );
    assert!(!text.contains("Telemetry lost"), "{text}");
}

/// A signalled review stop surfaces `unlinked` apart from Telemetry lost.
#[tokio::test]
async fn a_signalled_review_says_its_link_was_not_left_apart_from_telemetry() {
    let mut bench = Bench::new(HostKind::Codex);
    bench.stop_after = Some((Duration::from_millis(20), 130));
    let fake = Unlinked(bench.fake(vec![Spec("a", "SLEEP 5", None)]));
    let answer = bench.drive(&fake).await;
    let text = &answer.text;
    assert!(!answer.finished, "{text}");
    assert!(
        text.contains(&format!(
            "⚠️ {NOT_LEFT}: disk full: the branch's next round builds on an older round."
        )),
        "{text}"
    );
    assert!(!text.contains("Telemetry lost"), "{text}");
}

/// A finished-stopped step carrying `unlinked` (as `stop::step` returns when writing `round.json`
/// failed) surfaces the warning apart from Telemetry lost.
#[tokio::test]
async fn a_finished_stopped_step_says_its_link_was_not_left_apart_from_telemetry() {
    struct FinishedUnlinked(Fake);
    impl Protocol for FinishedUnlinked {
        type Life = super::super::protocol::Review;
        fn start(&self, _: &Cancel, _: &dyn Fn()) -> Result<Value> {
            let report = self.0.run.join("report.md");
            std::fs::create_dir_all(&self.0.run)?;
            std::fs::write(&report, "# report\n")?;
            Ok(json!({
                "run": self.0.run.display().to_string(),
                "done": true,
                "report": report.display().to_string(),
                "verdict": "INCOMPLETE",
                "line": "INCOMPLETE — stopped: usage limit reached (cap)",
                "stopped": {"cause": "limit", "text": "cap"},
                "unlinked": format!("{NOT_LEFT}: disk full"),
                "findings": [],
                "filing": {"runDir": "", "rejoin": false, "lost": [], "record": "filed"}
            }))
        }
        fn submit(&self, _: &Path, _: &Said) -> Stepped<Value> {
            Err(anyhow::anyhow!("not asked").into())
        }
        fn recover(&self, _: &Path, _: &Seen<'_>, _: Option<Held>) -> Result<Value> {
            bail!("not asked")
        }
        fn comment(&self, _: &Path) -> Result<Value> {
            bail!("not asked")
        }
        fn unfinished(&self, _: &Path, _: &[&str]) -> Option<Vec<String>> {
            None
        }
    }
    let bench = Bench::new(HostKind::Codex);
    let fake = FinishedUnlinked(bench.fake(vec![Spec("a", "do a", None)]));
    let answer = bench.drive(&fake).await;
    let text = &answer.text;
    assert!(!answer.finished && answer.says_next, "{text}");
    assert!(
        text.contains(&format!(
            "⚠️ {NOT_LEFT}: disk full: the branch's next round builds on an older round."
        )),
        "{text}"
    );
    assert!(!text.contains("Telemetry lost"), "{text}");
}

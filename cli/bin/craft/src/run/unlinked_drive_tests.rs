//! A review the loop stopped, or a lost step's recovery stopped, whose round link could not be
//! left says so apart, never as a record of the store that was lost (realm @nick/craft, node #982).

use craft_review::rereview::interrupted::NOT_LEFT;

use super::*;

/// [`Fake`], whose stop's record lands and whose round link is not left.
struct Unlinked(Fake);

impl Protocol for Unlinked {
    type Life = super::super::protocol::Review;
    fn start(&self, cancel: &Cancel) -> Result<Value> {
        self.0.start(cancel)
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
        &json!({"filed": true, "lost": [lost]}),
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

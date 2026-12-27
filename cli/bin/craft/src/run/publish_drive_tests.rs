//! A finished run published on its PR (`--run` with `comment`): the binary's finished step answers
//! it; one that names no finished run, or a publication that failed, posted what is unknown and
//! is no finished run; one another process held the run from never ran — nothing posted — and
//! ends busy, so its command exits 75 for its caller to try again.
use craft_step::handoff::HandoffError;

use super::*;

/// [`Fake`], its publication answered by `comment`.
struct Publishing {
    inner: Fake,
    comment: fn(&Path) -> Result<Value>,
}

impl Protocol for Publishing {
    type Life = crate::run::protocol::Review;

    fn start(&self, cancel: &Cancel, taken: &dyn Fn()) -> Result<Value> {
        self.inner.start(cancel, taken)
    }
    fn submit(&self, run: &Path, said: &Said) -> Stepped<Value> {
        self.inner.submit(run, said)
    }
    fn recover(&self, run: &Path, seen: &Seen<'_>, held: Option<Held>) -> Result<Value> {
        self.inner.recover(run, seen, held)
    }
    fn comment(&self, run: &Path) -> Result<Value> {
        (self.comment)(run)
    }
    fn unfinished(&self, run: &Path, not_run: &[&str]) -> Option<Vec<String>> {
        self.inner.unfinished(run, not_run)
    }
}

/// The publication of the bench's run answered by `comment`: its answer, and whether its command
/// exits busy.
async fn published(bench: &Bench, comment: fn(&Path) -> Result<Value>) -> (Answer, bool) {
    let f = Publishing {
        inner: bench.fake(vec![Spec("a", "do a", None)]),
        comment,
    };
    let (a, code) = bench
        .drive_exit_from(&f, Some(&bench.path("run")), true)
        .await;
    let busy = code == crate::run::BUSY_EXIT;
    assert_eq!(
        code,
        if busy { 75 } else { u8::from(!a.finished) },
        "{}",
        a.text
    );
    (a, busy)
}

#[tokio::test]
async fn a_publication_on_a_run_another_holds_posted_nothing_and_ends_busy() {
    let bench = Bench::new(HostKind::Codex);
    let (a, busy) = published(&bench, |run| {
        Err(crate::run::lock::not_held(
            run,
            HandoffError::Busy {
                path: craft_step::claude::lock::file(run),
                source: std::io::Error::other("another step held it for over 45s"),
            },
        ))
    })
    .await;
    assert!(busy && !a.finished, "{}", a.text);
    assert!(
        a.text.contains(&format!(
            "the publication of {} could not take its step: another process holds the run (",
            bench.path("run").display()
        )) && a.text.contains("nothing was posted — try again"),
        "{}",
        a.text
    );
}

#[tokio::test]
async fn a_publication_that_failed_did_not_finish_and_is_no_busy_run() {
    let bench = Bench::new(HostKind::Codex);
    let (a, busy) = published(&bench, |_| bail!("the PR could not be read")).await;
    assert!(!busy && !a.finished, "{}", a.text);
    assert!(
        a.text.contains(&format!(
            "the publication of {} did not finish: the PR could not be read",
            bench.path("run").display()
        )),
        "{}",
        a.text
    );
    assert!(!a.text.contains("another process"), "{}", a.text);
}

#[tokio::test]
async fn a_publication_naming_no_finished_run_is_no_finished_run() {
    let bench = Bench::new(HostKind::Codex);
    let (a, busy) = published(&bench, |run| Ok(json!({"run": run, "done": false}))).await;
    assert!(!busy && !a.finished, "{}", a.text);
    assert!(
        a.text.contains("the binary answered with no finished run"),
        "{}",
        a.text
    );
}

#[tokio::test]
async fn a_publication_of_a_finished_run_is_answered_by_its_step() {
    let bench = Bench::new(HostKind::Codex);
    let (a, busy) = published(&bench, |run| {
        Ok(json!({"run": run, "done": true, "verdict": "Block", "line": "Block — published",
            "report": run.join("report.md"), "findings": [], "filing": {"record": "filed", "lost": []}}))
    })
    .await;
    assert!(!busy && a.finished, "{}", a.text);
    assert!(a.text.contains("Block — published"), "{}", a.text);
    assert!(!a.text.contains("no finished run"), "{}", a.text);
}

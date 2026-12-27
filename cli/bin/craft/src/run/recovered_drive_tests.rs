//! A review whose submit was lost, recovered as `craft review recover` recovers it
//! ([`crate::run::recovered`]): a run the binary finished ends on the step the recovery ended it
//! with — its record filed again when it did not land; one finished with no finished step kept is
//! unrecorded — never stopped, nothing filed by the loop.
use super::*;
use crate::run::recovered::tests::{finished, unrecorded};

#[tokio::test]
async fn a_lost_submit_of_a_run_the_binary_finished_ends_on_the_step_the_recovery_ended_it_with() {
    let bench = Bench::new(HostKind::Codex);
    let mut fake = bench.fake(vec![Spec("a", "do a", None)]);
    fake.broken = true;
    fake.ended = Some(finished(
        &json!({"run": bench.path("run"), "done": true, "verdict": "Refiled", "line": "Refiled — again",
            "report": "/r/report.md", "findings": [], "filing": {"record": "filed", "lost": []}}),
    ));
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);
    assert!(answer.text.contains("Refiled"), "{}", answer.text);
    assert_eq!(answer.step.as_ref().unwrap()["verdict"], json!("Refiled"));
    assert_eq!(fake.recovered.borrow().len(), 1);
    assert!(fake.filed.borrow().is_empty(), "{:?}", fake.filed.borrow());
}

#[tokio::test]
async fn a_lost_submit_of_a_run_finished_with_no_step_kept_is_unrecorded_and_files_nothing() {
    let bench = Bench::new(HostKind::Codex);
    let mut fake = bench.fake(vec![Spec("a", "do a", None)]);
    fake.broken = true;
    fake.ended = Some(unrecorded("Block", "/r/report.md", ""));
    let answer = bench.drive(&fake).await;
    assert!(!answer.finished && !answer.says_next, "{}", answer.text);
    assert!(
        answer
            .text
            .contains("(Block; its report is /r/report.md) but kept no finished step"),
        "{}",
        answer.text
    );
    assert!(fake.filed.borrow().is_empty(), "{:?}", fake.filed.borrow());
}

#[tokio::test]
async fn a_recovered_stop_says_what_its_filing_did_not_land() {
    let bench = Bench::new(HostKind::Codex);
    let mut fake = bench.fake(vec![Spec("a", "do a", None)]);
    fake.broken = true;
    fake.ended = Some(crate::run::recovered::tests::stopped(
        &bench.path("run"),
        "",
        "",
        &json!({"filed": false, "lost": ["the run's stop mark — read-only"]}),
    ));
    let answer = bench.drive(&fake).await;
    assert!(!answer.finished, "{}", answer.text);
    for said in [
        "review stopped: the step could not be read.",
        "the run's stop mark — read-only",
    ] {
        assert!(answer.text.contains(said), "{said}: {}", answer.text);
    }
    assert!(fake.filed.borrow().is_empty(), "{:?}", fake.filed.borrow());
}

//! A review whose submit was lost and whose status says the binary finished it, recovered as
//! `craft review recover` reads that status ([`crate::recover::review::by_status`]): a record
//! that did not land filed again through a resume, which answers for the run; a run with no
//! finished step kept, or no filing at all, unrecorded — never stopped, nothing filed.
use super::*;

/// The finished step the binary kept, its record not landed.
fn kept() -> Value {
    json!({"done": true, "verdict": "Block", "report": "/r/report.md", "line": "Block — kept",
        "findings": [], "filing": {"record": "failed", "lost": []}})
}

#[tokio::test]
async fn a_lost_submit_of_a_run_the_binary_finished_is_refiled_and_ends_on_the_refile() {
    let bench = Bench::new(HostKind::Codex);
    let mut fake = bench.fake(vec![Spec("a", "do a", None)]);
    fake.broken = true;
    fake.status_says = Some(
        json!({"done": true, "verdict": "Block", "filing": {"record": "failed", "finished": kept()}}),
    );
    fake.refiled = Some(
        json!({"run": bench.path("run"), "done": true, "verdict": "Refiled", "line": "Refiled — again",
            "report": "/r/report.md", "findings": [], "filing": {"record": "filed", "lost": []}}),
    );
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);
    assert!(answer.text.contains("Refiled"), "{}", answer.text);
    assert_eq!(answer.step.as_ref().unwrap()["verdict"], json!("Refiled"));
    assert!(
        fake.submits.borrow().iter().any(|s| s.resume),
        "the record is filed again through a resume"
    );
    assert!(fake.filed.borrow().is_empty(), "{:?}", fake.filed.borrow());
}

#[tokio::test]
async fn a_lost_submit_of_a_run_finished_with_no_step_kept_is_unrecorded_and_files_nothing() {
    for status in [
        json!({"done": true, "verdict": "Block", "report": "/r/report.md", "filing": {"record": "none"}}),
        json!({"done": true, "verdict": "Block", "report": "/r/report.md"}),
    ] {
        let bench = Bench::new(HostKind::Codex);
        let mut fake = bench.fake(vec![Spec("a", "do a", None)]);
        fake.broken = true;
        fake.status_says = Some(status.clone());
        let answer = bench.drive(&fake).await;
        assert!(!answer.finished, "{}", answer.text);
        assert!(
            answer.text.contains("kept no finished step") && answer.text.contains("Block"),
            "{status}: {}",
            answer.text
        );
        assert!(
            fake.filed.borrow().is_empty(),
            "{status}: {:?}",
            fake.filed.borrow()
        );
    }
}

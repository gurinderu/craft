//! A review whose submit was lost and whose recovery could not have the run's lock or status: its
//! completion is unknown, so no fallback record is filed (realm @nick/craft, node #731).
use super::*;

#[tokio::test]
async fn a_lost_submit_whose_recovery_cannot_read_the_run_files_nothing_and_says_completion_is_unknown()
 {
    let bench = Bench::new(HostKind::Codex);
    let mut fake = bench.fake(vec![Spec("a", "do a", None)]);
    fake.broken = true;
    fake.ended = Some(crate::run::recovered::tests::unknown(
        "reading the run state: gone",
    ));
    let answer = bench.drive(&fake).await;
    assert!(!answer.finished);
    assert!(
        fake.filed.borrow().is_empty(),
        "no INCOMPLETE record of a run whose completion is unknown: {:?}",
        fake.filed.borrow()
    );
    for said in [
        "the step could not be read",
        "status unavailable: reading the run state: gone",
        "completion could not be established",
        "no fallback record was filed",
        &format!("The run is in {}.", bench.path("run").display()),
        "craft review run --backend codex --run",
    ] {
        assert!(answer.text.contains(said), "{said}: {}", answer.text);
    }
}

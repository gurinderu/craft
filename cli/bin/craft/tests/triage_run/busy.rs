#![expect(
    clippy::unwrap_used,
    reason = "test failures must fail the owning test"
)]
//! `craft triage run --run` on a run another process holds: its resume waits the lock's own bound
//! (45 s, nothing shortened), never runs, and the command exits 75 — the run commands' busy exit,
//! for its caller to try again — its result event saying so, nothing filed and nothing marked.
use super::fixture::{Bench, result};

#[test]
fn a_resume_of_a_run_another_process_holds_exits_75_and_files_nothing() {
    let b = Bench::new();
    b.expect(&b.start("codex", "limit"), 1);
    let run = b.path("run");
    let other = craft_step::claude::lock::hold(&run).unwrap();
    let out = b.resume("codex", "ok");
    drop(other);
    b.expect(&out, 75);
    assert_eq!(result(&out)["exit_code"], 75);
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        said.contains(&format!(
            "triage could not resume: another process holds the run in {}",
            run.display()
        )),
        "{said}"
    );
    assert!(b.index().is_empty(), "nothing filed: {:?}", b.index());
    assert!(!craft_step::recovered::marked(&run), "not marked");
}

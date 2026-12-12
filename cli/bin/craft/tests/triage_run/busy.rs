//! `craft triage run --run` on a run another process holds: its resume waits the lock's own bound
//! (45 s, nothing shortened), never runs, and the command exits 75 — the run commands' busy exit,
//! for its caller to try again — its result event saying so, nothing filed beside the stop's own
//! record, nothing marked, and the run's resume line left as the process holding it relies on it
//! (realm @nick/craft, nodes #946, #947).
use super::fixture::{Bench, read, result};

#[test]
fn a_resume_of_a_run_another_process_holds_exits_75_and_files_nothing() {
    let b = Bench::new();
    b.expect(&b.start("codex", "limit"), 1);
    let run = b.path("run");
    let index = b.index();
    assert_eq!(index.len(), 1, "the stop's own record: {index:?}");
    let driven = read(&run.join("state.json"))["args"]["driven"].clone();
    let other = craft_step::claude::lock::hold(&run).unwrap();
    // Another command than the one that drives the run: its resume line would name it.
    let out = b
        .command("codex", "ok")
        .args(["--models", "gpt-5"])
        .arg("--run")
        .arg(&run)
        .output()
        .unwrap();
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
    assert_eq!(b.index(), index, "nothing filed");
    assert!(!craft_step::recovered::marked(&run), "not marked");
    assert_eq!(
        read(&run.join("state.json"))["args"]["driven"],
        driven,
        "the resume line is the holder's"
    );
}

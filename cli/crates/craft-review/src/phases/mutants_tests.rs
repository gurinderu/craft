//! The rounds' end joins the mutants that ran beside them (realm @nick/craft, node #648): each
//! survivor in a touched function reaches the pool before the dedup, and the run says what came
//! of them.

use serde_json::json;

use crate::profile::Profile;
use crate::state::{RunState, STATE_VERSION};

fn git(dir: &std::path::Path, args: &[&str]) {
    let ok = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .output()
        .unwrap();
    assert!(ok.status.success(), "git {args:?}");
}

/// A run at its rounds' end whose mutants' worker in `run/mutants` already wrote its result: one
/// mutant of `big`, the function the change touched, survived.
fn run_at_rounds_end(top: &std::path::Path, run: &std::path::Path) -> RunState {
    let dir = run.join("mutants");
    std::fs::create_dir_all(dir.join("runs/1/mutants.out")).unwrap();
    std::fs::write(dir.join("result.json"), r#"{"ran":"exited","code":2}"#).unwrap();
    std::fs::write(
        dir.join("plan.json"),
        r#"{"found":1,"packages":[{"name":"p","tests":{"tests":"unit","args":["--lib"]},"files":["src/lib.rs"],"found":1}],"runs":[{"package":"p","dir":"1","chosen":1}]}"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("runs/1/mutants.out/outcomes.json"),
        r#"{"outcomes":[{"scenario":"Baseline","summary":"Success"},{"scenario":{"Mutant":{"name":"src/lib.rs:1:30: replace >= with < in big","package":"p","file":"src/lib.rs","function":{"function_name":"big","span":{"start":{"line":1,"column":1},"end":{"line":1,"column":40}}},"span":{"start":{"line":1,"column":30},"end":{"line":1,"column":32}},"genre":"BinaryOperator"}},"summary":"MissedMutant"}],"total_mutants":1,"end_time":"t"}"#,
    )
    .unwrap();
    serde_json::from_value(json!({
        "version": STATE_VERSION,
        "context": {"repo": top.display().to_string(), "base": "HEAD~1", "spec": "", "craftRoot": null, "craftVersion": null, "mutants": true},
        "diff": {"base": "HEAD~1", "mergeBase": "HEAD~1", "head": "HEAD", "dirty": false,
                 "files": ["src/lib.rs"], "stat": "", "log": ""},
        "tracks": [], "light": false, "phase": "lenses", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": [],
        "gate": {"mutants": {"dir": dir.display().to_string(), "top": top.display().to_string(), "base": "HEAD~1"}}
    }))
    .unwrap()
}

#[test]
fn the_rounds_end_pools_the_survivors_and_says_what_came_of_the_mutants() {
    let (top, run) = (
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
    );
    let d = top.path();
    git(d, &["init", "-q", "-b", "main"]);
    std::fs::create_dir(d.join("src")).unwrap();
    std::fs::write(
        d.join("src/lib.rs"),
        "pub fn big(x: i32) -> bool { x > 10 }\n",
    )
    .unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    std::fs::write(
        d.join("src/lib.rs"),
        "pub fn big(x: i32) -> bool { x >= 10 }\n",
    )
    .unwrap();
    git(d, &["commit", "-qam", "feat: big"]);
    let mut state = run_at_rounds_end(d, run.path());
    let profiles = Profile::all().unwrap();
    super::end_rounds(run.path(), &mut state, &profiles).unwrap();
    let pooled = state
        .rounds
        .pool
        .iter()
        .any(|f| f["toolRule"] == "cargo-mutants::BinaryOperator");
    assert!(pooled, "{:?}", state.rounds.pool);
    let said = state.notes.join("\n");
    assert!(
        said.contains("mutants of the change: 1 survived of 1 tested"),
        "{said}"
    );
    assert!(!state.gate.mutants.running(), "joined once");
}

#[test]
fn a_run_that_ends_before_its_rounds_names_the_copy_its_worker_left_in_its_report() {
    let (top, run) = (
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
    );
    git(top.path(), &["init", "-q", "-b", "main"]);
    let mut state = run_at_rounds_end(top.path(), run.path());
    let copy = run.path().join("scratch/craft-mutants-1-unknown-unknown-0");
    std::fs::create_dir_all(&copy).unwrap();
    std::fs::write(run.path().join("mutants/copy"), copy.display().to_string()).unwrap();
    super::finish(run.path(), &mut state).unwrap();
    let report = std::fs::read_to_string(crate::state::report_path(run.path())).unwrap();
    assert!(
        report.contains("abandoned with the run") && report.contains(&copy.display().to_string()),
        "{report}"
    );
}

/// The line the join says while it waits on the mutants of a run at its rounds' end, launched now
/// on a budget of ten minutes, its worker answering once that line is said; `driven` is who drives
/// the run.
fn said_while_joined(driven: Option<craft_step::stop::Driven>) -> String {
    let (top, run) = (
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
    );
    let mut state = run_at_rounds_end(top.path(), run.path());
    let dir = run.path().join("mutants");
    std::fs::remove_file(dir.join("result.json")).unwrap();
    state.gate.mutants.budget_secs = 600;
    state.gate.mutants.launched_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis()
        .try_into()
        .unwrap();
    state.driven = driven;
    let worker = std::thread::spawn(move || {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let said = loop {
            if let Some(line) = crate::gate::mutants::waiting(dir.parent().unwrap()) {
                break line;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "the join never waited"
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
        };
        std::fs::write(dir.join("result.json"), r#"{"ran":"exited","code":2}"#).unwrap();
        said
    });
    super::join_mutants(&mut state);
    worker.join().unwrap()
}

/// The one submit's bound caps the join only where no `craft review run` drives the run — the
/// Claude Code driver's Bash call —; a run that one drives waits up to the mutants' own budget
/// (realm @nick/craft, node #948).
#[test]
fn the_per_submit_cap_follows_who_drives_the_run() {
    let capped = said_while_joined(None);
    assert!(capped.contains("the most one submit waits"), "{capped}");
    let driven = said_while_joined(Some(craft_step::stop::Driven::default()));
    assert!(
        driven.contains("until they end or their budget of 600s"),
        "{driven}"
    );
}

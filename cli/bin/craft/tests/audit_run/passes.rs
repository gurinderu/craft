//! A finished audit resumed: nothing run again, one record kept, its record filed again when it
//! did not land, an unreadable report never answered as a pass; an old state keeps its runtime.
use super::fixture::{Bench, read, result, stdout};
use serde_json::json;

#[test]
fn a_finished_audit_resumed_runs_no_agent_and_keeps_one_record() {
    let b = Bench::new();
    b.expect(&b.start("codex", "ok"), 0);
    let (calls, before) = (
        b.calls().len(),
        std::fs::read(b.path("run/record.json")).unwrap(),
    );
    for _ in 0..2 {
        let out = b.resume("pi", "ok");
        b.expect(&out, 0);
        assert_eq!(result(&out)["verdict"], "Approve");
        assert_eq!(std::fs::read(b.path("run/record.json")).unwrap(), before);
        assert_eq!(b.index().len(), 1);
    }
    assert_eq!(b.calls().len(), calls, "a finished resume runs no agent");
}

#[test]
fn a_finished_audit_whose_report_is_gone_is_a_failure_without_a_new_record() {
    let b = Bench::new();
    b.expect(&b.start("codex", "ok"), 0);
    std::fs::remove_file(b.path("run/report.md")).unwrap();
    let out = b.resume("codex", "ok");
    b.expect(&out, 1);
    assert!(stdout(&out).contains("Audit incomplete: cannot read the report"));
    let event = result(&out);
    assert!(
        event["verdict"].is_null() && event["report"].is_null(),
        "{event}"
    );
    assert_eq!(b.index().len(), 1);
}

#[test]
fn a_record_that_did_not_land_is_said_and_filed_again_by_a_resume() {
    let b = Bench::new();
    std::fs::create_dir_all(b.path("home/.craft")).unwrap();
    std::fs::write(b.path("home/.craft/runs"), "blocked").unwrap();
    let out = b.start("codex", "ok");
    b.expect(&out, 0);
    assert!(stdout(&out).contains(&format!(
        "The run record can be filed again: {}.",
        b.hint("codex")
    )));
    assert_eq!(read(&b.path("run/filing.json"))["record"], "failed");
    std::fs::remove_file(b.path("home/.craft/runs")).unwrap();
    let calls = b.calls().len();
    let out = b.resume("codex", "ok");
    b.expect(&out, 0);
    assert!(!stdout(&out).contains("filed again"));
    assert_eq!(read(&b.path("run/filing.json"))["record"], "filed");
    assert_eq!(b.index().len(), 1);
    assert_eq!(b.calls().len(), calls);
}

#[test]
fn an_old_state_without_runtime_keeps_claude_code_when_resumed_natively() {
    let b = Bench::new();
    b.expect(&b.start("codex", "limit"), 1);
    let path = b.path("run/state.json");
    let mut old = read(&path);
    old["args"].as_object_mut().unwrap().remove("runtime");
    std::fs::write(&path, serde_json::to_string_pretty(&old).unwrap()).unwrap();
    b.expect(&b.resume("pi", "ok"), 0);
    assert_eq!(
        read(&b.path("run/record.json"))["runtime"],
        json!("claude-code")
    );
    assert!(read(&path)["args"].get("runtime").is_none());
}

#[test]
fn a_relative_run_dir_and_run_name_the_callers_directory_wherever_the_resume_runs() {
    let b = Bench::new();
    let run = b.path("caller/rel");
    let out = b
        .command("codex", "limit")
        .env("RUN_DIR", &run)
        .args(["--run-dir", "rel", "--cwd", "../repo"])
        .output()
        .unwrap();
    b.expect(&out, 1);
    let state = read(&run.join("state.json"));
    let prompt = state["tasks"][0]["id"].as_str().unwrap();
    assert!(run.join(format!("tasks/{prompt}.md")).is_file());
    assert_eq!(result(&out)["run"], json!(run));
    let out = b
        .command("codex", "ok")
        .env("RUN_DIR", &run)
        .args(["--run", "rel"])
        .output()
        .unwrap();
    b.expect(&out, 0);
    assert_eq!(result(&out)["run"], json!(run));
    assert_eq!(read(&run.join("record.json"))["verdict"], "Approve");
}

#[test]
fn a_resume_the_binary_refused_says_why_and_exits_1_then_converges_once_it_can_save() {
    let b = Bench::new();
    b.expect(&b.start("codex", "unjudged"), 1);
    let calls = b.calls().len();
    assert_eq!(b.index().len(), 1);
    // The state's temporary file a directory: the resume that would open the next pass cannot save.
    let blocker = b.path("run/state.json.tmp");
    std::fs::create_dir(&blocker).unwrap();
    let out = b.resume("codex", "medium");
    std::fs::remove_dir(&blocker).unwrap();
    b.expect(&out, 1);
    let said = stdout(&out);
    assert!(said.contains("The audit is INCOMPLETE."), "{said}");
    assert!(
        said.contains("Its last step, which would have gone on with it, failed: writing "),
        "{said}"
    );
    assert!(said.contains("state.json.tmp"), "{said}");
    assert!(!said.contains("Telemetry"), "{said}");
    // What the resume is told is kept by the step's own save, which failed: no save of its own
    // before the step to say apart (realm @nick/craft, node #947).
    let log = String::from_utf8_lossy(&out.stderr);
    assert!(
        !log.contains("could not be told which command drives it now"),
        "{log}"
    );
    assert_eq!(b.calls().len(), calls, "no agent ran");
    assert_eq!(b.index().len(), 1, "the refused resume filed no record");
    let out = b.resume("codex", "medium");
    b.expect(&out, 0);
    assert!(
        stdout(&out).contains("The audit is complete."),
        "{}",
        stdout(&out)
    );
    assert_eq!(read(&b.path("run/record.json"))["audit"]["pass"], 2);
    assert_eq!(b.index().len(), 2, "one record for the pass that converged");
}

#[test]
fn a_resume_binds_against_the_craft_root_it_is_given_once_the_started_one_is_gone() {
    let b = Bench::new();
    b.expect(&b.start_with("codex", "ok", &["--lens-agents", "1"]), 1);
    let at = b.path("run/state.json");
    let mut state = read(&at);
    state["args"]["craftRoot"] = json!(b.path("gone-craft"));
    std::fs::write(&at, state.to_string()).unwrap();
    // Each resume reads what the budget left; none fails a task on the gone installation.
    for pass in 2.. {
        assert!(pass < 20, "the resumes never read every file");
        let out = b.resume("codex", "ok");
        if out.status.code() == Some(0) {
            assert_eq!(result(&out)["verdict"], "Approve");
            break;
        }
        b.expect(&out, 1);
    }
    assert_ne!(read(&at)["args"]["craftRoot"], json!(b.path("gone-craft")));
}

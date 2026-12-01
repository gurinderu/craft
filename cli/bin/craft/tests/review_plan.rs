//! The launch plans `craft review start | submit` hand the Claude Code driver (realm @nick/craft,
//! node #841): every pending task planned as its kind says, a deadline the driver saw abandoning
//! its task for good, the observations the run kept forgotten once a submit took them, and a
//! launch-plan memo that cannot be saved never costing a landed step.
#![expect(
    clippy::unwrap_used,
    reason = "the fixture helpers fail the test loudly, like the tests they serve"
)]

use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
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

/// A repository whose branch changes `src/lib.rs` over `origin/main`.
fn branch(code: &Path) {
    std::fs::create_dir_all(code.join("src")).unwrap();
    git(code, &["init", "-q", "-b", "main"]);
    std::fs::write(code.join("src/lib.rs"), "pub fn f() -> u8 { 0 }\n").unwrap();
    git(code, &["add", "."]);
    git(code, &["commit", "-qm", "init"]);
    git(code, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    std::fs::write(code.join("src/lib.rs"), "pub fn f() -> u8 { 1 }\n").unwrap();
    git(code, &["commit", "-qam", "feat: f"]);
}

fn craft(home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(args)
        .env("HOME", home)
        .env("CRAFT_CODE_GRAPH", "")
        .env_remove("CLAUDE_PLUGIN_ROOT")
        .env_remove("CRAFT_ROOT")
        .output()
        .unwrap()
}

fn ok(out: &Output) -> Value {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

struct Run {
    _dir: tempfile::TempDir,
    home: std::path::PathBuf,
    code: std::path::PathBuf,
    run: std::path::PathBuf,
}

fn scratch() -> Run {
    let dir = tempfile::tempdir().unwrap();
    let (code, home, run) = (
        dir.path().join("repo"),
        dir.path().join("home"),
        dir.path().join("run"),
    );
    branch(&code);
    Run {
        _dir: dir,
        home,
        code,
        run,
    }
}

fn start(r: &Run) -> Output {
    let mut args = vec!["review", "start", "--no-recall", "--no-gate", "--cwd"];
    args.extend([
        r.code.to_str().unwrap(),
        "--run-dir",
        r.run.to_str().unwrap(),
    ]);
    craft(&r.home, &args)
}

fn ids(step: &Value) -> Vec<String> {
    step["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap().to_owned())
        .collect()
}

/// Each pending task of `step` carries the plan its kind gets: the lean task agent, its
/// deadline, and a quiet fallback.
fn planned_on_the_lean_agent(step: &Value) {
    let tasks = step["tasks"].as_array().unwrap();
    assert!(!tasks.is_empty(), "{step}");
    for t in tasks {
        let plan = &t["plan"];
        let deadline = match t["kind"].as_str().unwrap() {
            "scout" => 900_000,
            "lens" | "criticLens" | "extra" | "seam" => 5_400_000,
            _ => 1_800_000,
        };
        assert_eq!(plan["agent"], "craft:review-task", "{t}");
        assert_eq!(plan["fallback"], "default-quiet", "{t}");
        assert_eq!(plan["deadlineMs"], deadline, "{t}");
        assert_eq!(plan["floorMs"], 60_000, "{t}");
        assert_eq!(plan["model"], t["model"], "{t}");
    }
}

#[test]
fn a_deadline_the_driver_saw_abandons_its_task_and_every_step_is_planned() {
    let r = scratch();
    let first = ok(&start(&r));
    planned_on_the_lean_agent(&first);
    assert_eq!(ids(&first), ["scout-rust"], "{first}");
    let run = r.run.to_str().unwrap();
    let seen = r#"{"round":1,"tasks":[{"id":"scout-rust","on":"named","agent":"craft:review-task","got":"deadline"}]}"#;
    // A note first, so the run keeps observations the submit must then forget.
    ok(&craft(
        &r.home,
        &["review", "note", "--run", run, "--observed", seen],
    ));
    assert!(r.run.join("host-observed.json").exists());
    let none = r.run.join("none.json");
    std::fs::write(&none, "{}").unwrap();
    let next = ok(&craft(
        &r.home,
        &[
            "review",
            "submit",
            "--run",
            run,
            "--answers",
            none.to_str().unwrap(),
            "--observed",
            seen,
        ],
    ));
    assert!(
        !ids(&next).contains(&"scout-rust".to_owned()),
        "abandoned, never handed out again: {next}"
    );
    planned_on_the_lean_agent(&next);
    let state: Value =
        serde_json::from_str(&std::fs::read_to_string(r.run.join("state.json")).unwrap()).unwrap();
    let not_run = state["notRun"].to_string();
    assert!(
        not_run.contains("rust scout classification")
            && not_run.contains("abandoned at its deadline"),
        "{not_run}"
    );
    assert!(
        !r.run.join("host-observed.json").exists(),
        "the submit took what the run kept"
    );
}

#[test]
fn a_launch_plan_memo_that_cannot_be_saved_still_prints_the_started_step() {
    let r = scratch();
    std::fs::create_dir_all(r.run.join("host-plan.json")).unwrap();
    let out = start(&r);
    let step = ok(&out);
    planned_on_the_lean_agent(&step);
    assert!(
        step["hostLog"].to_string().contains("host-plan.json"),
        "{step}"
    );
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("host-plan.json"),
        "said on stderr too"
    );
}

#[test]
fn a_resume_tries_again_the_agent_an_earlier_session_retired() {
    let r = scratch();
    ok(&start(&r));
    let run = r.run.to_str().unwrap();
    let none = r.run.join("none.json");
    std::fs::write(&none, "{}").unwrap();
    let fell = r#"{"round":1,"tasks":[{"id":"scout-rust","on":"named","agent":"craft:review-task","got":"threw","said":"Error: Agent type 'craft:review-task' not found"},{"id":"scout-rust","on":"default","agent":"craft:review-task","got":"empty"}]}"#;
    let answers = none.to_str().unwrap();
    let retried = ok(&craft(
        &r.home,
        &[
            "review",
            "submit",
            "--run",
            run,
            "--answers",
            answers,
            "--observed",
            fell,
        ],
    ));
    assert_eq!(ids(&retried), ["scout-rust"], "{retried}");
    assert_eq!(
        retried["tasks"][0]["plan"]["insteadOf"],
        "craft:review-task"
    );
    let memo = || -> Value {
        serde_json::from_str(&std::fs::read_to_string(r.run.join("host-plan.json")).unwrap())
            .unwrap()
    };
    assert_eq!(memo()["submittedRound"], 1, "{}", memo());
    let resumed = ok(&craft(
        &r.home,
        &[
            "review",
            "submit",
            "--run",
            run,
            "--answers",
            answers,
            "--resume",
        ],
    ));
    assert_eq!(ids(&resumed), ["scout-rust"], "{resumed}");
    planned_on_the_lean_agent(&resumed);
    assert!(memo().get("retired").is_none(), "{}", memo());
    assert!(memo().get("submittedRound").is_none(), "{}", memo());
}

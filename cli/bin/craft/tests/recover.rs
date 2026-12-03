//! `craft <kind> recover` from the command line, as the Claude Code driver runs it after losing a
//! step (realm @nick/craft, node #731): a run the binary did not finish is stopped where it stands
//! and filed INCOMPLETE once, for the cause the driver's flags choose; its ending pages with
//! `--paged`; a run whose status cannot be read is answered as unknown, nothing filed, exit 0.
#![expect(
    clippy::unwrap_used,
    reason = "the fixture helpers fail the test loudly, like the tests they serve"
)]

use std::path::Path;
use std::process::{Command, Output};

use craft_review::filing::{StopCause, UNFINISHED};
use serde_json::{Value, json};

#[path = "recover/fence.rs"]
mod fence;
#[path = "recover/held.rs"]
mod held;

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

fn run_craft(args: &[&str], home: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_craft"))
        .env("CRAFT_CODE_GRAPH", "")
        .env("HOME", home)
        .env_remove("CLAUDE_PLUGIN_ROOT")
        .args(args)
        .output()
        .unwrap()
}

fn craft(args: &[&str], home: &Path) -> String {
    let out = run_craft(args, home);
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

fn ending(args: &[&str], home: &Path) -> Value {
    serde_json::from_str(&craft(args, home)).unwrap()
}

/// A review started recording over a branch that adds `src/lib.rs`, its run directory.
fn review_started(tmp: &Path) -> String {
    let code = tmp.join("repo");
    std::fs::create_dir_all(code.join("src")).unwrap();
    git(&code, &["init", "-q", "-b", "main"]);
    std::fs::write(code.join("README.md"), "x\n").unwrap();
    git(&code, &["add", "."]);
    git(&code, &["commit", "-qm", "init"]);
    git(&code, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    std::fs::write(code.join("src/lib.rs"), "pub fn f() -> u8 { 1 }\n").unwrap();
    git(&code, &["add", "."]);
    git(&code, &["commit", "-qm", "feat: add f"]);
    let run = tmp.join("run").display().to_string();
    let cwd = code.display().to_string();
    craft(
        &[
            "review",
            "start",
            "--run-dir",
            &run,
            "--base",
            "origin/main",
            "--no-recall",
            "--no-gate",
            "--record",
            "9.9.9",
            "--cwd",
            &cwd,
        ],
        tmp,
    );
    run
}

#[test]
fn a_review_the_binary_did_not_finish_is_filed_once_for_the_cause_the_driver_saw() {
    let tmp = tempfile::tempdir().unwrap();
    let run = review_started(tmp.path());
    let first = ending(
        &["review", "recover", "--run", &run, "--limit", "weekly"],
        tmp.path(),
    );
    assert_eq!(
        (&first["ending"], &first["cause"], &first["run"]),
        (
            &Value::from("stopped"),
            &Value::from("limit"),
            &Value::from(run.as_str())
        ),
        "{first}"
    );
    assert!(!first["phase"].as_str().unwrap().is_empty(), "{first}");
    assert_eq!(first["filed"]["filed"], Value::Bool(true), "{first}");
    assert_eq!(
        incomplete(tmp.path())["notRun"],
        json!([UNFINISHED, StopCause::Limit.note()]),
        "the record's stop line is the cause the driver saw"
    );
    let again = ending(
        &["review", "recover", "--run", &run, "--harness", "--brief"],
        tmp.path(),
    );
    assert_eq!(again["cause"], Value::from("harness"), "{again}");
    assert_eq!(
        again["filed"]["filed"],
        Value::Bool(false),
        "filed once: {again}"
    );
    let paged = craft(&["review", "recover", "--run", &run, "--paged"], tmp.path());
    assert!(
        paged.starts_with(&format!("craft-out {run} ")),
        "the ending pages: {paged}"
    );
}

/// The one INCOMPLETE review record the store under `home` holds.
fn incomplete(home: &Path) -> Value {
    let store = home.join(".craft/runs");
    let records: Vec<Value> = std::fs::read_dir(&store)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with("-workflow-review.json"))
        .map(|p| serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap())
        .filter(|r: &Value| r["verdict"] == json!("INCOMPLETE"))
        .collect();
    assert_eq!(records.len(), 1, "{records:?}");
    records.into_iter().next().unwrap()
}

#[test]
fn a_run_whose_status_cannot_be_read_is_unknown_and_nothing_is_filed() {
    let tmp = tempfile::tempdir().unwrap();
    let gone = tmp.path().join("gone").display().to_string();
    for kind in ["review", "triage", "audit"] {
        let got = ending(&[kind, "recover", "--run", &gone], tmp.path());
        assert_eq!(
            (&got["ending"], &got["cause"]),
            (&Value::from("unknown"), &Value::from("step")),
            "{kind}: {got}"
        );
        assert!(
            !got["failure"].as_str().unwrap().is_empty(),
            "{kind}: {got}"
        );
    }
    assert!(
        !tmp.path().join(".craft/runs/index.jsonl").exists(),
        "nothing filed"
    );
}

#[test]
fn every_kind_s_recovery_waits_while_a_submit_holds_the_run_s_lock() {
    let tmp = tempfile::tempdir().unwrap();
    let run = tmp.path().join("run");
    std::fs::create_dir_all(&run).unwrap();
    let lasting = std::time::Duration::from_millis(800);
    for kind in ["review", "triage", "audit"] {
        let (taken, began) = std::sync::mpsc::channel();
        let dir = run.clone();
        let submit = std::thread::spawn(move || {
            let held = craft_step::claude::lock::hold(&dir).unwrap();
            taken.send(std::time::Instant::now()).unwrap();
            std::thread::sleep(lasting);
            drop(held);
        });
        let held_at = began.recv().unwrap();
        let got = ending(
            &[kind, "recover", "--run", &run.display().to_string()],
            tmp.path(),
        );
        let waited = held_at.elapsed();
        submit.join().unwrap();
        assert!(waited >= lasting, "{kind} waited for the lock: {got}");
        assert_eq!(got["ending"], json!("unknown"), "{kind}: {got}");
    }
}

#[test]
fn a_triage_the_binary_did_not_finish_is_filed_from_its_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let (repo, run) = (tmp.path().join("repo"), tmp.path().join("run"));
    std::fs::create_dir_all(&repo).unwrap();
    let report = repo.join("report.md");
    std::fs::write(&report, "- [High] src/a.rs:1 — a finding\n").unwrap();
    let (repo, run, report) = (
        repo.display().to_string(),
        run.display().to_string(),
        report.display().to_string(),
    );
    craft(
        &[
            "triage",
            "start",
            "--cwd",
            &repo,
            "--run-dir",
            &run,
            "--report",
            &report,
            "--record",
            "9.9.9",
        ],
        tmp.path(),
    );
    let got = ending(
        &[
            "triage",
            "recover",
            "--run",
            &run,
            "--output-tokens",
            "7",
            "--harness",
        ],
        tmp.path(),
    );
    assert_eq!(
        (&got["ending"], &got["cause"], &got["filed"]["filed"]),
        (
            &Value::from("stopped"),
            &Value::from("harness"),
            &Value::Bool(true)
        ),
        "{got}"
    );
    let file = got["filed"]["file"].as_str().unwrap();
    let rec: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    assert_eq!(
        (&rec["outputTokens"], &rec["notRun"]),
        (
            &Value::from(7),
            &json!([UNFINISHED, StopCause::Harness.note()])
        ),
        "{rec}"
    );
}

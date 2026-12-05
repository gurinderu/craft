//! The engines' arguments through the freshly built binary (realm @nick/craft, node #562): read on
//! stdin, a refusal printed as the Workflow driver reads it — one JSON line on stdout, the reasons
//! on stderr, exit 2 — and the arguments taken as the start's options.
#![expect(
    clippy::unwrap_used,
    reason = "the fixture fails the test loudly, like the tests it serves"
)]

use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use serde_json::Value;

#[path = "engine_args/judged.rs"]
mod judged;

fn craft(home: &Path, args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(args)
        .env("HOME", home)
        .env("CRAFT_CODE_GRAPH", "")
        .current_dir(home)
        .env_remove("CLAUDE_PLUGIN_ROOT")
        .env_remove("CRAFT_ROOT")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn a_refusal_is_one_json_line_on_stdout_its_reasons_on_stderr_and_exit_2() {
    let home = tempfile::tempdir().unwrap();
    for (kind, args, first) in [
        (
            "triage",
            r#"{"zz":1,"repo":"rel"}"#,
            "triage-findings cannot honour `zz`",
        ),
        ("audit", r#"{"batchBytes":0}"#, "batchBytes=0 refused"),
        (
            "review",
            r#"{"depth":"deep"}"#,
            r#"review: depth="deep" is not light or full"#,
        ),
    ] {
        let out = craft(home.path(), &[kind, "start", "--engine-args", "-"], args);
        assert_eq!(out.status.code(), Some(2), "{kind}");
        let printed: Value = serde_json::from_slice(&out.stdout).unwrap();
        let refused = printed["refused"].as_array().unwrap();
        assert!(
            refused[0]["why"].as_str().unwrap().starts_with(first),
            "{kind}: {printed}"
        );
        assert!(
            refused[0]["class"]
                .as_str()
                .unwrap()
                .ends_with("nothing ran"),
            "{kind}: {printed}"
        );
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert!(
            stderr.starts_with(&format!("craft: {first}")),
            "{kind}: {stderr}"
        );
    }
    let out = craft(
        home.path(),
        &["triage", "start", "--engine-args", "-"],
        r#"{"zz":1,"repo":"rel"}"#,
    );
    let printed: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        printed["refused"].as_array().unwrap().len(),
        2,
        "every refusal of the triage at once"
    );
}

#[test]
fn a_resume_refused_beside_its_start_options_never_reads_the_run() {
    let home = tempfile::tempdir().unwrap();
    let out = craft(
        home.path(),
        &[
            "audit",
            "submit",
            "--run",
            "/nowhere/run",
            "--resume",
            "--engine-args",
            "-",
        ],
        r#"{"run":"/nowhere/run","path":"src"}"#,
    );
    assert_eq!(out.status.code(), Some(2));
    let printed: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(
        printed["refused"][0]["why"]
            .as_str()
            .unwrap()
            .starts_with("audit cannot honour `path` beside run="),
        "{printed}"
    );
}

#[test]
fn a_triage_start_takes_its_report_from_the_engines_arguments() {
    let home = tempfile::tempdir().unwrap();
    let report = home.path().join("report.md");
    std::fs::write(&report, "## Findings\n").unwrap();
    let run = home.path().join("run");
    let args = serde_json::json!({ "report": report, "repo": home.path() }).to_string();
    let out = craft(
        home.path(),
        &[
            "triage",
            "start",
            "--run-dir",
            run.to_str().unwrap(),
            "--engine-args",
            "-",
        ],
        &args,
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let step: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(step["run"], Value::from(run.to_str().unwrap()), "{step}");
    let state = std::fs::read_to_string(run.join("state.json")).unwrap();
    assert!(
        state.contains(report.to_str().unwrap()),
        "the report reached the run: {state}"
    );
}

#[test]
fn every_command_given_the_engines_arguments_is_judged_before_it_runs() {
    let home = tempfile::tempdir().unwrap();
    let run = home.path().join("run");
    let run = run.to_str().unwrap();
    let start = r#"{"depth":"light"}"#;
    for (argv, args, first) in [
        (
            vec!["review", "submit", "--run", run, "--resume"],
            start,
            "review: its arguments ask for a new run, which `craft review submit` does not run.",
        ),
        (
            vec!["review", "comment", "--run", run],
            start,
            "review: its arguments ask for a new run, which `craft review comment` does not run.",
        ),
        (
            vec!["review", "gate"],
            start,
            "review: its arguments ask for a new run, which `craft review gate` does not run.",
        ),
        (
            vec!["triage", "submit", "--run", run, "--resume"],
            "{}",
            "triage-findings: its arguments ask for a new run, which `craft triage submit` does not run.",
        ),
        (
            vec!["audit", "submit", "--run", run, "--resume"],
            "{}",
            "audit: its arguments ask for a new run, which `craft audit submit` does not run.",
        ),
    ] {
        let mut argv = argv;
        argv.extend(["--engine-args", "-"]);
        let out = craft(home.path(), &argv, args);
        let said = String::from_utf8_lossy(&out.stdout).into_owned();
        assert_eq!(out.status.code(), Some(2), "{argv:?}: {said}");
        let printed: Value = serde_json::from_str(&said).unwrap();
        assert!(
            printed["refused"][0]["why"]
                .as_str()
                .unwrap()
                .starts_with(first),
            "{argv:?}: {printed}"
        );
        assert_eq!(
            printed["refused"][0]["class"],
            "the engine's arguments did not reach the binary whole, nothing ran",
            "{argv:?}: the driver chose the command from these arguments, so a mismatch is its hand-off's"
        );
        assert!(!run_dir_made(home.path()), "{argv:?}: nothing ran");
    }
}

fn run_dir_made(home: &Path) -> bool {
    home.join("run").exists()
}

#[test]
fn a_refusal_quoting_the_callers_text_reaches_neither_the_driver_nor_the_terminal_as_an_escape() {
    let home = tempfile::tempdir().unwrap();
    let args = serde_json::json!({ "zz\u{1b}[31m\u{7}": 1 }).to_string();
    for kind in ["review", "triage", "audit"] {
        let out = craft(home.path(), &[kind, "start", "--engine-args", "-"], &args);
        assert_eq!(out.status.code(), Some(2), "{kind}");
        let printed: Value = serde_json::from_slice(&out.stdout).unwrap();
        let why = printed["refused"][0]["why"].as_str().unwrap();
        assert!(
            why.contains(r"`zz\u001b[31m\u0007`"),
            "{kind}: the name, each control escaped: {why:?}"
        );
        assert!(!why.chars().any(char::is_control), "{kind}: {why:?}");
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert!(
            !stderr.trim_end().chars().any(char::is_control),
            "{kind}: {stderr:?}"
        );
    }
}

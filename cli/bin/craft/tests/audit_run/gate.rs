#![expect(
    clippy::unwrap_used,
    reason = "fixture failures must fail the owning test"
)]
//! The mechanical gate `craft audit run` runs once at its start, its tools stand-ins on PATH: a red
//! one ends the audit Block before any host task, a complete pass that exits 0; one left unknown
//! holds a clean pass at Warning; `--no-gate` runs none and the report says so; a resume takes no
//! `--no-gate`.
use std::path::Path;
use std::process::{Command, Output};

use super::fixture::{Bench, read, result, stdout};

pub fn tool(dir: &Path, name: &str, script: &str) {
    crate::common::write_executable(&dir.join(name), &format!("#!/bin/sh\n{script}\n")).unwrap();
}

/// The bench's repository with a flake and a Nix file beside its Python one, and stand-ins for
/// the Nix tools under `tools/`: `nix` runs `flake` and logs each call, the linters answer clean.
pub fn nix(b: &Bench, flake: &str) {
    let repo = b.path("repo");
    std::fs::write(repo.join("flake.nix"), "{ }\n").unwrap();
    std::fs::write(repo.join("a.nix"), "{ }\n").unwrap();
    let ok = Command::new("git")
        .arg("-C")
        .arg(&repo)
        .args(["add", "-A"])
        .status()
        .unwrap();
    assert!(ok.success());
    let tools = b.path("tools");
    std::fs::create_dir_all(&tools).unwrap();
    let log = b.path("nix.log");
    tool(
        &tools,
        "nix",
        &format!("echo \"$*\" >> '{}'\n{flake}", log.display()),
    );
    tool(&tools, "statix", "exit 0");
    tool(&tools, "deadnix", "exit 0");
}

/// `craft audit run` over the bench, its gate's tools found under `tools/` first.
fn run(b: &Bench, mode: &str, extra: &[&str]) -> Output {
    let path = format!(
        "{}:{}",
        b.path("tools").display(),
        std::env::var("PATH").unwrap_or_default()
    );
    b.command("codex", mode)
        .env("PATH", path)
        .arg("--cwd")
        .arg(b.path("repo"))
        .arg("--run-dir")
        .arg(b.path("run"))
        .args(extra)
        .output()
        .unwrap()
}

#[test]
fn a_red_gate_ends_the_audit_block_before_any_host_task_and_exits_0_as_a_complete_pass() {
    let b = Bench::new();
    nix(&b, "echo 'error: attribute x missing' >&2; exit 1");
    let out = run(&b, "ok", &[]);
    b.expect(&out, 0);
    let event = result(&out);
    assert_eq!(event["verdict"], "Block", "{event}");
    assert!(event["unread"].is_null(), "{event}");
    assert!(b.calls().is_empty(), "no lens ran over a red gate");
    let said = stdout(&out);
    assert!(
        said.contains("The audit is complete. Its verdict: Block."),
        "{said}"
    );
    assert!(
        said.contains("⛔ Block — mechanical gate is red (nix)."),
        "{said}"
    );
    let report = std::fs::read_to_string(b.path("run/report.md")).unwrap();
    assert!(report.contains("NOT RUN (gate red)"), "{report}");
    assert!(report.contains("- **nix**: FAIL"), "{report}");
    let rec = read(&b.path("run/record.json"));
    assert_eq!(rec["gate"]["status"], "fail", "{rec}");
    assert_eq!(b.index().len(), 1);
    let again = b.resume("codex", "ok");
    b.expect(&again, 0);
    assert_eq!(result(&again)["verdict"], "Block");
    assert!(
        b.calls().is_empty(),
        "a resume runs no lens over a red gate"
    );
    let log = std::fs::read_to_string(b.path("nix.log")).unwrap();
    assert_eq!(log.lines().count(), 1, "a resume never runs the gate again");
}

#[test]
fn an_unknown_gate_holds_a_clean_pass_at_warning() {
    let b = Bench::new();
    nix(&b, "exit 0");
    std::fs::remove_file(b.path("tools/statix")).unwrap();
    let out = run(&b, "ok", &[]);
    b.expect(&out, 0);
    assert_eq!(result(&out)["verdict"], "Warning");
    let report = std::fs::read_to_string(b.path("run/report.md")).unwrap();
    assert!(report.contains("statix is not installed"), "{report}");
}

#[test]
fn no_gate_runs_no_tool_and_the_report_names_it_skipped() {
    let b = Bench::new();
    nix(&b, "echo 'error: attribute x missing' >&2; exit 1");
    let out = run(&b, "ok", &["--no-gate"]);
    b.expect(&out, 0);
    assert_eq!(result(&out)["verdict"], "Approve");
    assert!(!b.path("nix.log").exists(), "no gate tool ran");
    let report = std::fs::read_to_string(b.path("run/report.md")).unwrap();
    assert!(
        report.contains("Not run: skipped on request (`--no-gate`)"),
        "{report}"
    );
    let rec = read(&b.path("run/record.json"));
    assert_eq!(rec["gate"]["status"], "skipped", "{rec}");
}

#[test]
fn a_resume_refuses_the_gate_options_before_the_host() {
    for given in [&["--no-gate"][..], &["--gate-budget", "5"]] {
        let b = Bench::new();
        let out = b
            .command("codex", "ok")
            .arg("--run")
            .arg(b.path("absent-run"))
            .args(given)
            .output()
            .unwrap();
        b.expect(&out, 2);
        assert!(
            String::from_utf8_lossy(&out.stderr).contains(given[0]),
            "{given:?}"
        );
        assert!(b.calls().is_empty());
    }
}

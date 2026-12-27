use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use super::{executions, triage_fixture::Bench};

#[path = "../run_interrupt/fixture.rs"]
mod review_fixture;

fn wait_for(what: &str, mut ready: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(30);
    while !ready() {
        assert!(Instant::now() < until, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn terminate(mut child: Child) {
    // `wait` closes stdin first; a delegated run would then race the signal against end of input.
    let stdin = child.stdin.take();
    assert!(
        Command::new("kill")
            .args(["-TERM", &child.id().to_string()])
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(child.wait_with_output().unwrap().status.code(), Some(143));
    drop(stdin);
}

#[test]
fn two_quiet_delegated_processes_are_discoverable_and_death_is_not_running() {
    let a = Bench::new();
    let b = Bench::new();
    let store = a.path("home/.craft/runs");
    let mut first = a
        .delegated("opencode", "ok")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let second = b
        .delegated("opencode", "ok")
        .env("HOME", a.path("home"))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    wait_for("two active executions", || {
        let found = executions(&store);
        found.len() == 2 && found.iter().all(|r| !r.snapshot.attempts.is_empty())
    });
    let found = executions(&store);
    assert!(found.iter().all(|r| r.status == "running"));
    assert_ne!(found[0].snapshot.id, found[1].snapshot.id);
    assert_ne!(found[0].snapshot.run, found[1].snapshot.run);
    let first_pid = first.id();
    first.kill().unwrap();
    first.wait().unwrap();
    let dead = executions(&store)
        .into_iter()
        .find(|r| r.snapshot.pid == first_pid)
        .unwrap();
    assert_eq!(dead.status, "interrupted");
    assert_eq!(
        dead.snapshot.status, "running",
        "abnormal exit has no final publication"
    );
    terminate(second);
    assert!(executions(&store).iter().all(|r| r.status == "interrupted"));
}

fn quiet_gate(bench: &review_fixture::Bench) {
    crate::common::write_executable(
        &bench.bin.join("cargo"),
        "#!/bin/sh\necho quiet > \"$(dirname \"$0\")/gate-active\"\nsleep 300\n",
    )
    .unwrap();
}

#[test]
fn quiet_review_gate_registers_before_agents_and_works_without_event_stream() {
    let b = review_fixture::Bench::new();
    quiet_gate(&b);
    let child = b.review(true);
    wait_for("quiet gate", || b.bin.join("gate-active").exists());
    let found = executions(&b.home.join(".craft/runs"));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].status, "running");
    assert_eq!(found[0].snapshot.kind, "review");
    assert_eq!(found[0].snapshot.phase, "prepare");
    assert!(found[0].snapshot.attempts.is_empty());
    terminate(child);
    assert_eq!(
        executions(&b.home.join(".craft/runs"))[0].status,
        "interrupted"
    );
}

#[test]
fn quiet_audit_gate_is_registered_before_agents_too() {
    let b = review_fixture::Bench::new();
    quiet_gate(&b);
    let path = std::env::join_paths(
        std::iter::once(b.bin.clone())
            .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
    )
    .unwrap();
    let child = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args([
            "audit",
            "run",
            "--backend",
            "codex",
            "--no-preflight",
            "--cwd",
        ])
        .arg(&b.repo)
        .arg("--craft-root")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.."))
        .env("HOME", &b.home)
        .env("PATH", path)
        .env_remove("CRAFT_ROOT")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for("audit quiet gate", || b.bin.join("gate-active").exists());
    let found = executions(&b.home.join(".craft/runs"));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].status, "running");
    assert_eq!(found[0].snapshot.kind, "audit");
    assert!(found[0].snapshot.attempts.is_empty());
    terminate(child);
    assert_eq!(
        executions(&b.home.join(".craft/runs"))[0].status,
        "interrupted"
    );
}

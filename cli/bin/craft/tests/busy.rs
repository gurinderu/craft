//! A step another process held the run from, through the real binary: this test holds the run's
//! lock as a submit does across its step, and `craft triage unfinished --run` — a step command
//! that takes it — waits the lock's own bound (45 s, nothing shortened) and then prints the busy
//! line of `content/parity/busy-refusal.json`, alone, on stdout, its error text on stderr only,
//! and exits 75: what the Claude Code drivers read as busy rather than a lost step.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the fixture fails the test loudly, like the tests it serves"
)]

use std::path::Path;
use std::process::Command;
use std::time::Instant;

use serde_json::Value;

/// `content/parity/busy-refusal.json`, its run `/tmp/run-r` named `run`.
fn held_as(run: &Path) -> (u64, Value) {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/parity/busy-refusal.json");
    let text = std::fs::read_to_string(file)
        .unwrap()
        .replace("/tmp/run-r", &run.display().to_string());
    let parity: Value = serde_json::from_str(&text).unwrap();
    (parity["exit"].as_u64().unwrap(), parity["printed"].clone())
}

#[test]
fn a_step_another_process_holds_the_run_from_prints_its_busy_line_alone_and_exits_75() {
    let tmp = tempfile::tempdir().unwrap();
    let run = tmp.path().join("run");
    std::fs::create_dir(&run).unwrap();
    // Held as a submit holds it across its step: another open handle on the run's lock file.
    let other = craft_step::claude::lock::hold(&run).unwrap();
    let began = Instant::now();
    let out = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(["triage", "unfinished", "--cause", "limit", "--run"])
        .arg(&run)
        .env("HOME", tmp.path().join("home"))
        .env_remove("CLAUDE_PLUGIN_ROOT")
        .env_remove("CRAFT_ROOT")
        .output()
        .unwrap();
    let waited = began.elapsed();
    drop(other);
    let (stdout, stderr) = (
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    let (exit, printed) = held_as(&run);
    assert_eq!(
        out.status.code().map(i64::from),
        i64::try_from(exit).ok(),
        "stdout={stdout}\nstderr={stderr}"
    );
    assert!(
        waited >= craft_step::claude::lock::TIMEOUT,
        "it waited the lock's own bound: {waited:?}"
    );
    let lines: Vec<&str> = stdout.lines().collect();
    assert!(
        stdout.ends_with('\n') && lines.len() == 1,
        "the busy line alone on stdout: {stdout:?}"
    );
    let line: Value = serde_json::from_str(lines.first().unwrap()).unwrap();
    assert_eq!(line, printed, "the busy line the drivers read");
    assert!(
        stderr.starts_with("craft: taking the run's lock in ") && !stderr.contains("{\"busy\""),
        "the error text on stderr only: {stderr:?}"
    );
    assert!(
        !tmp.path().join("home/.craft/runs").exists(),
        "nothing filed"
    );
}

//! A stop during the gate `craft audit run` runs at its start: the tool is killed with its group,
//! no lens task is handed out, the run exits with the signal's code, and it is gone on with only by
//! a new audit.
use std::process::Command;

use super::fixture::{Bench, stdout};
use super::gate::{nix, tool};

#[test]
fn a_stop_during_the_gate_kills_its_tool_runs_no_lens_and_asks_for_a_new_audit() {
    let b = Bench::new();
    nix(&b, "exit 0");
    let pid = b.path("nix.pid");
    tool(
        &b.path("tools"),
        "nix",
        &format!(
            "echo $$ > '{}.tmp' && mv '{0}.tmp' '{0}'\nexec sleep 300",
            pid.display()
        ),
    );
    let path = format!(
        "{}:{}",
        b.path("tools").display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let child = b
        .command("codex", "ok")
        .env("PATH", path)
        .arg("--cwd")
        .arg(b.path("repo"))
        .arg("--run-dir")
        .arg(b.path("run"))
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let bound = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while !pid.exists() && std::time::Instant::now() < bound {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(pid.exists(), "the gate never ran nix");
    let kill = |sig: &str, who: &str| Command::new("kill").args([sig, who]).status().unwrap();
    assert!(kill("-TERM", &child.id().to_string()).success());
    let out = child.wait_with_output().unwrap();
    let tool_pid = std::fs::read_to_string(&pid).unwrap();
    let stat = std::fs::read_to_string(format!("/proc/{}/stat", tool_pid.trim()));
    let gone = stat.map_or(true, |s| {
        s.rsplit(')').next().unwrap().trim_start().starts_with('Z')
    });
    if !gone {
        kill("-KILL", tool_pid.trim());
    }
    assert!(gone, "the gate's tool outlived the stop");
    b.expect(&out, 143);
    assert!(b.calls().is_empty(), "no lens task over a cut gate");
    let said = stdout(&out);
    assert!(said.contains("Start a new audit"), "{said}");
    assert!(!b.path("run/report.md").exists());
    let again = b.resume("codex", "ok");
    assert_ne!(again.status.code(), Some(0), "{}", stdout(&again));
    assert!(b.calls().is_empty());
}

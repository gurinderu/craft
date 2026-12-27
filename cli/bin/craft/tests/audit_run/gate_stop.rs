#![expect(
    clippy::unwrap_used,
    reason = "fixture failures must fail the owning test"
)]
//! A stop during the gate `craft audit run` runs at its start: the tool is killed with its group,
//! no lens task is handed out, the run exits with the signal's code, and it is gone on with only by
//! a new audit — in another run directory when the start named one — never by a resume.
use std::process::{Command, Output};

use super::fixture::{Bench, result, stdout};
use super::gate::{nix, tool};
use crate::ours;

/// `craft audit run` over the bench, its gate's `nix` waiting until craft is sent SIGTERM, with
/// `--run-dir` as given: its output, once the tool is gone.
fn cut(b: &Bench, run_dir: Option<&str>) -> Output {
    nix(b, "exit 0");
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
    // Its processes carry the test's mark: only one `/proc` shows it on is ever signalled.
    let mark = ours::fresh();
    let mut c = b.command("codex", "ok");
    c.env("PATH", path)
        .env(ours::MARK, &mark)
        .arg("--cwd")
        .arg(b.path("repo"));
    if let Some(dir) = run_dir {
        c.arg("--run-dir").arg(b.path(dir));
    }
    let child = c
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let bound = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while !pid.exists() && std::time::Instant::now() < bound {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(pid.exists(), "the gate never ran nix");
    let seen = ours::seen(
        std::fs::read_to_string(&pid)
            .unwrap()
            .trim()
            .parse()
            .unwrap(),
        &mark,
    );
    assert!(
        matches!(seen, Ok(ours::Seen::Ours)),
        "the gate's tool carries the test's mark: {seen:?}"
    );
    let kill = |sig: &str, who: &str| Command::new("kill").args([sig, who]).status().unwrap();
    assert!(kill("-TERM", &child.id().to_string()).success());
    let out = child.wait_with_output().unwrap();
    let tool_pid = std::fs::read_to_string(&pid).unwrap();
    // Gone (or a zombie); one still running killed only while `/proc` shows it the test's own,
    // never a pid another process took since (realm @nick/craft, node #959).
    let left = ours::outliving(&[tool_pid.trim().parse().unwrap()], &mark);
    assert!(
        left.is_empty(),
        "the gate's tool outlived the stop: {left:?}"
    );
    b.expect(&out, 143);
    assert!(b.calls().is_empty(), "no lens task over a cut gate");
    // How to start again is in the answer, and the stream says so.
    let event = result(&out);
    assert_eq!(event.get("says_next"), Some(&true.into()), "{event}");
    out
}

#[test]
fn a_stop_during_the_gate_of_a_named_run_dir_asks_for_a_new_audit_in_another_never_a_resume() {
    let b = Bench::new();
    let said = stdout(&cut(&b, Some("run")));
    let run = b.path("run").display().to_string();
    assert!(
        said.contains(&format!(
            "start a new audit with a `--run-dir` other than {run}, which keeps the cut run"
        )),
        "{said}"
    );
    assert!(!said.contains("To resume it"), "{said}");
    assert!(!b.path("run/report.md").exists());
    let again = b.resume("codex", "ok");
    b.expect(&again, 1);
    let said = stdout(&again);
    assert!(
        said.contains(&format!(
            "the run in {run} was cut short while its mechanical gate ran"
        )) && said.contains("Start a new audit: this command without `--run`"),
        "{said}"
    );
    assert!(!said.contains("To resume it"), "{said}");
    assert!(b.calls().is_empty());
}

#[test]
fn a_stop_during_the_gate_of_a_run_in_its_own_directory_asks_for_the_same_command_again() {
    let b = Bench::new();
    let said = stdout(&cut(&b, None));
    assert!(
        said.contains("start a new audit: this command again"),
        "{said}"
    );
    assert!(
        !said.contains("To resume it") && !said.contains("--run-dir"),
        "{said}"
    );
}

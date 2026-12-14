use std::process::Command;
use std::time::{Duration, Instant};

#[cfg(target_os = "linux")]
use crate::run::ours;

use super::output;

/// Whether `pid`, a process carrying `mark`, is gone (or a zombie) within a few seconds:
/// reparented and reaped once killed. One of the test's still running is killed — only while
/// `/proc` shows it the test's own, never a pid another process took since (realm @nick/craft,
/// node #959).
#[cfg(target_os = "linux")]
fn gone(pid: &str, mark: &str) -> bool {
    let pid = pid.parse().unwrap();
    crate::run::ours::outliving_after(&[pid], mark, Duration::from_secs(2)).is_empty()
}

#[test]
fn a_command_within_its_limit_answers() {
    let mut c = Command::new("sh");
    c.args(["-c", "echo out; echo err >&2; exit 3"]);
    let o = output(c, Duration::from_secs(5)).unwrap();
    assert_eq!(
        (o.status.code(), o.stdout.as_slice(), o.stderr.as_slice()),
        (Some(3), &b"out\n"[..], &b"err\n"[..])
    );
}

#[test]
fn a_command_past_its_limit_is_stopped_and_said() {
    let mut c = Command::new("sleep");
    c.arg("30");
    let began = Instant::now();
    let why = output(c, Duration::from_millis(300)).unwrap_err();
    assert!(
        began.elapsed() < Duration::from_secs(5),
        "{:?}",
        began.elapsed()
    );
    assert!(why.contains("did not answer within"), "{why}");
}

#[test]
fn a_missing_program_is_said() {
    let why = output(
        Command::new("craft-no-such-program"),
        Duration::from_secs(1),
    )
    .unwrap_err();
    assert!(why.contains("not found"), "{why}");
}

#[test]
fn a_command_whose_child_holds_its_output_past_the_limit_is_said() {
    let mut c = Command::new("sh");
    c.args(["-c", "sleep 5 & echo out"]);
    let began = Instant::now();
    let why = output(c, Duration::from_secs(1)).unwrap_err();
    assert!(
        began.elapsed() < Duration::from_secs(3),
        "{:?}",
        began.elapsed()
    );
    assert!(why.contains("did not answer within"), "{why}");
}

#[cfg(target_os = "linux")]
#[test]
fn a_detached_command_past_its_limit_is_stopped_with_its_group() {
    let d = tempfile::tempdir().unwrap();
    let pid = d.path().join("pid");
    let mark = ours::fresh();
    let mut c = Command::new("sh");
    c.env(ours::MARK, &mark).args([
        "-c",
        &format!("sleep 30 & echo $! > '{}'; wait", pid.display()),
    ]);
    craft_review::cancel::detached(&mut c);
    let why = output(c, Duration::from_millis(500)).unwrap_err();
    assert!(why.contains("did not answer within"), "{why}");
    let child = std::fs::read_to_string(&pid).unwrap();
    assert!(
        gone(child.trim(), &mark),
        "the command's child {child} outlived its limit"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn a_detached_command_whose_child_holds_its_output_past_the_limit_is_stopped_with_its_group() {
    let d = tempfile::tempdir().unwrap();
    let pid = d.path().join("pid");
    let mark = ours::fresh();
    let mut c = Command::new("sh");
    c.env(ours::MARK, &mark).args([
        "-c",
        &format!("sleep 30 & echo $! > '{}'; echo out", pid.display()),
    ]);
    craft_review::cancel::detached(&mut c);
    let why = output(c, Duration::from_secs(1)).unwrap_err();
    assert!(why.contains("did not answer within"), "{why}");
    let child = std::fs::read_to_string(&pid).unwrap();
    assert!(
        gone(child.trim(), &mark),
        "the command's child {child} outlived its limit"
    );
}

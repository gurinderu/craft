//! `bounded` returns within its limit whatever the program leaves behind, stops with the run, and
//! refuses output it cannot read whole.

#[cfg(unix)]
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
#[cfg(unix)]
use std::time::Instant;

use super::{CbmError, bounded};
use crate::cancel::Cancel;
#[cfg(unix)]
use crate::gone::{gone, pid_written};

fn sh(script: &str) -> Command {
    let mut c = Command::new("sh");
    c.args(["-c", script]);
    c
}

fn run(script: &str, limit: Duration) -> Result<(bool, String, String), CbmError> {
    bounded(sh(script), limit, &Cancel::default())
}

/// A pid file's path in `dir` and the shell words that write `pid` (`$!`, say) into it whole: a
/// reader sees it all or not at all.
#[cfg(unix)]
fn pid_file(dir: &Path, pid: &str) -> (PathBuf, String) {
    let file = dir.join("pid");
    let words = format!("echo {pid} > '{0}.tmp'; mv '{0}.tmp' '{0}'", file.display());
    (file, words)
}

/// Kills what a test left running, whatever its verdict.
#[cfg(unix)]
fn kill(pid: i32) {
    let pid = nix::unistd::Pid::from_raw(pid);
    nix::sys::signal::kill(pid, nix::sys::signal::Signal::SIGKILL).unwrap_or(());
}

/// What the program a test leaves running outlives: the answer is due before it, at its limit.
#[cfg(unix)]
const LIMIT: Duration = Duration::from_secs(30);

#[cfg(unix)]
#[test]
fn a_program_that_leaves_a_child_holding_its_stdout_returns_at_once() {
    // The child outlives the limit fourfold: an answer that waited for the stdout it holds comes
    // after the limit or as its timeout, however slow the host.
    let t = tempfile::tempdir().unwrap();
    let (pid, write) = pid_file(t.path(), "$!");
    let start = Instant::now();
    let got = run(&format!("echo hi; sleep 120 & {write}"), LIMIT);
    let took = start.elapsed();
    let child = pid_written(&pid, Duration::ZERO).expect("the program wrote its child's pid");
    kill(child);
    assert!(took < LIMIT, "{took:?}");
    let (ok, out, _) = got.unwrap();
    assert!(ok);
    assert_eq!(out.trim(), "hi");
}

#[cfg(unix)]
#[test]
fn a_child_that_left_the_group_and_holds_stdout_does_not_hold_the_answer() {
    // `setsid` puts the sleeper in a session of its own, out of the group's kill.
    let t = tempfile::tempdir().unwrap();
    // Its own `$$`, escaped from the program's shell in the double quotes.
    let (pid, write) = pid_file(t.path(), "\\$\\$");
    let script = format!("echo hi; setsid sh -c \"{write}; exec sleep 120\" &");
    let start = Instant::now();
    let got = run(&script, LIMIT);
    let took = start.elapsed();
    // Out of the group, it may write its pid only after the answer.
    if let Some(child) = pid_written(&pid, Duration::from_secs(20)) {
        kill(child);
    }
    assert!(took < LIMIT, "{took:?}");
    assert_eq!(got.unwrap().1.trim(), "hi");
}

#[cfg(unix)]
#[test]
fn a_program_past_the_limit_is_killed_with_its_group() {
    // The limit counts from the spawn, so on a loaded host it can pass before the program has
    // started its child: such a try kills nothing the test can name, and is made again with a
    // longer limit, each far short of the child's minute.
    for limit in [300, 2_000, 10_000].map(Duration::from_millis) {
        let t = tempfile::tempdir().unwrap();
        let (pid, write) = pid_file(t.path(), "$!");
        let start = Instant::now();
        let got = run(&format!("sleep 60 & {write}; wait"), limit);
        let took = start.elapsed();
        assert!(matches!(got, Err(CbmError::Timeout(_))), "{got:?}");
        // Cut at its limit, not when its child would have ended.
        assert!(took < Duration::from_secs(30), "{took:?}");
        let Some(child) = pid_written(&pid, Duration::ZERO) else {
            continue;
        };
        assert!(gone(child), "the program's own child {child} outlived it");
        return;
    }
    panic!("the program never started its child within the longest limit");
}

#[cfg(unix)]
#[test]
fn a_stop_kills_the_program_and_says_so() {
    let t = tempfile::tempdir().unwrap();
    let (pid, write) = pid_file(t.path(), "$$");
    let cancel = Cancel::default();
    let stopper = cancel.clone();
    // The stop comes once the program runs, however long the host takes to start it; from then on
    // only the kill ends it before its minute.
    let ready = pid.clone();
    let cancelled_at = std::thread::spawn(move || {
        pid_written(&ready, Duration::from_secs(20));
        let at = Instant::now();
        stopper.cancel();
        at
    });
    let got = bounded(sh(&format!("{write}; exec sleep 60")), LIMIT, &cancel);
    let ended = Instant::now();
    let took = ended.saturating_duration_since(cancelled_at.join().unwrap());
    assert!(took < Duration::from_secs(15), "{took:?}");
    assert_eq!(got, Err(CbmError::Stopped));
    let program = pid_written(&pid, Duration::ZERO).expect("the program wrote its pid");
    assert!(gone(program), "the program {program} outlived the stop");
}

#[test]
fn an_answer_past_a_pipe_buffer_is_read_whole() {
    let got = run(
        "head -c 200000 /dev/zero | tr '\\0' a",
        Duration::from_secs(10),
    );
    assert_eq!(got.unwrap().1.len(), 200_000);
}

#[test]
fn a_stdout_over_the_cap_is_a_failed_answer() {
    let script = format!("head -c {} /dev/zero", super::CAP + 1);
    let err = run(&script, Duration::from_secs(20))
        .unwrap_err()
        .to_string();
    assert!(err.contains("stdout unreadable: over"), "{err}");
}

#[test]
fn a_stdout_that_is_not_text_is_named_unreadable() {
    let err = run("printf '\\377'", Duration::from_secs(10))
        .unwrap_err()
        .to_string();
    assert!(err.starts_with("stdout unreadable"), "{err}");
}

#[test]
fn the_last_line_is_the_last_non_empty_one_of_stderr_then_stdout() {
    assert_eq!(super::last_line("boom\n", "\n  \n"), "boom");
    assert_eq!(super::last_line("", "a\nb\n"), "b");
    assert_eq!(super::last_line("", ""), "no message");
}

//! The triage's two ends when its stderr is read late (realm @nick/craft, node #690), as the
//! audit's are: the stream is full as the run ends, and the result still reaches the reader once
//! it reads — a run that returned without waiting for its writer would leave the result unwritten.
//! A refusal before anything ran ends that way, and so does the outcome of a pass that ran.

use std::process::Command;

use super::fixture::{Bench, result};
use super::late_reader::read_late;

#[test]
fn a_refused_triage_whose_stderr_is_full_still_gives_its_result_to_a_late_reader() {
    let (_b, out) = read_late("the triage", || {
        let b = Bench::new();
        let mut command = b.command("opencode", "ok");
        command.args([
            "--delegate",
            "--agents",
            "review-task",
            "--prior-ledger",
            "-",
            "--report",
            "r",
        ]);
        (b, command)
    });
    let answer = String::from_utf8_lossy(&out.stdout);
    assert!(
        answer.starts_with("Triage refused: "),
        "{}\n{answer}",
        out.status
    );
    assert_eq!(out.status.code(), Some(2), "{answer}");
    let event = result(&out);
    assert_eq!(event["exit_code"], 2, "{event}");
    assert!(event["run"].is_null(), "{event}");
}

#[test]
fn a_pass_that_ran_whose_stderr_is_full_still_gives_its_result_to_a_late_reader() {
    let (b, out) = read_late("the triage", || started("unjudged"));
    let answer = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{answer}");
    assert!(answer.contains("INCOMPLETE"), "{answer}");
    let event = b.made(&out);
    assert_eq!(event["exit_code"], 1, "{event}");
    // The pass ran: its tasks went to the host, and one finding's validator died.
    assert!(!b.calls().is_empty());
}

/// A new bench and its triage on codex in `mode`.
fn started(mode: &str) -> (Bench, Command) {
    let b = Bench::new();
    let command = b.new_run("codex", mode);
    (b, command)
}

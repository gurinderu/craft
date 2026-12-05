//! The audit's two ends when its stderr is read late (realm @nick/craft, node #690): the stream is
//! full as the run ends, and the result still reaches the reader once it reads — a run that returned
//! without waiting for its writer would leave the result unwritten. A refusal before anything ran
//! ends that way, and so does the outcome of a pass that ran.

use std::process::Command;

use super::fixture::{Bench, result, stdout};
use super::late_reader::read_late;

#[test]
fn a_refused_audit_whose_stderr_is_full_still_gives_its_result_to_a_late_reader() {
    let (_b, out) = read_late("the audit", || started("ok", &["--path", "nowhere"]));
    let answer = stdout(&out);
    assert!(
        answer.starts_with("Audit refused: "),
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
    let (b, out) = read_late("the audit", || started("unjudged", &[]));
    let answer = stdout(&out);
    assert_eq!(out.status.code(), Some(1), "{answer}");
    assert!(answer.contains("The audit is INCOMPLETE."), "{answer}");
    let event = result(&out);
    assert_eq!(event["exit_code"], 1, "{event}");
    assert_eq!(event["unjudged"], 1, "{event}");
    // The pass ran: its tasks went to the host. What it answered is the event's: one finding was
    // left unjudged.
    assert!(!b.calls().is_empty());
}

/// A new bench and its audit on codex in `mode` with `extra`.
fn started(mode: &str, extra: &[&str]) -> (Bench, Command) {
    let b = Bench::new();
    let mut command = b.new_run("codex", mode);
    command.args(extra);
    (b, command)
}

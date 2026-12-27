//! The triage's event stream end to end, the binary itself run (realm @nick/craft, node #690):
//! a refusal before anything ran ends the way the review's does.

use super::fixture::{Bench, result};

#[test]
fn a_refusal_before_the_host_ends_in_the_event_stream_too() {
    let b = Bench::new();
    let out = b
        .command("opencode", "ok")
        .args([
            "--delegate",
            "--agents",
            "review-task",
            "--prior-ledger",
            "-",
            "--report",
            "r",
        ])
        .output()
        .unwrap();
    b.expect(&out, 2);
    // The refusal is the stream's one event, its answer on stdout: the same end as the review's.
    let event = result(&out);
    assert_eq!(event["exit_code"], 2);
    assert_eq!(event["says_next"], false, "{event}");
    assert!(event["run"].is_null(), "{event}");
    assert_eq!(
        String::from_utf8_lossy(&out.stderr).lines().count(),
        1,
        "the refusal is the stream's one event"
    );
    let answer = String::from_utf8_lossy(&out.stdout);
    assert!(answer.contains("Triage refused"), "{answer}");
    assert!(answer.contains("--delegate cannot share stdin"), "{answer}");
    assert!(answer.contains("Nothing ran"), "{answer}");
    assert!(b.calls().is_empty());
}

/// The last event a triage emits says whether its answer names the way to go on: a stop names the
/// resume, a plan and a refusal name none.
#[test]
fn the_last_event_says_whether_the_answer_names_the_way_to_go_on() {
    for (mode, code, says_next) in [("limit", 1, true), ("missing", 1, false), ("ok", 0, false)] {
        let b = Bench::new();
        let out = b.start("codex", mode);
        b.expect(&out, code);
        let event = b.made(&out);
        assert_eq!(event["says_next"], says_next, "{mode}: {event}");
        assert_eq!(event["finished"], code == 0, "{mode}: {event}");
        let answer = String::from_utf8_lossy(&out.stdout);
        assert_eq!(
            answer.contains("To resume it"),
            says_next,
            "{mode}: {answer}"
        );
    }
}

/// A new triage names its directory on the stream, once: its start has no gate, so nothing before
/// it says the run was taken.
#[test]
fn a_new_triage_names_its_directory() {
    let b = Bench::new();
    let out = b.start("codex", "ok");
    assert_eq!(b.made(&out)["finished"], true);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let named: Vec<serde_json::Value> = stderr
        .lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap())
        .filter(|e| e["type"] == "run_identified")
        .collect();
    assert_eq!(named.len(), 1, "{stderr}");
    assert_eq!(named[0]["run"], b.path("run").display().to_string());
}

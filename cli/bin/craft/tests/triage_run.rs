//! Native triage through the real binary and controlled, read-only host CLIs (#616).
#[cfg(target_os = "linux")]
#[path = "../../../test-support/blocked.rs"]
mod blocked;
#[path = "triage_run/boundaries.rs"]
mod boundaries;
#[cfg(unix)]
#[path = "triage_run/busy.rs"]
mod busy;
mod common;
#[path = "triage_run/declined.rs"]
mod declined;
#[path = "triage_run/delegate.rs"]
mod delegate;
#[path = "triage_run/events.rs"]
mod events;
#[cfg(unix)]
#[path = "common/fetched.rs"]
mod fetched;
#[path = "triage_run/fixture.rs"]
mod fixture;
#[cfg(target_os = "linux")]
#[path = "triage_run/interrupt.rs"]
mod interrupt;
#[cfg(target_os = "linux")]
#[path = "triage_run/interrupt_agy.rs"]
mod interrupt_agy;
#[path = "../../../test-support/last_event.rs"]
mod last_event;
#[cfg(target_os = "linux")]
#[path = "triage_run/late.rs"]
mod late;
#[cfg(target_os = "linux")]
#[path = "../../../test-support/late_reader.rs"]
mod late_reader;
#[path = "../../../test-support/lines_within.rs"]
mod lines_within;
#[cfg(unix)]
#[path = "triage_run/lost.rs"]
mod lost;
#[path = "triage_run/memory.rs"]
mod memory;
#[cfg(unix)]
#[path = "common/moved.rs"]
mod moved;
#[path = "triage_run/nonempty.rs"]
mod nonempty;
// A test's own processes, told apart from a pid reused by another.
#[cfg(target_os = "linux")]
#[path = "../../../test-support/ours.rs"]
mod ours;
#[cfg(target_os = "linux")]
#[path = "../../../test-support/pipes.rs"]
mod pipes;
#[cfg(unix)]
#[path = "triage_run/preflight.rs"]
mod preflight;
#[path = "triage_run/rerun.rs"]
mod rerun;
#[cfg(target_os = "linux")]
#[path = "../../../test-support/sigint.rs"]
mod sigint;
#[cfg(unix)]
#[path = "triage_run/stopped.rs"]
mod stopped;
#[path = "../../../test-support/stream.rs"]
mod stream;
#[cfg(target_os = "linux")]
#[path = "triage_run/unread.rs"]
mod unread;

use crate::stream::no_event;
use fixture::{Bench, read};
use serde_json::json;

#[test]
fn native_triage_keeps_its_event_and_record_shape_without_review_statistics() {
    let b = Bench::new();
    let out = b.start("codex", "ok");
    b.expect(&out, 0);
    let event = b.made(&out);
    assert_eq!(event["type"], "triage_result");
    assert_eq!(event["plan_file"], json!(b.path("run/plan.json")));
    assert_eq!(event["summary"], "SUM");
    assert!(event.get("verdict").is_none());
    assert!(event.get("report").is_none());
    assert!(String::from_utf8_lossy(&out.stdout).contains("The plan is "));
    assert!(!String::from_utf8_lossy(&out.stdout).contains("## Verdict"));
    let rec = read(&b.path("run/record.json"));
    assert_eq!(rec["runtime"], "codex");
    assert_eq!(rec["name"], "triage-findings");
    assert_eq!(rec["triage"]["gathered"], 0);
    assert_eq!(
        rec.as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>(),
        [
            "schemaVersion",
            "craftVersion",
            "runtime",
            "kind",
            "name",
            "verdict",
            "findings",
            "nested",
            "via",
            "sources",
            "notRun",
            "triage",
            "memory"
        ]
        .map(str::to_owned)
        .into_iter()
        .collect()
    );
}

#[test]
fn report_finishes_in_the_requested_repo_and_repeat_resume_keeps_one_record() {
    let b = Bench::new();
    b.expect(&b.start("codex", "ok"), 0);
    let before = std::fs::read(b.path("run/record.json")).unwrap();
    for _ in 0..2 {
        b.expect(&b.resume("pi", "ok"), 0);
        assert_eq!(std::fs::read(b.path("run/record.json")).unwrap(), before);
        assert_eq!(b.index().len(), 1);
    }
    let calls = b.calls();
    assert_eq!(calls.len(), 2, "a filed resume runs no agent: {calls:?}");
    assert!(calls.iter().all(|c| c["cwd"] == json!(b.path("repo"))));
    assert!(
        calls
            .iter()
            .all(|c| c["args"].as_array().unwrap().contains(&json!("read-only")))
    );
}

#[test]
fn usage_limit_stops_then_resumes_without_changing_the_recorded_host() {
    let b = Bench::new();
    let stopped = b.start("codex", "limit");
    b.expect(&stopped, 1);
    assert!(String::from_utf8_lossy(&stopped.stdout).contains("usage limit"));
    assert!(!b.path("run/plan.json").exists());
    // The stop's INCOMPLETE record alone (realm @nick/craft, node #946).
    assert_eq!(b.index().len(), 1);
    let out = b.resume("pi", "ok");
    b.expect(&out, 0);
    assert_eq!(read(&b.path("run/record.json"))["runtime"], "codex");
    assert_eq!(b.index().len(), 2);
    assert!(b.calls().iter().all(|c| c["cwd"] == json!(b.path("repo"))));
}

/// A task whose host reported a provider's error fails naming it, not only the missing answer
/// (realm @nick/craft, node #639).
#[test]
fn a_provider_error_the_host_reported_is_named_in_the_task_s_failure() {
    let b = Bench::new();
    let out = b.start("codex", "provider-error");
    b.expect(&out, 1);
    let state = read(&b.path("run/state.json"));
    let said = "no answer came back; its host reported: ERROR: We’re currently experiencing high demand, which may cause temporary errors.";
    let tasks = state["tasks"].as_array().unwrap();
    assert!(tasks.iter().any(|t| t["error"] == json!(said)), "{state}");
}

#[test]
fn absent_or_malformed_answers_and_a_failed_plan_never_succeed() {
    for mode in ["missing", "malformed", "plan-fails"] {
        let b = Bench::new();
        let out = b.start("codex", mode);
        b.expect(&out, 1);
        let plan = read(&b.path("run/plan.json"));
        if mode == "plan-fails" {
            assert!(plan.as_str().unwrap().contains("Triage failed"));
        } else {
            assert!(!plan["notRun"].as_array().unwrap().is_empty());
        }
        assert_eq!(b.index().len(), 1, "no fallback review record");
        assert_eq!(
            read(&b.path("run/record.json"))["runtime"],
            "codex",
            "{mode}"
        );
    }
}

#[test]
fn new_sources_on_resume_are_refused_before_even_host_preflight() {
    for flag in [
        "--report",
        "--pr",
        "--base",
        "--pr-base",
        "--prior-ledger",
        "--prior-decisions",
    ] {
        let b = Bench::new();
        let out = b
            .command("opencode", "ok")
            .arg("--run")
            .arg(b.path("absent-run"))
            .args([flag, "new"])
            .output()
            .unwrap();
        b.expect(&out, 2);
        // The parser refuses before the run, so before the stream: its text on stderr and nothing
        // on stdout — the one refusal that does not end the stream's way (realm @nick/craft,
        // node #756).
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            out.stdout.is_empty(),
            "{flag}: an answer on stdout: {}",
            String::from_utf8_lossy(&out.stdout)
        );
        assert!(
            stderr.starts_with(&format!(
                "error: the argument '--run <RUN>' cannot be used with '{flag}"
            )),
            "{flag}: {stderr}"
        );
        no_event("stderr", &stderr);
        assert!(b.calls().is_empty(), "{flag} must precede preflight");
    }
}

#[test]
fn completed_unfiled_resume_retries_filing_without_rewriting_the_record() {
    let b = Bench::new();
    std::fs::create_dir_all(b.path("home/.craft")).unwrap();
    std::fs::write(b.path("home/.craft/runs"), "blocked").unwrap();
    let out = b.start("codex", "ok");
    b.expect(&out, 0);
    assert_eq!(read(&b.path("run/filing.json"))["record"], "failed");
    let before = std::fs::read(b.path("run/record.json")).unwrap();
    std::fs::remove_file(b.path("home/.craft/runs")).unwrap();
    for _ in 0..2 {
        b.expect(&b.resume("codex", "ok"), 0);
        assert_eq!(std::fs::read(b.path("run/record.json")).unwrap(), before);
        assert_eq!(b.index().len(), 1);
    }
    assert_eq!(b.calls().len(), 2);
}

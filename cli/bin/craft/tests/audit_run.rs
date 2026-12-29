//! Native `craft audit run` through the real binary and controlled, read-only host CLIs over a
//! scratch repository and an isolated run store (realm @nick/craft, nodes #588, #592).
#[path = "audit_run/boundaries.rs"]
mod boundaries;
#[cfg(unix)]
#[path = "audit_run/busy.rs"]
mod busy;
mod common;
#[path = "audit_run/declined.rs"]
mod declined;
#[path = "audit_run/degraded.rs"]
mod degraded;
#[path = "audit_run/delegate.rs"]
mod delegate;
#[cfg(unix)]
#[path = "audit_run/dimensions.rs"]
mod dimensions;
#[cfg(unix)]
#[path = "audit_run/direct.rs"]
mod direct;
#[path = "audit_run/events.rs"]
mod events;
#[cfg(unix)]
#[path = "common/fetched.rs"]
mod fetched;
#[path = "audit_run/fixture.rs"]
mod fixture;
#[path = "audit_run/gate.rs"]
mod gate;
#[cfg(target_os = "linux")]
#[path = "audit_run/gate_stop.rs"]
mod gate_stop;
#[path = "audit_run/host.rs"]
mod host;
#[cfg(target_os = "linux")]
#[path = "audit_run/interrupt.rs"]
mod interrupt;
#[cfg(target_os = "linux")]
#[path = "audit_run/interrupt_agy.rs"]
mod interrupt_agy;
#[path = "../../../test-support/last_event.rs"]
mod last_event;
#[cfg(target_os = "linux")]
#[path = "audit_run/late.rs"]
mod late;
#[cfg(target_os = "linux")]
#[path = "../../../test-support/late_reader.rs"]
mod late_reader;
#[path = "../../../test-support/lines_within.rs"]
mod lines_within;
#[cfg(unix)]
#[path = "audit_run/listing.rs"]
mod listing;
#[cfg(unix)]
#[path = "audit_run/lost.rs"]
mod lost;
#[path = "audit_run/memory.rs"]
mod memory;
#[cfg(unix)]
#[path = "common/moved.rs"]
mod moved;
#[cfg(target_os = "linux")]
#[path = "../../../test-support/ours.rs"]
mod ours;
#[path = "audit_run/output.rs"]
mod output;
#[path = "audit_run/passes.rs"]
mod passes;
#[cfg(target_os = "linux")]
#[path = "../../../test-support/pipes.rs"]
mod pipes;
#[path = "audit_run/preflight.rs"]
mod preflight;
#[path = "audit_run/rerun.rs"]
mod rerun;
#[path = "audit_run/stdin.rs"]
mod stdin;
#[cfg(unix)]
#[path = "audit_run/stopped.rs"]
mod stopped;
#[path = "../../../test-support/stream.rs"]
mod stream;
#[cfg(target_os = "linux")]
#[path = "audit_run/unread.rs"]
mod unread;

use fixture::{Bench, read, result, stdout};
use serde_json::json;

#[test]
fn a_whole_pass_exits_0_with_its_event_report_and_the_native_host_as_runtime() {
    let b = Bench::new();
    let out = b.start("codex", "ok");
    b.expect(&out, 0);
    let event = result(&out);
    assert_eq!(event["verdict"], "Approve");
    assert_eq!(event["report"], json!(b.path("run/report.md")));
    assert_eq!(event["run"], json!(b.path("run")));
    assert_eq!(event["exit_code"], 0);
    assert!(event["unread"].is_null() && event["unjudged"].is_null());
    assert!(stdout(&out).contains("The audit is complete. Its verdict: Approve."));
    let rec = read(&b.path("run/record.json"));
    assert_eq!(
        (rec["name"].clone(), rec["runtime"].clone()),
        (json!("audit"), json!("codex"))
    );
    assert_eq!(b.index().len(), 1);
    let calls = b.calls();
    assert!(!calls.is_empty());
    let repo = b.path("repo").canonicalize().unwrap();
    for c in &calls {
        assert_eq!(c["cwd"], json!(repo), "{c}");
        assert!(
            c["args"].as_array().unwrap().contains(&json!("read-only")),
            "{c}"
        );
    }
}

#[test]
fn a_finding_is_verified_and_the_pass_ends_with_the_verdict_its_confirmation_gives() {
    let b = Bench::new();
    let out = b.start("pi", "medium");
    b.expect(&out, 0);
    assert_eq!(result(&out)["verdict"], "Block");
    assert!(b.calls().iter().any(|c| c["kind"] == "verify"));
    assert_eq!(read(&b.path("run/record.json"))["runtime"], "pi");
}

#[test]
fn an_unjudged_finding_is_incomplete_until_a_resume_judges_it_and_files_a_record_per_pass() {
    let b = Bench::new();
    let out = b.start("codex", "unjudged");
    b.expect(&out, 1);
    let event = result(&out);
    assert_eq!(event["unjudged"], 1, "{event}");
    assert_eq!(event["exit_code"], 1);
    let said = stdout(&out);
    assert!(said.contains("The audit is INCOMPLETE."), "{said}");
    assert!(
        said.contains(&format!("To read what it left: {}.", b.hint("codex"))),
        "{said}"
    );
    assert_eq!(
        b.index().len(),
        1,
        "the incomplete pass files its own record"
    );
    let out = b.resume("codex", "medium");
    b.expect(&out, 0);
    assert_eq!(result(&out)["verdict"], "Block");
    assert_eq!(read(&b.path("run/record.json"))["audit"]["pass"], 2);
    assert_eq!(b.index().len(), 2);
}

#[test]
fn a_budget_cut_pass_is_incomplete_until_resumes_read_every_file() {
    let b = Bench::new();
    let out = b.start_with("codex", "ok", &["--lens-agents", "1"]);
    b.expect(&out, 1);
    let event = result(&out);
    assert_eq!(event["unread"]["count"], 1, "{event}");
    let unread = event["unread"]["file"].as_str().unwrap();
    assert_eq!(std::fs::read_to_string(unread).unwrap(), "tool.py\n");
    assert!(stdout(&out).contains(&format!("1 file(s) were left unread, listed in {unread}.")));
    for pass in 2.. {
        assert!(pass < 20, "the resumes never read every file");
        let out = b.resume("codex", "ok");
        if out.status.code() == Some(0) {
            assert_eq!(result(&out)["verdict"], "Approve");
            break;
        }
        b.expect(&out, 1);
    }
    // The budget buys lens agents alone: the dimensions run outside it, once, in the first pass.
    let calls = b.calls();
    assert!(
        calls
            .iter()
            .all(|c| c["kind"] == "lens" || c["kind"] == "dimension" || c["kind"] == "recall")
    );
    let dimensions = calls.iter().filter(|c| c["kind"] == "dimension").count();
    assert_eq!(dimensions, 4, "each language-independent dimension once");
    assert_eq!(
        calls.iter().filter(|c| c["kind"] == "recall").count(),
        1,
        "one recall across all passes"
    );
}

#[test]
fn the_usage_limit_stops_then_a_resume_on_another_host_keeps_the_recorded_runtime() {
    let b = Bench::new();
    let stopped = b.start("codex", "limit");
    b.expect(&stopped, 1);
    let said = stdout(&stopped);
    assert!(
        said.contains("Audit stopped: stopped: usage limit reached"),
        "{said}"
    );
    assert!(
        said.contains(&format!("To resume it: {}.", b.hint("codex"))),
        "{said}"
    );
    let event = result(&stopped);
    assert!(
        event["stopped"].is_object() && event["verdict"].is_null(),
        "{event}"
    );
    assert!(!b.path("run/report.md").exists());
    // The stop's INCOMPLETE record alone (realm @nick/craft, node #946).
    assert_eq!(b.index().len(), 1);
    let out = b.resume("pi", "ok");
    b.expect(&out, 0);
    assert_eq!(read(&b.path("run/record.json"))["runtime"], "codex");
    assert_eq!(b.index().len(), 2);
}

#[test]
fn agy_reaches_verification_but_never_approves_a_soft_denial() {
    let b = Bench::new();
    let out = b.start("agy", "medium");
    b.expect(&out, 0);
    assert_eq!(result(&out)["verdict"], "Block");
    assert!(b.calls().iter().any(|c| c["kind"] == "verify"));
    assert_eq!(read(&b.path("run/record.json"))["runtime"], "agy");
    let b = Bench::new();
    let out = b.start("agy", "denied");
    b.expect(&out, 1);
    let said = stdout(&out);
    assert!(
        said.contains("INCOMPLETE") && said.contains("requires approval"),
        "{said}"
    );
    let ledger = std::fs::read_to_string(b.path("run/tasks.jsonl")).unwrap();
    let entries = ledger
        .lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap());
    let mut attempts = entries.filter(|e| e["type"] == "attempt").peekable();
    assert!(attempts.peek().is_some());
    for entry in attempts {
        assert_eq!(entry["backend"], "agy");
        assert_eq!(entry["got"], "unanswered");
        assert_eq!(entry["tokens"]["total"], 185);
        assert!(entry["costUsd"].is_null());
    }
}

#[test]
fn agy_stops_on_the_limit_and_can_resume() {
    let b = Bench::new();
    let stopped = b.start("agy", "limit");
    b.expect(&stopped, 1);
    assert!(
        stdout(&stopped).contains(&b.hint("agy")),
        "{}",
        stdout(&stopped)
    );
    b.expect(&b.resume("agy", "ok"), 0);
}

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use serde_json::{Value, json};

use super::fixture::{Bench, read};

/// `craft audit run --delegate` on opencode over the bench, a new run: each task comes back on the
/// stream for the test to answer on stdin, and no host runs.
pub fn delegated(b: &Bench, mode: &str) -> Command {
    let mut c = b.new_run("opencode", mode);
    c.args(["--delegate", "--agents", "review-task"]);
    c
}

#[test]
fn delegated_tasks_use_the_same_answer_loop_and_never_spawn_the_host() {
    delegated_memory(false);
}

#[test]
fn delegated_memory_keeps_the_callers_unavailable_store_visible() {
    delegated_memory(true);
}

#[expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "test fixture assertions fail the owning test"
)]
fn delegated_memory(degraded: bool) {
    let b = Bench::new();
    std::fs::write(
        b.path("prior.json"),
        r#"[{"kind":"decision","title":"known","scope":"tool.py","body":"accepted"}]"#,
    )
    .unwrap();
    let mut command = delegated(&b, "ok");
    command
        .arg("--no-recall")
        .arg("--prior-decisions")
        .arg(b.path("prior.json"));
    if degraded {
        command.arg("--recall-degraded=store unavailable");
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let events = BufReader::new(child.stderr.take().unwrap());
    let (mut tasks, mut result) = (0, Value::Null);
    let repo = b.path("repo").canonicalize().unwrap();
    for line in events.lines() {
        let event: Value = serde_json::from_str(&line.unwrap()).unwrap();
        assert!(
            result.is_null(),
            "the result is the last event: after it came {event}"
        );
        if event["type"] == "audit_result" {
            result = event.clone();
        }
        if event["type"] != "task" {
            continue;
        }
        assert_eq!(event["cwd"], json!(repo));
        assert!(!event["id"].as_str().unwrap().contains("recall"));
        let mut answer = answer(&event);
        let state = read(&b.path("run/state.json"));
        let task = state["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == event["id"])
            .unwrap();
        if let Some(paths) = task["rubricFiles"].as_array() {
            for path in paths {
                std::fs::read_to_string(path.as_str().unwrap()).unwrap();
            }
            answer["rubricRead"] = task["rubricFiles"].clone();
        }
        writeln!(
            input,
            "{}",
            json!({"key":event["key"],"text":format!("```craft-answer\n{answer}\n```")})
        )
        .unwrap();
        input.flush().unwrap();
        tasks += 1;
    }
    drop(input);
    let out = child.wait_with_output().unwrap();
    b.expect(&out, 0);
    assert!(tasks > 0);
    assert_eq!(result["exit_code"], 0);
    assert_eq!(result["verdict"], "Approve");
    assert!(b.calls().is_empty());
    check_memory(&b, degraded);
}

#[expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "test fixture assertions fail the owning test"
)]
fn check_memory(b: &Bench, degraded: bool) {
    let record = read(&b.path("run/record.json"));
    assert_eq!(record["runtime"], "opencode");
    assert_eq!(record["memory"]["passed"], 1);
    let report = std::fs::read_to_string(b.path("run/report.md")).unwrap();
    assert_eq!(report.contains("store unavailable"), degraded);
    assert_eq!(
        record["memoryDegraded"]
            .as_array()
            .is_some_and(|a| !a.is_empty()),
        degraded
    );
}

#[expect(clippy::unwrap_used, reason = "the event fixture must name its task")]
fn answer(event: &Value) -> Value {
    // A dimension names what it read and ran; a lens's schema holds no such field.
    if event["id"].as_str().unwrap().starts_with("dimension-") {
        json!({"lens": "l", "findings": [], "evidence": "Evidence: read the tree"})
    } else {
        json!({"lens": "l", "findings": []})
    }
}

/// A delegating OpenCode that lists `memory-recall` has a repository's pinned MCP store recalled
/// on it: the recall's task comes back naming that agent, every other task `review-task` (realm
/// @nick/craft, node #923).
#[test]
fn a_delegated_run_listing_memory_recall_recalls_a_pinned_store_on_it() {
    let b = Bench::new();
    std::fs::write(
        b.path("repo/AGENTS.md"),
        "craft-memory: mcp iskron @nick/craft\n",
    )
    .unwrap();
    let mut child = b
        .new_run("opencode", "ok")
        .args(["--delegate", "--agents", "review-task,memory-recall"])
        .args(["--no-gate", "--no-dimensions"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let events = BufReader::new(child.stderr.take().unwrap());
    let mut recall = None;
    for line in events.lines() {
        let event: Value = serde_json::from_str(&line.unwrap()).unwrap();
        if event["type"] != "task" {
            continue;
        }
        if event["id"].as_str().unwrap().contains("recall") {
            recall = Some(event);
            break;
        }
        assert_eq!(event["agent"], "review-task", "{event}");
        let answer = answer(&event);
        writeln!(
            input,
            "{}",
            json!({"key":event["key"],"text":format!("```craft-answer\n{answer}\n```")})
        )
        .unwrap();
        input.flush().unwrap();
    }
    drop(input);
    let _killed = child.kill();
    let out = child.wait_with_output().unwrap();
    let recall = recall.unwrap_or_else(|| {
        panic!(
            "no recall task came back: {}",
            String::from_utf8_lossy(&out.stdout)
        )
    });
    assert_eq!(recall["agent"], "memory-recall", "{recall}");
}

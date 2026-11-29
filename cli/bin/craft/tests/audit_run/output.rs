#![expect(
    clippy::unwrap_used,
    reason = "fixture failures must fail the owning test"
)]
//! What a run left to read: a JSON file, the last event, stdout.
use std::path::Path;
use std::process::Output;

use serde_json::Value;

pub fn read(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The audit's result: the last event on stderr, itself a whole JSON line and with every line
/// before it one too — the result is the stream's last event (realm @nick/craft, node #690).
pub fn result(out: &Output) -> Value {
    let stderr = String::from_utf8_lossy(&out.stderr);
    let mut lines = stderr.lines();
    let found = loop {
        let Some(line) = lines.next() else {
            break None;
        };
        let event: Value = serde_json::from_str(line).unwrap();
        if event.get("type").and_then(Value::as_str) == Some("audit_result") {
            let rest: Vec<&str> = lines.collect();
            assert!(
                rest.is_empty(),
                "the result is the last event: after it came {rest:?}"
            );
            break Some(event);
        }
    };
    found.unwrap()
}

/// Fails on the first line of `text` that parses as an event: the stream's lines are stderr's, so
/// a run's stdout is the answer's alone (realm @nick/craft, node #690).
pub fn no_event(what: &str, text: &str) {
    let event = text.lines().find(|line| {
        serde_json::from_str::<Value>(line)
            .is_ok_and(|event| event.get("type").is_some_and(|kind| !kind.is_null()))
    });
    assert!(event.is_none(), "an event on {what}: {event:?}");
}

pub fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

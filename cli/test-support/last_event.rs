//! A run's last event on its stderr (realm @nick/craft, node #690): the result, itself a whole JSON
//! line and with every line before it one too — a line of a journal or a stray event would end the
//! stream early. One file for the triage's and the audit's tests, each including it by `#[path]`.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "the test's helpers fail the test loudly, like the tests they serve"
)]

use std::process::Output;

use serde_json::Value;

/// The event of `kind` on `out`'s stderr, which must be the stream's last.
pub fn last_event(out: &Output, kind: &str) -> Value {
    let stderr = String::from_utf8_lossy(&out.stderr);
    let mut lines = stderr.lines();
    let found = loop {
        let Some(line) = lines.next() else {
            break None;
        };
        let event: Value = serde_json::from_str(line).unwrap();
        if event.get("type").and_then(Value::as_str) == Some(kind) {
            let rest: Vec<&str> = lines.collect();
            assert!(
                rest.is_empty(),
                "the result is the last event: after it came {rest:?}"
            );
            break Some(event);
        }
    };
    found.unwrap_or_else(|| panic!("no {kind} event on stderr:\n{stderr}"))
}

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

/// The last event: `audit_result`.
pub fn result(out: &Output) -> Value {
    String::from_utf8_lossy(&out.stderr)
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .rfind(|v| v["type"] == "audit_result")
        .unwrap()
}

pub fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

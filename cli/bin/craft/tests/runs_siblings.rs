//! `craft runs round-pairs` pairs sibling runs — two rounds of one branch on the same head chained
//! from the same prior round — and compares their own findings by ledger identity (realm
//! @nick/craft, node #89), in its NDJSON and its text.
#![expect(
    clippy::unwrap_used,
    reason = "the fixture fails the test loudly, like the tests it serves"
)]

use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

fn round(n: u64, ts: &str, run: &str, prior: Option<&str>, ledger: &Value) -> Value {
    json!({"schemaVersion": 1, "kind": "workflow", "name": "review", "driver": "cli", "runtime": "opencode",
        "craftVersion": "1.0.0", "project": "/p", "branch": "feat/x", "head": if prior.is_some() { "bbb" } else { "aaa" },
        "round": n, "ts": ts, "verdict": "Warning", "cliRun": run, "base": "main",
        "reReview": {"chained": prior.is_some(), "priorRun": prior, "priorRound": prior.map(|_| 1)},
        "findings": {"total": 1}, "ledger": ledger})
}

fn row(file: &str, rule: &str) -> Value {
    json!({"fp": file, "file": file, "ruleId": rule, "title": "t", "disposition": "open", "line": 1})
}

/// `r` with a usable cost of 1000 tokens, counted per message.
fn priced(mut r: Value) -> Value {
    let cost = json!({"total": 1000, "rule": "per-message", "source": "/runs/b"});
    r.as_object_mut().unwrap().insert("cost".into(), cost);
    r
}

fn store() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let records = [
        round(
            1,
            "2026-10-01T00-00-00Z",
            "/runs/a",
            None,
            &json!([row("p.rs", "R0")]),
        ),
        priced(round(
            2,
            "2026-10-02T00-00-00Z",
            "/runs/b",
            Some("/runs/a"),
            &json!([row("p.rs", "R0"), row("a.rs", "R1"), row("b.rs", "R2")]),
        )),
        round(
            2,
            "2026-10-03T00-00-00Z",
            "/runs/c",
            Some("/runs/a"),
            &json!([row("p.rs", "R0"), row("a.rs", "R1")]),
        ),
    ];
    for (i, r) in records.iter().enumerate() {
        std::fs::write(d.path().join(format!("{i}.json")), r.to_string()).unwrap();
    }
    d
}

fn run(store: &Path, json: bool) -> String {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_craft"));
    cmd.args(["runs", "round-pairs", "--store"]).arg(store);
    if json {
        cmd.arg("--json");
    }
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn sibling_runs_are_paired_and_compared_on_their_own_findings() {
    let d = store();
    let lines: Vec<Value> = run(d.path(), true)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let sib: Vec<&Value> = lines
        .iter()
        .filter(|l| l["section"] == "siblingPair")
        .collect();
    assert_eq!(sib.len(), 1, "{lines:?}");
    let s = sib[0];
    assert_eq!(
        (
            &s["head"],
            &s["both"],
            &s["onlyFirst"],
            &s["onlySecond"],
            &s["carried"]
        ),
        (
            &json!("bbb"),
            &json!(1),
            &json!(1),
            &json!(0),
            &json!([1, 1])
        ),
        "{s}"
    );
    assert_eq!(
        (&s["fromCost"], &s["toCost"]),
        (&json!(1000), &Value::Null),
        "{s}"
    );
    let text = run(d.path(), false);
    assert!(
        text.contains("feat/x (/p) siblings on bbb from round 1: findings in both 1, only the first 1, only the second 0"),
        "{text}"
    );
    assert!(text.contains("cost 1000 → unknown"), "{text}");
}

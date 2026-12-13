//! `craft runs retro` prices a run whose record carries no cost from the task ledger of the run
//! directory it names: the tokens its host said, the dollars it said, and each run's price with
//! where it came from (realm @nick/craft, nodes #923, #892).
#![expect(
    clippy::unwrap_used,
    reason = "the fixture fails the test loudly, like the tests it serves"
)]

use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

#[path = "retro_ledger/mixed.rs"]
mod mixed;

fn attempt(tokens: Option<[u64; 4]>, usd: Option<f64>) -> Value {
    let tokens = tokens.map(|[r, w, i, o]| {
        json!({"input": i, "output": o, "cacheRead": r, "cacheWrite": w, "total": r + w + i + o})
    });
    json!({"type": "attempt", "id": "t", "label": "t", "backend": "opencode", "tier": "opus",
        "tokens": tokens, "costUsd": usd, "got": "answered"})
}

/// A store with one triage record naming the run directory `run`, whose ledger holds `lines`.
fn laid(run: &str, lines: &[Value]) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let store = d.path().join("runs");
    let dir = store.join("cli").join(run);
    std::fs::create_dir_all(&dir).unwrap();
    let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
    std::fs::write(dir.join("tasks.jsonl"), text).unwrap();
    let record = json!({"schemaVersion": 1, "ts": "2026-12-11T10-00-00Z", "kind": "workflow",
        "name": "triage-findings", "craftVersion": "1.0.0", "project": "/p", "runtime": "opencode",
        "cliRun": dir.display().to_string()});
    std::fs::write(
        store.join("2026-12-11T10-00-00Z-workflow-triage-findings.json"),
        record.to_string(),
    )
    .unwrap();
    d
}

fn retro(d: &Path, json: bool) -> String {
    let mut c = Command::new(env!("CARGO_BIN_EXE_craft"));
    c.args(["runs", "retro", "--store"]).arg(d.join("runs"));
    if json {
        c.arg("--json");
    }
    let out = c.output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

fn section<'v>(lines: &'v [Value], name: &str) -> Vec<&'v Value> {
    lines.iter().filter(|l| l["section"] == name).collect()
}

fn lines(text: &str) -> Vec<Value> {
    text.lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

#[test]
fn a_run_with_no_cost_of_its_own_is_priced_from_its_ledger_with_its_hosts_dollars() {
    let d = laid(
        "1-1",
        &[
            attempt(Some([40, 10, 30, 20]), Some(0.25)),
            attempt(Some([4, 1, 3, 2]), Some(0.5)),
        ],
    );
    let all = lines(&retro(d.path(), true));
    let kind = section(&all, "kind");
    assert_eq!(kind.len(), 1, "{all:?}");
    let k = kind[0];
    assert_eq!(
        (
            &k["priced"],
            &k["ledger"],
            &k["cost"],
            &k["dollars"],
            &k["usd"]
        ),
        (&json!(1), &json!(1), &json!(110), &json!(1), &json!(0.75)),
        "{k}"
    );
    let price = section(&all, "price");
    assert_eq!(price.len(), 1, "{all:?}");
    assert_eq!(price[0]["by"], "ledger");
    assert_eq!(price[0]["usd"], json!(0.75));
    assert_eq!(
        price[0]["tokens"],
        json!({"cacheRead": 44, "cacheWrite": 11, "input": 33, "output": 22, "total": 110})
    );
    let text = retro(d.path(), false);
    assert!(
        text.contains("tokens are not turned into dollars"),
        "{text}"
    );
    assert!(text.contains("every ledgered process"), "{text}");
}

#[test]
fn a_run_whose_ledger_holds_an_unknown_spend_stays_unpriced() {
    let d = laid(
        "1-2",
        &[
            attempt(Some([40, 10, 30, 20]), Some(0.25)),
            attempt(None, None),
        ],
    );
    let all = lines(&retro(d.path(), true));
    let k = section(&all, "kind")[0];
    assert_eq!(
        (&k["priced"], &k["ledger"], &k["unpriced"]),
        (&json!(0), &json!(0), &json!({"partial": 1})),
        "{k}"
    );
    let price = section(&all, "price")[0];
    assert_eq!(
        (&price["by"], &price["why"], &price["tokens"], &price["usd"]),
        (&Value::Null, &json!("partial"), &Value::Null, &Value::Null)
    );
}

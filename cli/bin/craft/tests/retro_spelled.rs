//! `craft runs retro` reads a record's run directory (`cliRun`) lexically normalized: `<dir>`,
//! `<dir>/` and `<dir>/./` are one directory, whose ledger is priced once and whose stopped part
//! folds into its finished record however each record spelled it (realm @nick/craft, node #984).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the fixture fails the test loudly, like the tests it serves"
)]

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

/// The lines `craft runs retro --json` prints over the store in `d`.
fn retro(d: &Path) -> Vec<Value> {
    let out = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(["runs", "retro", "--json", "--store"])
        .arg(d)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

#[test]
fn one_directory_spelled_three_ways_is_priced_once_and_its_stopped_part_folds() {
    let d = tempfile::tempdir().unwrap();
    let store = d.path();
    let dir = store.join("cli").join("1-1");
    std::fs::create_dir_all(&dir).unwrap();
    let attempt = json!({"type": "attempt", "id": "t", "label": "t", "backend": "opencode",
        "tier": "opus", "got": "answered", "costUsd": 0.5,
        "tokens": {"input": 30, "output": 20, "cacheRead": 40, "cacheWrite": 10, "total": 100}});
    std::fs::write(dir.join("tasks.jsonl"), format!("{attempt}\n")).unwrap();
    let cli = store.join("cli").display().to_string();
    let review = |ts: &str, verdict: &str, run: String| {
        json!({"schemaVersion": 1, "kind": "workflow", "name": "review", "driver": "cli",
            "runtime": "opencode", "craftVersion": "1.0.0", "project": "/p", "branch": "b",
            "ts": ts, "verdict": verdict, "cost": null, "cliRun": run})
    };
    let triage = json!({"schemaVersion": 1, "kind": "workflow", "name": "triage-findings",
        "runtime": "opencode", "craftVersion": "1.0.0", "project": "/p",
        "ts": "2026-12-09T10-00-00Z", "verdict": "", "cost": null, "cliRun": format!("{cli}/1-1")});
    for (name, r) in [
        ("a.json", triage),
        (
            "b.json",
            review("2026-12-10T10-00-00Z", "INCOMPLETE", format!("{cli}/1-1/")),
        ),
        (
            "c.json",
            review("2026-12-11T10-00-00Z", "Warning", format!("{cli}/./1-1")),
        ),
    ] {
        std::fs::write(store.join(name), r.to_string()).unwrap();
    }
    let lines = retro(store);
    let priced: BTreeMap<&str, &str> = lines
        .iter()
        .filter(|l| l["section"] == "price")
        .map(|l| (l["run"].as_str().unwrap(), l["by"].as_str().unwrap_or("-")))
        .collect();
    assert_eq!(
        priced,
        BTreeMap::from([("a.json", "-"), ("c.json", "ledger")]),
        "{lines:?}"
    );
    let summary = lines.iter().find(|l| l["section"] == "summary").unwrap();
    assert_eq!(
        (&summary["runs"], &summary["folded"]),
        (&json!(2), &json!(1)),
        "{summary}"
    );
}

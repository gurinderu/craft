//! `craft runs tasks` as a user runs it: the store's records lead to each run's task ledger, a run
//! from before the ledger gives no row, a ledger line that does not read is counted on stderr, and
//! an unreported spend is `null`, never 0.
#![expect(
    clippy::unwrap_used,
    reason = "the fixture fails the test loudly, like the tests it serves"
)]

use std::path::Path;
use std::process::{Command, Output};

use serde_json::{Value, json};

fn record(store: &Path, ts: &str, cli_run: &Path) {
    let r = json!({"schemaVersion": 1, "ts": ts, "kind": "workflow", "name": "review",
        "project": "/w/p", "runtime": "codex", "verdict": "Approve",
        "cliRun": cli_run.display().to_string()});
    std::fs::write(
        store.join(format!("{ts}-workflow-review.json")),
        r.to_string(),
    )
    .unwrap();
}

fn craft(store: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_craft"))
        .arg("runs")
        .arg("tasks")
        .args(args)
        .arg("--store")
        .arg(store)
        .output()
        .unwrap()
}

#[test]
fn the_tasks_of_the_stores_runs_print_one_row_each_and_unknown_stays_null() {
    let store = tempfile::tempdir().unwrap();
    let new = store.path().join("cli/new");
    let old = store.path().join("cli/old");
    std::fs::create_dir_all(&new).unwrap();
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(
        new.join("tasks.jsonl"),
        concat!(
            r#"{"type":"attempt","id":"lens-rust-errors-r1","label":"l","backend":"codex","tier":"opus","got":"answered"}"#,
            "\n",
            r#"{"type":"settled","id":"lens-rust-errors-r1","label":"l","task":{"kind":"lens","profile":"rust","lens":"errors","round":1},"tier":"opus","outcome":"answered","retries":0,"promptBytes":3,"size":{"files":1,"lines":9}}"#,
            "\n",
            "not a line\n"
        ),
    )
    .unwrap();
    record(store.path(), "2026-12-01T00-00-00Z", &old);
    record(store.path(), "2026-12-02T00-00-00Z", &new);

    let out = craft(store.path(), &["--json"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let rows: Vec<Value> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0]["lens"], "rust:errors");
    assert_eq!(
        (&rows[0]["tokens"], &rows[0]["lines"]),
        (&Value::Null, &json!(9))
    );
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("1 line(s) of its task ledger do not read"),
        "{err}"
    );

    let fits = craft(store.path(), &["--by-lens"]);
    assert!(fits.status.success());
    let table = String::from_utf8_lossy(&fits.stdout);
    assert!(
        table.contains("rust:errors") && table.contains("codex"),
        "{table}"
    );
}

//! A store of runs priced several ways at once, so each of the kinds table's cells and each
//! run's `price` line is told apart from its neighbours (realm @nick/craft, nodes #923, #892).

use serde_json::{Value, json};

use super::{attempt, lines, retro, section};

/// A triage record at `ts` carrying `cost`, naming the run directory `run` when given, whose
/// ledger then holds `ledger`.
struct Run<'a> {
    ts: &'a str,
    cost: Value,
    ledger: Option<(&'a str, Vec<Value>)>,
}

fn store(runs: &[Run<'_>]) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let store = d.path().join("runs");
    std::fs::create_dir_all(&store).unwrap();
    for r in runs {
        let mut record = json!({"schemaVersion": 1, "ts": r.ts, "kind": "workflow",
            "name": "triage-findings", "craftVersion": "1.0.0", "project": "/p",
            "runtime": "opencode", "cost": r.cost});
        if let Some((run, ledger)) = &r.ledger {
            let dir = store.join("cli").join(run);
            std::fs::create_dir_all(&dir).unwrap();
            let text: String = ledger.iter().map(|l| format!("{l}\n")).collect();
            std::fs::write(dir.join("tasks.jsonl"), text).unwrap();
            let cli_run = json!(dir.display().to_string());
            record
                .as_object_mut()
                .unwrap()
                .insert("cliRun".into(), cli_run);
        }
        let file = format!("{}-workflow-triage-findings.json", r.ts);
        std::fs::write(store.join(file), record.to_string()).unwrap();
    }
    d
}

fn ledgered<'a>(ts: &'a str, run: &'a str, ledger: Vec<Value>) -> Run<'a> {
    Run {
        ts,
        cost: Value::Null,
        ledger: Some((run, ledger)),
    }
}

fn recorded(ts: &str, cost: Value) -> Run<'_> {
    Run {
        ts,
        cost,
        ledger: None,
    }
}

fn settled(id: &str) -> Value {
    json!({"type": "settled", "id": id, "label": id, "task": {"kind": "lens"}, "tier": "opus",
        "outcome": "answered", "retries": 0, "promptBytes": 1})
}

/// Five runs: two ledgered with their host's dollars, one ledgered without, one priced by its
/// record and one with no cost at all — so RUNS, PRICED, LEDGER, HOST-$, COST/RUN and $/RUN each
/// hold a different number.
fn five() -> tempfile::TempDir {
    store(&[
        ledgered(
            "2026-12-11T10-00-00Z",
            "1-1",
            vec![
                attempt(Some([40, 10, 30, 20]), Some(0.25)),
                attempt(Some([4, 1, 3, 2]), Some(0.5)),
            ],
        ),
        ledgered(
            "2026-12-11T10-01-00Z",
            "1-2",
            vec![attempt(Some([10, 0, 0, 0]), Some(0.25))],
        ),
        ledgered(
            "2026-12-11T10-02-00Z",
            "1-3",
            vec![attempt(Some([20, 0, 0, 0]), None)],
        ),
        recorded(
            "2026-12-11T10-03-00Z",
            json!({"total": 60, "output": 60, "agents": 1, "rule": "per-message"}),
        ),
        recorded("2026-12-11T10-04-00Z", Value::Null),
    ])
}

#[test]
fn each_kinds_cell_counts_its_own_runs() {
    let d = five();
    let all = lines(&retro(d.path(), true));
    let k = section(&all, "kind")[0];
    let cells = [
        "runs",
        "priced",
        "ledger",
        "cost",
        "costPerRun",
        "dollars",
        "usd",
        "usdPerRun",
    ]
    .map(|c| k[c].as_f64());
    assert_eq!(
        cells,
        [5.0, 4.0, 3.0, 200.0, 50.0, 2.0, 1.0, 0.5].map(Some),
        "{k}"
    );
    let text = retro(d.path(), false);
    let (_, kinds) = text.split_once("\nKinds\n").unwrap();
    let row = kinds
        .lines()
        .find(|l| l.contains("triage-findings"))
        .unwrap();
    let row: Vec<&str> = row.trim_matches('│').split('┆').map(str::trim).collect();
    assert_eq!(
        row,
        [
            "triage-findings",
            "5",
            "-",
            "-",
            "4",
            "3",
            "50",
            "2",
            "0.5",
            "missing 1"
        ],
        "KIND RUNS MIN/RUN AGENTS/RUN PRICED LEDGER COST/RUN HOST-$ $/RUN UNPRICED:\n{text}"
    );
    assert!(
        text.contains("(preflight probes are not ledgered)"),
        "{text}"
    );
}

#[test]
fn a_run_priced_by_its_record_and_one_unpriced_say_so_in_their_price_lines() {
    let d = store(&[
        recorded(
            "2026-12-11T10-00-00Z",
            json!({"total": 60, "output": 60, "agents": 1, "rule": "per-message"}),
        ),
        recorded("2026-12-11T10-01-00Z", Value::Null),
    ]);
    let all = lines(&retro(d.path(), true));
    let price = section(&all, "price");
    assert_eq!(price.len(), 2, "{all:?}");
    let by = |b: Value| *price.iter().find(|p| p["by"] == b).unwrap();
    let record = by(json!("record"));
    assert_eq!(
        (&record["why"], &record["tokens"], &record["usd"]),
        (
            &Value::Null,
            &json!({"cacheRead": null, "cacheWrite": null, "input": null, "output": 60, "total": 60}),
            &Value::Null
        ),
        "{record}"
    );
    let unpriced = by(Value::Null);
    assert_eq!(
        (&unpriced["why"], &unpriced["tokens"], &unpriced["usd"]),
        (&json!("missing"), &Value::Null, &Value::Null),
        "{unpriced}"
    );
}

#[test]
fn a_task_settled_without_an_attempt_leaves_its_run_partial_end_to_end() {
    let d = store(&[ledgered(
        "2026-12-11T10-00-00Z",
        "1-1",
        vec![
            attempt(Some([40, 10, 30, 20]), Some(0.25)),
            settled("t"),
            settled("lost"),
        ],
    )]);
    let all = lines(&retro(d.path(), true));
    let k = section(&all, "kind")[0];
    assert_eq!(
        (&k["priced"], &k["ledger"], &k["unpriced"]),
        (&json!(0), &json!(0), &json!({"partial": 1})),
        "{k}"
    );
    let price = section(&all, "price")[0];
    assert_eq!(
        (&price["by"], &price["why"], &price["usd"]),
        (&Value::Null, &json!("partial"), &Value::Null),
        "{price}"
    );
}

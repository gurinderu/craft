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

/// A store whose run directory `cli/1-3` — its ledger one process the host said spent 110 tokens —
/// two triage records name: the stop's INCOMPLETE record on 2026-12-10 under 1.0.0, and the
/// resumed run's finished record a day later under 2.0.0, carrying `cost`.
fn stopped_and_finished(cost: &str) -> tempfile::TempDir {
    let d = laid("1-3", &[attempt(Some([40, 10, 30, 20]), Some(0.25))]);
    let store = d.path().join("runs");
    let dir = store.join("cli/1-3").display().to_string();
    std::fs::remove_file(store.join("2026-12-11T10-00-00Z-workflow-triage-findings.json")).unwrap();
    for (ts, version, verdict, cost) in [
        ("2026-12-10T10-00-00Z", "1.0.0", "INCOMPLETE", "null"),
        ("2026-12-11T10-00-00Z", "2.0.0", "", cost),
    ] {
        let record = json!({"schemaVersion": 1, "ts": ts, "kind": "workflow",
            "name": "triage-findings", "craftVersion": version, "project": "/p",
            "runtime": "opencode", "verdict": verdict, "cliRun": dir,
            "cost": serde_json::from_str::<Value>(cost).unwrap()});
        std::fs::write(
            store.join(format!("{ts}-workflow-triage-findings.json")),
            record.to_string(),
        )
        .unwrap();
    }
    d
}

/// `craft runs retro --json` over `d`'s store with `args`.
fn retro_with(d: &Path, args: &[&str]) -> Vec<Value> {
    let out = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(["runs", "retro", "--json", "--store"])
        .arg(d.join("runs"))
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    lines(&String::from_utf8(out.stdout).unwrap())
}

/// A filter that keeps the stop's record and drops its run's finished one never hands the stop
/// the ledger: whose the ledger is — the newest record naming its directory, or none where a
/// record's own cost holds it — is decided over the whole store before any filter (realm
/// @nick/craft, node #966).
#[test]
fn a_filter_that_drops_the_finished_record_never_hands_the_stop_its_ledger() {
    let cost = r#"{"total":7,"output":7,"agents":1,"rule":"per-message"}"#;
    for finished in ["null", cost] {
        let d = stopped_and_finished(finished);
        for filter in [
            &["--verdict", "incomplete"][..],
            &["--until", "2026-12-11"],
            &["--engine", "opencode 1.0.0 r?"],
        ] {
            let all = retro_with(d.path(), filter);
            let kind = section(&all, "kind");
            assert_eq!(kind.len(), 1, "{filter:?} {finished}: {all:?}");
            let k = kind[0];
            assert_eq!(
                (&k["runs"], &k["priced"], &k["ledger"], &k["unpriced"]),
                (&json!(1), &json!(0), &json!(0), &json!({"missing": 1})),
                "{filter:?} {finished}: {k}"
            );
        }
        // Unfiltered: the finished record is priced once, by its cost or the ledger, the stop by
        // neither.
        let all = retro_with(d.path(), &[]);
        let k = section(&all, "kind")[0];
        assert_eq!(
            (&k["runs"], &k["priced"], &k["unpriced"]),
            (&json!(2), &json!(1), &json!({"missing": 1})),
            "{finished}: {k}"
        );
    }
}

#[test]
fn retro_marks_unmatched_launches_partial_and_prices_matched_launches_completely() {
    let launched = |attempt_id: &str| {
        json!({"type": "launched", "attemptId": attempt_id, "id": "t", "label": "t",
               "backend": "opencode", "tier": "opus"})
    };
    let attempt_id = |id: &str, tokens: [u64; 4], usd: f64, got: &str| {
        let mut a = attempt(Some(tokens), Some(usd));
        a["attemptId"] = json!(id);
        a["got"] = json!(got);
        a
    };
    let settled = |retries: u32| {
        json!({"type": "settled", "id": "t", "label": "t", "task": {"kind": "lens"},
               "tier": "opus", "outcome": "answered", "retries": retries, "promptBytes": 1})
    };

    // Unmatched launch followed by a priced retry -> still partial, never priced as retry alone.
    let d = laid(
        "1-4",
        &[
            launched("a1"),
            launched("a2"),
            attempt_id("a2", [40, 10, 30, 20], 0.25, "answered"),
            settled(0),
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
        (&price["by"], &price["why"], &price["usd"]),
        (&Value::Null, &json!("partial"), &Value::Null)
    );

    // Unmatched launch with answer recovered on resume (no completed attempt) -> partial.
    let d = laid("1-5", &[launched("a1"), settled(0)]);
    let all = lines(&retro(d.path(), true));
    let k = section(&all, "kind")[0];
    assert_eq!(
        (&k["priced"], &k["ledger"], &k["unpriced"]),
        (&json!(0), &json!(0), &json!({"partial": 1})),
        "{k}"
    );

    // Control: normal retry where every launch has a matching attempt with known spend -> complete.
    let d = laid(
        "1-6",
        &[
            launched("a1"),
            attempt_id("a1", [4, 1, 3, 2], 0.25, "unanswered"),
            launched("a2"),
            attempt_id("a2", [40, 10, 30, 20], 0.50, "answered"),
            settled(1),
        ],
    );
    let all = lines(&retro(d.path(), true));
    let k = section(&all, "kind")[0];
    assert_eq!(
        (&k["priced"], &k["ledger"], &k["cost"], &k["usd"]),
        (&json!(1), &json!(1), &json!(110), &json!(0.75)),
        "{k}"
    );
}

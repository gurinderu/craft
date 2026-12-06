use std::path::Path;

use craft_step::ledger::{Attempt, Line, Outcome, Raised, Settled, Size, Tokens, Verified, append};
use craft_store::filter::Filter;
use craft_store::read::Skipped;
use serde_json::{Value, json};

use super::report;

fn attempt(id: &str, total: Option<u64>) -> Line {
    Line::Attempt(Attempt {
        id: id.into(),
        label: id.into(),
        backend: "opencode".into(),
        tier: "opus".into(),
        model: Some("m/asked".into()),
        models: vec!["m/said".into()],
        tokens: total.map(|total| Tokens {
            input: total,
            total,
            ..Tokens::default()
        }),
        cost_usd: None,
        got: "answered".into(),
        at_ms: None,
    })
}

fn settled(id: &str, lens: &str, lines: u64, keys: &[&str]) -> Line {
    Line::Settled(Settled {
        id: id.into(),
        label: id.into(),
        task: json!({"kind": "lens", "profile": "rust", "lens": lens, "round": 1}),
        tier: "opus".into(),
        outcome: Outcome::Answered,
        retries: 0,
        prompt_bytes: 10,
        size: Some(Size {
            files: 1,
            lines: Some(lines),
        }),
        findings: Some(Raised {
            by_severity: [("High".to_owned(), keys.len() as u64)].into(),
            keys: keys.iter().map(|k| (*k).to_owned()).collect(),
        }),
        at_ms: None,
    })
}

fn record(store: &Path, name: &str, cli_run: Option<&Path>) {
    let mut r = json!({"schemaVersion": 1, "ts": name, "name": "review", "kind": "workflow",
        "project": "p", "runtime": "opencode", "verdict": "Approve"});
    if let Some(d) = cli_run {
        r["cliRun"] = json!(d.display().to_string());
    }
    std::fs::write(
        store.join(format!("{name}-workflow-review.json")),
        r.to_string(),
    )
    .unwrap();
}

/// A store of three runs: one with a ledger, one from before the ledger, one with no run dir.
fn store() -> tempfile::TempDir {
    let store = tempfile::tempdir().unwrap();
    let new = store.path().join("cli/new");
    let old = store.path().join("cli/old");
    std::fs::create_dir_all(&new).unwrap();
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("state.json"), "{}").unwrap();
    append(
        &new,
        &[
            attempt("lens-a", Some(100)),
            attempt("lens-a", Some(50)),
            settled("lens-a", "errors", 300, &["k1", "k2"]),
            attempt("lens-b", Some(10)),
            attempt("lens-b", None),
            settled("lens-b", "errors", 0, &[]),
            settled("scout-rust", "x", 0, &[]),
            Line::Verified(Verified {
                tiers: [("k1".to_owned(), "confirmed".to_owned())].into(),
                at_ms: None,
            }),
        ],
    )
    .unwrap();
    record(store.path(), "2026-12-01T00-00-00Z", Some(&old));
    record(store.path(), "2026-12-02T00-00-00Z", Some(&new));
    record(store.path(), "2026-12-03T00-00-00Z", None);
    store
}

fn printed(store: &Path, by_lens: bool, json: bool) -> String {
    let mut out = Vec::new();
    let mut skipped = Skipped::default();
    report(
        &mut out,
        store,
        (&Filter::default(), &[]),
        (by_lens, json),
        &mut skipped,
    )
    .unwrap();
    assert!(skipped.records.is_empty(), "{:?}", skipped.records);
    String::from_utf8(out).unwrap()
}

fn lines(text: &str) -> Vec<Value> {
    text.lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

#[test]
fn each_task_of_a_ledger_is_a_row_and_a_run_from_before_it_gives_none() {
    let store = store();
    let rows = lines(&printed(store.path(), false, true));
    let ids: Vec<&str> = rows.iter().map(|r| r["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["lens-a", "lens-b", "scout-rust"]);
    let a = &rows[0];
    assert_eq!(a["lens"], "rust:errors");
    assert_eq!(
        (&a["backend"], &a["model"]),
        (&json!("opencode"), &json!("m/said"))
    );
    assert_eq!(
        (&a["attempts"], &a["tokens"]["total"]),
        (&json!(2), &json!(150))
    );
    assert_eq!(
        (&a["lines"], &a["raised"], &a["confirmed"]),
        (&json!(300), &json!(2), &json!(1))
    );
    assert_eq!(
        rows[1]["tokens"],
        Value::Null,
        "one attempt said no spend: unknown, not 0"
    );
    let scout = &rows[2];
    assert_eq!(
        (&scout["attempts"], &scout["tokens"]),
        (&json!(0), &Value::Null)
    );
    assert_eq!(
        scout["backend"], "opencode",
        "the record's host, with no attempt written"
    );
}

#[test]
fn the_table_says_unknown_as_a_question_mark() {
    let store = store();
    let text = printed(store.path(), false, false);
    let cells = |id: &str| -> Vec<String> {
        let row = text.lines().find(|l| l.contains(id)).unwrap();
        row.split(['┆', '│']).map(|c| c.trim().to_owned()).collect()
    };
    // The cells: "", RUN, TASK, LENS, ROUND, BACKEND, MODEL, FILES, LINES, TOKENS, …
    assert_eq!(cells("lens-b")[9], "?", "{text}");
    assert_eq!(cells("lens-a")[9], "150", "{text}");
}

#[test]
fn by_lens_counts_only_the_spends_a_host_said_toward_the_tokens() {
    let store = store();
    let fits = lines(&printed(store.path(), true, true));
    let errors = fits.iter().find(|f| f["lens"] == "rust:errors").unwrap();
    assert_eq!((&errors["tasks"], &errors["n"]), (&json!(2), &json!(1)));
    assert_eq!(errors["medianTokens"], 150);
    assert_eq!(errors["tokensPer1kLines"], 500.0);
    assert_eq!(
        (&errors["raised"], &errors["confirmed"]),
        (&json!(2), &json!(1))
    );
    let table = printed(store.path(), true, false);
    assert!(
        table.contains("TOKENS/1K LINES") && table.contains("rust:errors"),
        "{table}"
    );
}

#[test]
fn a_run_named_by_its_directory_is_read_without_a_record() {
    let store = store();
    let mut out = Vec::new();
    let run = [store.path().join("cli/new")];
    let mut skipped = Skipped::default();
    report(
        &mut out,
        Path::new("/nowhere"),
        (&Filter::default(), &run),
        (false, true),
        &mut skipped,
    )
    .unwrap();
    let rows = lines(&String::from_utf8(out).unwrap());
    assert_eq!(rows.len(), 3);
    assert_eq!(
        (&rows[0]["record"], &rows[2]["backend"]),
        (&Value::Null, &Value::Null)
    );
}

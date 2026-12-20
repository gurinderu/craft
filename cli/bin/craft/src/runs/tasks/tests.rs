use std::path::Path;

use craft_step::ledger::{
    Attempt, Launched, Line, Outcome, Raised, Settled, Size, Tokens, Verified, append,
};
use craft_store::filter::Filter;
use craft_store::read::Skipped;
use serde_json::{Value, json};

use super::fit::by_lens;
use super::{Row, Source, report, rows_of};

fn attempt(id: &str, total: Option<u64>) -> Line {
    Line::Attempt(spent(
        id,
        total.map(|total| Tokens {
            input: total,
            total,
            ..Tokens::default()
        }),
    ))
}

fn spent(id: &str, tokens: Option<Tokens>) -> Attempt {
    Attempt {
        attempt_id: None,
        id: id.into(),
        label: id.into(),
        backend: "opencode".into(),
        tier: "opus".into(),
        model: Some("m/asked".into()),
        host_version: None,
        default_model: None,
        agent: None,
        body: None,
        models: vec!["m/said".into()],
        tokens,
        cost_usd: None,
        got: "answered".into(),
        at_ms: None,
    }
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
    record_as(store, (name, name), cli_run, ("p", "opencode"));
}

/// A record filed as `file`, written at `ts`, of `project` on `runtime`.
fn record_as(
    store: &Path,
    (file, ts): (&str, &str),
    cli_run: Option<&Path>,
    (project, runtime): (&str, &str),
) {
    let name = file;
    let mut r = json!({"schemaVersion": 1, "ts": ts, "name": "review", "kind": "workflow",
        "project": project, "runtime": runtime, "verdict": "Approve"});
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

fn printed_with(store: &Path, filter: &Filter) -> Vec<Value> {
    let mut out = Vec::new();
    let mut skipped = Skipped::default();
    report(&mut out, store, (filter, &[]), (false, true), &mut skipped).unwrap();
    lines(&String::from_utf8(out).unwrap())
}

#[test]
fn a_run_the_filters_leave_out_gives_no_row_and_its_newest_record_stands_for_it() {
    let store = store();
    let other = Filter {
        project: Some("other".into()),
        ..Filter::default()
    };
    assert!(printed_with(store.path(), &other).is_empty());
    // Records of the same run filed earlier under names that sort first and last, and the latest
    // in time under a name between them: the latest in time stands for the run.
    let new = store.path().join("cli/new");
    let at = |file, ts, runtime| record_as(store.path(), (file, ts), Some(&new), ("p", runtime));
    at("2026-12-00-a", "2026-12-01T00:00:00Z", "codex");
    at("2026-12-50-m", "2026-12-09T00:00:00Z", "pi");
    at("2026-12-99-z", "2026-12-01T00:00:00Z", "codex");
    let rows = printed_with(store.path(), &Filter::default());
    let scout = rows.iter().find(|r| r["id"] == "scout-rust").unwrap();
    assert_eq!(scout["backend"], "pi");
    assert_eq!(scout["record"], "2026-12-50-m-workflow-review.json");
}

#[test]
fn a_ledger_that_does_not_read_is_counted_passed_over() {
    let dir = tempfile::tempdir().unwrap();
    let good = dir.path().join("good");
    let broken = dir.path().join("broken");
    let unreadable = dir.path().join("unreadable");
    for d in [&good, &broken, &unreadable] {
        std::fs::create_dir_all(d).unwrap();
    }
    append(&good, &[attempt("a", Some(1))]).unwrap();
    std::fs::write(craft_step::ledger::file(&broken), "{\"type\":\"nope\"}\n").unwrap();
    std::fs::create_dir(craft_step::ledger::file(&unreadable)).unwrap();
    let source = |d: &Path| Source {
        dir: d.to_path_buf(),
        ..Source::default()
    };
    let mut skipped = Skipped::default();
    let rows = rows_of(&[source(&good)], &mut skipped);
    assert_eq!((rows.len(), skipped.records.len()), (1, 0));
    let rows = rows_of(&[source(&broken), source(&unreadable)], &mut skipped);
    assert!(rows.is_empty());
    let why: Vec<&str> = skipped.records.iter().map(|(_, w)| w.as_str()).collect();
    assert_eq!(why.len(), 2, "{why:?}");
    assert_eq!(why[0], "1 line(s) of its task ledger do not read");
}

fn row(lens: &str, tokens: Option<u64>, lines: Option<u64>) -> Row {
    Row {
        lens: Some(lens.into()),
        backend: Some("pi".into()),
        model: Some("p/m".into()),
        tokens: tokens.map(|total| Tokens {
            total,
            ..Tokens::default()
        }),
        lines,
        ..Row::default()
    }
}

#[test]
fn a_lens_fit_takes_the_middle_and_a_rate_only_over_changed_lines() {
    let fit = |rows: &[Row]| by_lens(rows).remove(0);
    let odd = fit(&[
        row("l", Some(5), None),
        row("l", Some(1), None),
        row("l", Some(3), None),
    ]);
    assert_eq!(odd.median_tokens, Some(3));
    let even = [1, 2, 3, 10].map(|t| row("l", Some(t), Some(t * 10)));
    let even = fit(&even);
    assert_eq!((even.median_tokens, even.median_lines), (Some(2), Some(25)));
    assert_eq!((even.backend.as_str(), even.model.as_str()), ("pi", "p/m"));
    let two = fit(&[row("l", Some(4), Some(0)), row("l", Some(8), Some(2))]);
    assert_eq!(two.median_tokens, Some(6));
    assert_eq!(
        two.tokens_per_1k_lines,
        Some(4000.0),
        "a task of no changed line is no rate"
    );
    let none = fit(&[row("l", None, Some(2))]);
    assert_eq!(
        (none.n, none.median_tokens, none.tokens_per_1k_lines),
        (0, None, None)
    );
}

#[test]
fn each_part_of_a_tasks_spend_is_summed_over_its_attempts() {
    let dir = tempfile::tempdir().unwrap();
    let part = |n: u64| {
        let tokens = Tokens {
            input: n,
            output: 2 * n,
            cache_read: 3 * n,
            cache_write: 4 * n,
            total: 10 * n,
        };
        Line::Attempt(spent("t", Some(tokens)))
    };
    append(dir.path(), &[part(1), part(2)]).unwrap();
    let mut out = Vec::new();
    let run = [dir.path().to_path_buf()];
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
    assert_eq!(
        rows[0]["tokens"],
        json!({"input": 3, "output": 6, "cacheRead": 9, "cacheWrite": 12, "total": 30})
    );
}

#[test]
fn a_cell_nothing_named_is_a_dash_in_the_table() {
    let dir = tempfile::tempdir().unwrap();
    append(dir.path(), &[settled("scout-rust", "x", 0, &[])]).unwrap();
    let mut out = Vec::new();
    let run = [dir.path().to_path_buf()];
    let mut skipped = Skipped::default();
    report(
        &mut out,
        Path::new("/nowhere"),
        (&Filter::default(), &run),
        (false, false),
        &mut skipped,
    )
    .unwrap();
    let text = String::from_utf8(out).unwrap();
    let row = text.lines().find(|l| l.contains("scout-rust")).unwrap();
    let cells: Vec<&str> = row.split(['┆', '│']).map(str::trim).collect();
    // The cells: "", RUN, TASK, LENS, ROUND, BACKEND, …: no host ran it and no record names one.
    assert_eq!(cells[5], "-", "{text}");
}

/// Each part's sum past what a count holds, the tokens are unknown; the price, past a finite
/// number, too — never a panic and never a sum that wrapped (realm @nick/craft, node #892).
#[test]
fn a_spend_summed_past_what_a_count_holds_is_unknown() {
    let near = u64::MAX - 1;
    let base = Tokens {
        input: 2,
        output: 2,
        cache_read: 2,
        cache_write: 2,
        total: 8,
    };
    let parts: [fn(&mut Tokens, u64); 5] = [
        |t, n| t.input = n,
        |t, n| t.output = n,
        |t, n| t.cache_read = n,
        |t, n| t.cache_write = n,
        |t, n| t.total = n,
    ];
    for (i, set) in parts.iter().enumerate() {
        let dir = tempfile::tempdir().unwrap();
        let mut big = base;
        set(&mut big, near);
        let mut a = spent("t", Some(big));
        a.cost_usd = Some(1.0);
        let mut b = spent("t", Some(base));
        b.cost_usd = Some(2.0);
        append(dir.path(), &[Line::Attempt(a), Line::Attempt(b)]).unwrap();
        let rows = rows_at(dir.path());
        assert_eq!(rows[0]["tokens"], Value::Null, "part {i}");
        assert_eq!(rows[0]["costUsd"], json!(3.0), "part {i}: the price stands");
    }
    let dir = tempfile::tempdir().unwrap();
    let mut a = spent("t", Some(base));
    a.cost_usd = Some(f64::MAX);
    let b = a.clone();
    append(dir.path(), &[Line::Attempt(a), Line::Attempt(b)]).unwrap();
    let rows = rows_at(dir.path());
    assert_eq!(
        rows[0]["costUsd"],
        Value::Null,
        "a price past a finite number"
    );
    assert_eq!(rows[0]["tokens"]["total"], json!(16));
}

/// A lens's rate over tokens summed past what a count holds is unknown.
#[test]
fn a_lens_rate_over_tokens_past_what_a_count_holds_is_unknown() {
    let fit = by_lens(&[
        row("l", Some(u64::MAX - 1), Some(1)),
        row("l", Some(2), Some(1)),
    ])
    .remove(0);
    assert_eq!((fit.n, fit.tokens_per_1k_lines), (2, None));
}

fn rows_at(dir: &Path) -> Vec<Value> {
    let mut out = Vec::new();
    let run = [dir.to_path_buf()];
    let mut skipped = Skipped::default();
    report(
        &mut out,
        Path::new("/nowhere"),
        (&Filter::default(), &run),
        (false, true),
        &mut skipped,
    )
    .unwrap();
    lines(&String::from_utf8(out).unwrap())
}

/// A task's price is known only when every attempt said one: one priced attempt beside one that
/// said none is unknown, never the priced one alone (realm @nick/craft, node #892).
#[test]
fn a_price_one_attempt_did_not_say_leaves_the_task_s_price_unknown() {
    let dir = tempfile::tempdir().unwrap();
    let mut priced = spent("t", None);
    priced.cost_usd = Some(0.5);
    let unpriced = spent("t", None);
    append(
        dir.path(),
        &[Line::Attempt(priced.clone()), Line::Attempt(unpriced)],
    )
    .unwrap();
    assert_eq!(rows_at(dir.path())[0]["costUsd"], Value::Null);
    let dir = tempfile::tempdir().unwrap();
    append(
        dir.path(),
        &[Line::Attempt(priced.clone()), Line::Attempt(priced)],
    )
    .unwrap();
    assert_eq!(rows_at(dir.path())[0]["costUsd"], json!(1.0));
}

/// A row says how its task ended and what it was given, as its `settled` line says.
#[test]
fn a_row_says_its_task_s_outcome_round_and_what_it_was_given() {
    let dir = tempfile::tempdir().unwrap();
    let mut died = settled("lens-d", "errors", 7, &["k"]);
    if let Line::Settled(s) = &mut died {
        s.outcome = Outcome::Died;
        s.task["round"] = json!(2);
        s.prompt_bytes = 42;
    }
    append(
        dir.path(),
        &[settled("lens-a", "errors", 3, &["k1", "k2"]), died],
    )
    .unwrap();
    let rows = rows_at(dir.path());
    let a = rows.iter().find(|r| r["id"] == "lens-a").unwrap();
    assert_eq!(
        (&a["outcome"], &a["round"], &a["files"], &a["promptBytes"]),
        (&json!("answered"), &json!(1), &json!(1), &json!(10))
    );
    assert_eq!(a["bySeverity"], json!({"High": 2}));
    let d = rows.iter().find(|r| r["id"] == "lens-d").unwrap();
    assert_eq!(
        (&d["outcome"], &d["round"], &d["promptBytes"], &d["lines"]),
        (&json!("died"), &json!(2), &json!(42), &json!(7))
    );
}

/// A lens's confirmed count stays unknown while no run of its tasks has its findings' tiers, and
/// counts from zero once one has: the runs without tiers add nothing, never a zero for them.
#[test]
fn a_lens_fit_s_confirmed_is_unknown_until_a_run_has_its_tiers() {
    let with = |confirmed: Option<u64>| Row {
        raised: Some(2),
        confirmed,
        ..row("l", Some(1), Some(1))
    };
    let none = by_lens(&[with(None), with(None)]).remove(0);
    assert_eq!((none.raised, none.confirmed), (4, None));
    let some = by_lens(&[with(None), with(Some(0)), with(Some(1))]).remove(0);
    assert_eq!((some.raised, some.confirmed), (6, Some(1)));
}

#[test]
fn an_unmatched_launch_counts_as_an_attempt_and_leaves_tokens_and_cost_unknown() {
    let dir = tempfile::tempdir().unwrap();
    let launch = |attempt_id: &str, id: &str| {
        Line::Launched(Launched {
            attempt_id: attempt_id.into(),
            id: id.into(),
            label: id.into(),
            backend: "opencode".into(),
            tier: "opus".into(),
            model: Some("m/asked".into()),
            at_ms: None,
        })
    };
    let mut done_retry = spent(
        "retried",
        Some(Tokens {
            input: 10,
            total: 10,
            ..Tokens::default()
        }),
    );
    done_retry.attempt_id = Some("a2".into());
    done_retry.cost_usd = Some(0.5);
    let mut done_clean = spent(
        "clean",
        Some(Tokens {
            input: 20,
            total: 20,
            ..Tokens::default()
        }),
    );
    done_clean.attempt_id = Some("b1".into());
    done_clean.cost_usd = Some(1.0);
    append(
        dir.path(),
        &[
            launch("a1", "retried"),
            launch("a2", "retried"),
            Line::Attempt(done_retry),
            settled("retried", "errors", 10, &[]),
            launch("b1", "clean"),
            Line::Attempt(done_clean),
            settled("clean", "errors", 10, &[]),
            launch("c1", "killed-only"),
        ],
    )
    .unwrap();
    let rows = rows_at(dir.path());
    let retried = rows.iter().find(|r| r["id"] == "retried").unwrap();
    assert_eq!(
        (
            &retried["attempts"],
            &retried["tokens"],
            &retried["costUsd"]
        ),
        (&json!(2), &Value::Null, &Value::Null)
    );
    let clean = rows.iter().find(|r| r["id"] == "clean").unwrap();
    assert_eq!(
        (
            &clean["attempts"],
            &clean["tokens"]["total"],
            &clean["costUsd"]
        ),
        (&json!(1), &json!(20), &json!(1.0))
    );
    let killed = rows.iter().find(|r| r["id"] == "killed-only").unwrap();
    assert_eq!(
        (
            &killed["attempts"],
            &killed["backend"],
            &killed["model"],
            &killed["tokens"],
            &killed["costUsd"]
        ),
        (
            &json!(1),
            &json!("opencode"),
            &json!("m/asked"),
            &Value::Null,
            &Value::Null
        )
    );
}

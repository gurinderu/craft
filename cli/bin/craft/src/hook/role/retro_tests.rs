use std::collections::HashMap;
use std::path::Path;

use super::*;

const V: &str = "0.9.0";
const KEY: &str = "/w/app";

fn row(ts: &str, verdict: &str) -> Row {
    Row {
        ts: ts.to_owned(),
        verdict: verdict.to_owned(),
        ..Row::default()
    }
}

fn release(ts: &str, verdict: &str, pr: Option<u64>) -> Row {
    Row {
        release: true,
        pr,
        ..row(ts, verdict)
    }
}

fn day(date: &str) -> i64 {
    day_of(date).unwrap()
}

fn runs(n: usize, verdict: &str) -> Vec<Row> {
    (0..n)
        .map(|i| row(&format!("2026-11-01T10-{i:02}-00Z"), verdict))
        .collect()
}

#[test]
fn twenty_runs_or_three_unclean_in_a_row_call_for_a_retro() {
    let today = day("2026-11-02");
    let since = |runs| Since {
        runs,
        last_retro: None,
    };
    assert_eq!(decide(&since(Vec::new()), today), None);
    assert_eq!(decide(&since(runs(19, "Warning")), today), None);
    assert_eq!(decide(&since(runs(20, "Warning")), today), Some(Why::Runs));
    let mut three = runs(3, "Block");
    three[1].verdict = "INCOMPLETE".into();
    three[2].verdict = "Approve (PARTIAL COVERAGE)".into();
    assert_eq!(decide(&since(three.clone()), today), Some(Why::Unclean));
    three[0].verdict = "Warning".into();
    assert_eq!(
        decide(&since(three.clone()), today),
        None,
        "one of the last three is clean"
    );
    three.push(row("2026-11-01T11-00-00Z", ""));
    assert_eq!(
        decide(&since(three), today),
        Some(Why::Unclean),
        "no verdict is none clean"
    );
}

#[test]
fn fourteen_days_call_for_one_only_over_five_runs_counted_from_the_last_retro() {
    let since = |n, last: Option<&str>| Since {
        runs: runs(n, "Warning"),
        last_retro: last.map(str::to_owned),
    };
    assert_eq!(
        decide(&since(5, None), day("2026-11-15")),
        Some(Why::Days(14))
    );
    assert_eq!(decide(&since(5, None), day("2026-11-14")), None);
    assert_eq!(
        decide(&since(4, None), day("2026-11-30")),
        None,
        "too few runs"
    );
    let after = since(5, Some("2026-11-10T09-00-00Z"));
    assert_eq!(decide(&after, day("2026-11-23")), None);
    assert_eq!(decide(&after, day("2026-11-24")), Some(Why::Days(14)));
}

fn index(store: &Path, rows: &[serde_json::Value]) {
    std::fs::create_dir_all(store).unwrap();
    let lines: String = rows.iter().map(|r| format!("{r}\n")).collect();
    std::fs::write(store.join("index.jsonl"), lines).unwrap();
}

fn review(ts: &str, project: &str, version: &str) -> serde_json::Value {
    serde_json::json!({"ts": ts, "kind": "workflow", "name": "review", "project": project,
        "branch": "feat/x", "craftVersion": version, "verdict": "Warning"})
}

fn ctx(home: &Path, now: &str, env: &[(&str, &str)]) -> Ctx {
    Ctx {
        env: env
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect::<HashMap<_, _>>(),
        home: Some(home.to_path_buf()),
        fallback_cwd: home.to_path_buf(),
        now: iso::parse(now).unwrap(),
    }
}

#[test]
fn the_offer_counts_this_repositorys_runs_of_this_version_since_its_retro_once_a_day() {
    let home = tempfile::tempdir().unwrap();
    let store = home.path().join(".craft").join("runs");
    let mut rows: Vec<serde_json::Value> = (0..20)
        .map(|i| review(&format!("2026-11-01T10-{i:02}-00Z"), KEY, V))
        .collect();
    rows.push(review("2026-11-01T12-00-00Z", "/w/other", V));
    rows.push(review("2026-11-01T12-01-00Z", KEY, "0.8.0"));
    index(&store, &rows);
    let at = ctx(home.path(), "2026-11-02T08:00:00Z", &[]);
    let said = offer(&at, KEY, V).unwrap();
    assert!(
        said.starts_with(
            "craft: 20 review run(s) of craft 0.9.0 in this repository since the first of them."
        ),
        "{said}"
    );
    assert!(said.contains("CRAFT_RETRO_HOOK=0"), "{said}");
    assert_eq!(offer(&at, KEY, V), None, "once a day");
    assert!(
        offer(&ctx(home.path(), "2026-11-03T08:00:00Z", &[]), KEY, V).is_some(),
        "the next day again"
    );
    assert_eq!(
        offer(
            &ctx(home.path(), "2026-11-04T08:00:00Z", &[(SWITCH, "0")]),
            KEY,
            V
        ),
        None
    );
    assert_eq!(
        offer(
            &ctx(home.path(), "2026-11-04T08:00:00Z", &[]),
            "/w/other",
            V
        ),
        None,
        "one run"
    );

    rows.push(serde_json::json!({"ts": "2026-11-01T13-00-00Z", "kind": "retro", "name": "retro", "project": KEY}));
    rows.push(review("2026-11-01T13-30-00Z", KEY, V));
    index(&store, &rows);
    assert_eq!(
        offer(&ctx(home.path(), "2026-11-05T08:00:00Z", &[]), KEY, V),
        None,
        "counted anew from the retro"
    );
}

#[test]
fn the_index_read_keeps_this_repositorys_own_reviews_after_its_retro_in_time_order() {
    let home = tempfile::tempdir().unwrap();
    let store = home.path().join("runs");
    let mut nested = review("2026-11-01T11-10-00Z", KEY, V);
    nested["nested"] = serde_json::json!(true);
    let mark = |ts: &str, project: &str| serde_json::json!({"ts": ts, "kind": "retro", "name": "retro", "project": project});
    index(
        &store,
        &[
            review("2026-11-01T12-00-00Z", KEY, V),
            mark("2026-11-01T10-00-00Z", KEY),
            review("2026-11-01T11-00-00Z", KEY, V),
            review("2026-11-01T10-00-00Z", KEY, V),
            nested,
            mark("2026-11-01T11-30-00Z", "/w/other"),
            review("2026-11-01T09-30-00Z", KEY, V),
        ],
    );
    let since = read(&store, KEY, V);
    let ts: Vec<&str> = since.runs.iter().map(|r| r.ts.as_str()).collect();
    assert_eq!(
        ts,
        ["2026-11-01T11-00-00Z", "2026-11-01T12-00-00Z"],
        "after its own retro, the run filed with it and a rust-audit slice aside, oldest first"
    );
    assert_eq!(since.last_retro.as_deref(), Some("2026-11-01T10-00-00Z"));
}

#[test]
fn a_finished_release_review_calls_for_a_retro_alone_and_an_unfinished_one_does_not() {
    let today = day("2026-11-02");
    let since = |runs| Since {
        runs,
        last_retro: None,
    };
    let finished = vec![
        row("2026-11-01T09-00-00Z", "Warning"),
        release("2026-11-01T10-00-00Z", "Approve", Some(41)),
    ];
    assert_eq!(
        decide(&since(finished), today),
        Some(Why::Release(Some(41)))
    );
    let blocked = vec![release("2026-11-01T10-00-00Z", "Block", None)];
    assert_eq!(
        decide(&since(blocked), today),
        Some(Why::Release(None)),
        "a Block is a finished review"
    );
    for verdict in ["INCOMPLETE", ""] {
        let unfinished = vec![release("2026-11-01T10-00-00Z", verdict, Some(41))];
        assert_eq!(decide(&since(unfinished), today), None, "{verdict:?}");
    }
    let ordinary = vec![Row {
        pr: Some(7),
        ..row("2026-11-01T10-00-00Z", "Approve")
    }];
    assert_eq!(
        decide(&since(ordinary), today),
        None,
        "a PR alone is no release"
    );
    let mut twenty = runs(20, "Warning");
    twenty[3] = release("2026-11-01T10-03-00Z", "Warning", Some(9));
    assert_eq!(
        decide(&since(twenty), today),
        Some(Why::Release(Some(9))),
        "the release named before the count"
    );
}

#[test]
fn the_index_read_takes_the_mark_and_pr_and_reads_old_lines_as_before() {
    let home = tempfile::tempdir().unwrap();
    let store = home.path().join("runs");
    let mut marked = review("2026-11-01T11-00-00Z", KEY, V);
    marked["pr"] = serde_json::json!(41);
    marked["release"] = serde_json::json!(true);
    let mut odd = review("2026-11-01T12-00-00Z", KEY, V);
    odd["pr"] = serde_json::json!("41");
    odd["release"] = serde_json::json!("true");
    let at = |ts: &str, pr: serde_json::Value| {
        let mut r = review(ts, KEY, V);
        r["pr"] = pr;
        r
    };
    index(
        &store,
        &[
            review("2026-11-01T10-00-00Z", KEY, V),
            marked,
            odd,
            at("2026-11-01T13-00-00Z", serde_json::json!(41.5)),
            at("2026-11-01T14-00-00Z", serde_json::json!(1e20)),
            at("2026-11-01T15-00-00Z", serde_json::json!(0)),
            at("2026-11-01T16-00-00Z", serde_json::json!(1)),
        ],
    );
    let since = read(&store, KEY, V);
    let got: Vec<(bool, Option<u64>)> = since.runs.iter().map(|r| (r.release, r.pr)).collect();
    let none = (false, None);
    assert_eq!(
        got,
        [
            none,
            (true, Some(41)),
            none,
            none,
            none,
            none,
            (false, Some(1))
        ],
        "an old line, a marked one, then odd numbers: a string, a fraction, past 2^53, 0, and 1"
    );
}

#[test]
fn the_offer_names_a_finished_release_review() {
    let home = tempfile::tempdir().unwrap();
    let store = home.path().join(".craft").join("runs");
    let mut marked = review("2026-11-01T11-00-00Z", KEY, V);
    marked["pr"] = serde_json::json!(41);
    marked["release"] = serde_json::json!(true);
    index(&store, &[marked]);
    let said = offer(&ctx(home.path(), "2026-11-02T08:00:00Z", &[]), KEY, V).unwrap();
    assert!(
        said.starts_with(
            "craft: 1 review run(s) of craft 0.9.0 in this repository since the first of them, a release's review (PR #41) among them."
        ),
        "{said}"
    );
    let home = tempfile::tempdir().unwrap();
    let store = home.path().join(".craft").join("runs");
    index(&store, &[review("2026-11-01T11-00-00Z", KEY, V)]);
    assert_eq!(
        offer(&ctx(home.path(), "2026-11-02T08:00:00Z", &[]), KEY, V),
        None
    );
}

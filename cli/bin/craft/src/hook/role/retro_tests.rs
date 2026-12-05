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

/// A release's review filed by craft 0.8.0, the version before the hook's.
fn release(ts: &str, verdict: &str, pr: Option<u64>) -> Row {
    Row {
        pr,
        version: "0.8.0".into(),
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
        ..Since::default()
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
        ..Since::default()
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
    let with = |runs: Vec<Row>, releases: Vec<Row>| Since {
        runs,
        releases,
        last_retro: None,
    };
    let finished = release("2026-11-01T10-00-00Z", "Approve", Some(41));
    assert_eq!(
        decide(&with(Vec::new(), vec![finished.clone()]), today),
        Some(Why::Release(finished)),
        "a release's review alone, though no run of this version is since"
    );
    let blocked = release("2026-11-01T10-00-00Z", "Block", None);
    assert_eq!(
        decide(&with(Vec::new(), vec![blocked.clone()]), today),
        Some(Why::Release(blocked)),
        "a Block is a finished review"
    );
    for verdict in ["INCOMPLETE", "Approve (incomplete)", ""] {
        let unfinished = vec![release("2026-11-01T10-00-00Z", verdict, Some(41))];
        assert_eq!(
            decide(&with(Vec::new(), unfinished), today),
            None,
            "{verdict:?}"
        );
    }
    let unfinished = vec![release("2026-11-01T10-00-00Z", "INCOMPLETE", Some(41))];
    assert_eq!(
        decide(&with(runs(20, "Warning"), unfinished), today),
        Some(Why::Runs),
        "an unfinished release leaves the other occasions in force"
    );
    let two = vec![
        release("2026-11-01T09-00-00Z", "Approve", Some(40)),
        release("2026-11-01T10-00-00Z", "Warning", Some(41)),
        release("2026-11-01T11-00-00Z", "INCOMPLETE", Some(42)),
    ];
    let newest = two[1].clone();
    assert_eq!(
        decide(&with(runs(20, "Warning"), two), today),
        Some(Why::Release(newest)),
        "the newest finished release, named before the count"
    );
}

/// An index line naming a pull request but not marked a release's review is no release, read from
/// the index as the hook reads it.
#[test]
fn a_pr_alone_is_no_release() {
    let home = tempfile::tempdir().unwrap();
    let store = home.path().join("runs");
    let mut ordinary = review("2026-11-01T10-00-00Z", KEY, V);
    ordinary["pr"] = serde_json::json!(7);
    index(&store, &[ordinary]);
    let since = read(&store, KEY, V);
    assert_eq!(since.runs.len(), 1);
    assert!(since.releases.is_empty(), "{:?}", since.releases);
    assert_eq!(decide(&since, day("2026-11-02")), None);
}

fn marked(ts: &str, version: &str, pr: serde_json::Value) -> serde_json::Value {
    let mut r = review(ts, KEY, version);
    r["pr"] = pr;
    r["release"] = serde_json::json!(true);
    r
}

#[test]
fn the_index_read_takes_releases_of_any_version_since_the_retro_and_old_lines_as_before() {
    let home = tempfile::tempdir().unwrap();
    let store = home.path().join("runs");
    let retro = serde_json::json!({"ts": "2026-11-01T10-30-00Z", "kind": "retro", "name": "retro", "project": KEY});
    let mut odd = review("2026-11-01T12-00-00Z", KEY, V);
    odd["release"] = serde_json::json!("true");
    let mut other = marked("2026-11-01T13-00-00Z", "0.8.0", serde_json::json!(41));
    other["project"] = serde_json::json!("/w/other");
    index(
        &store,
        &[
            marked("2026-11-01T10-00-00Z", "0.8.0", serde_json::json!(40)),
            retro,
            review("2026-11-01T11-00-00Z", KEY, V),
            marked("2026-11-01T11-30-00Z", "0.8.0", serde_json::json!(41)),
            odd,
            other,
        ],
    );
    let since = read(&store, KEY, V);
    let ts = |rows: &[Row]| {
        rows.iter()
            .map(|r| (r.ts.clone(), r.pr))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        ts(&since.releases),
        [("2026-11-01T11-30-00Z".to_owned(), Some(41))],
        "a release of the craft before, after the retro, of this repository; not one before it"
    );
    assert_eq!(
        since.releases[0].version, "0.8.0",
        "the version it ran on, kept"
    );
    assert_eq!(
        ts(&since.runs),
        [
            ("2026-11-01T11-00-00Z".to_owned(), None),
            ("2026-11-01T12-00-00Z".to_owned(), None)
        ],
        "this version's runs alone, an old line and a mark that is no `true` read as no release"
    );
}

#[test]
fn the_index_read_takes_a_pr_number_only_whole_and_exact() {
    let home = tempfile::tempdir().unwrap();
    let store = home.path().join("runs");
    let prs = [
        serde_json::json!("41"),
        serde_json::json!(41.5),
        serde_json::json!(1_152_921_504_606_846_976_u64),
        serde_json::json!(0),
        serde_json::json!(-3),
        serde_json::json!(1),
        serde_json::json!(9_007_199_254_740_991_u64),
    ];
    let rows: Vec<serde_json::Value> = prs
        .iter()
        .enumerate()
        .map(|(i, pr)| marked(&format!("2026-11-01T10-0{i}-00Z"), V, pr.clone()))
        .collect();
    index(&store, &rows);
    let got: Vec<Option<u64>> = read(&store, KEY, V).releases.iter().map(|r| r.pr).collect();
    assert_eq!(
        got,
        [
            None,
            None,
            None,
            None,
            None,
            Some(1),
            Some(9_007_199_254_740_991)
        ],
        "a string, a fraction, 2^60 (past 2^53), 0 and a negative are none"
    );
}

#[test]
fn the_offer_names_a_finished_release_review() {
    let home = tempfile::tempdir().unwrap();
    let store = home.path().join(".craft").join("runs");
    index(
        &store,
        &[marked("2026-11-01T11-00-00Z", V, serde_json::json!(41))],
    );
    let said = offer(&ctx(home.path(), "2026-11-02T08:00:00Z", &[]), KEY, V).unwrap();
    assert!(
        said.starts_with(
            "craft: a release's review (PR #41, craft 0.9.0) finished in this repository. The craft:retro skill reads where the minutes and tokens of craft 0.9.0's review runs went (`--version 0.9.0`) and what to change"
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

#[test]
fn the_offer_names_a_release_without_a_pr_and_since_the_last_retro() {
    let since = Since {
        last_retro: Some("2026-11-01T09-00-00Z".into()),
        ..Since::default()
    };
    let said = text(
        0,
        V,
        &since,
        Why::Release(row("2026-11-01T10-00-00Z", "Approve")),
    );
    assert!(
        said.starts_with("craft: a release's review finished in this repository since the last retro. The craft:retro skill reads where the minutes and tokens of the review runs went and what to change"),
        "{said}"
    );
}

/// The release is reviewed by the craft installed before it; the session start that follows runs
/// the release's own version (realm @nick/craft, node #763).
#[test]
fn a_release_reviewed_under_the_version_before_is_offered_until_a_retro_after_it() {
    let home = tempfile::tempdir().unwrap();
    let store = home.path().join(".craft").join("runs");
    let mut rows = vec![marked(
        "2026-11-01T11-00-00Z",
        "0.8.0",
        serde_json::json!(41),
    )];
    index(&store, &rows);
    let said = offer(&ctx(home.path(), "2026-11-02T08:00:00Z", &[]), KEY, V).unwrap();
    assert!(
        said.contains("a release's review (PR #41, craft 0.8.0)")
            && said.contains("(`--version 0.8.0`)"),
        "the version the release ran on, not the hook's: {said}"
    );
    rows.push(serde_json::json!({"ts": "2026-11-01T12-00-00Z", "kind": "retro", "name": "retro", "project": KEY}));
    index(&store, &rows);
    assert_eq!(
        offer(&ctx(home.path(), "2026-11-03T08:00:00Z", &[]), KEY, V),
        None,
        "the retro filed after it covers it"
    );
}

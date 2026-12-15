use craft_store::js::{Obj, parse};
use serde_json::json;

use super::{Seen, Sibling, compare, siblings, text};

fn record(run: &str, ts: &str, head: &str, prior: &str, ledger: &serde_json::Value) -> Obj {
    let r = json!({"project": "/p", "branch": "b", "head": head, "ts": ts, "cliRun": run,
                   "reReview": {"chained": !prior.is_empty(), "priorRun": prior, "priorRound": 1},
                   "ledger": ledger});
    parse(&r.to_string()).unwrap().as_obj().unwrap().clone()
}

fn row(file: &str, rule: &str, title: &str) -> serde_json::Value {
    json!({"file": file, "ruleId": rule, "title": title, "disposition": "open", "line": 1})
}

fn pairs_of(records: &[(&str, &Obj)]) -> Vec<Sibling> {
    let mut seen = Seen::default();
    for (id, r) in records {
        seen.see(id, r);
    }
    siblings(seen, &|id| (id == "r2").then_some(2.5))
}

#[test]
fn two_rounds_on_one_head_from_one_prior_compare_their_own_findings_by_ledger_identity() {
    let carried = row("p.rs", "R0", "carried from round one");
    let prior = record("/runs/r1", "0", "h0", "", &json!([carried]));
    let a = record(
        "/runs/r2",
        "1",
        "h",
        "/runs/r1",
        &json!([
            carried,
            row("a.rs", "R1", "unwrap on a user path panics"),
            row("b.rs", "R2", "leaks the handle"),
            {"file": "c.rs", "ruleId": "R3", "title": "gone", "disposition": "closed"}
        ]),
    );
    // The same defect worded otherwise is the same finding; a closed row is no finding; the row
    // both carry from round one is counted apart.
    let b = record(
        "/runs/r3",
        "2",
        "h",
        "/runs/r1",
        &json!([
            carried,
            row("a.rs", "R1", "a panic where the input is the user's"),
            row("d.rs", "R4", "new")
        ]),
    );
    let other_head = record("/runs/r4", "3", "h2", "/runs/r1", &json!([]));
    let other_prior = record("/runs/r5", "4", "h", "/runs/r9", &json!([]));
    let s = pairs_of(&[
        ("r1", &prior),
        ("r2", &a),
        ("r3", &b),
        ("r4", &other_head),
        ("r5", &other_prior),
    ]);
    assert_eq!(s.len(), 1, "{s:?}");
    assert_eq!((s[0].both, s[0].only_first, s[0].only_second), (1, 1, 1));
    assert_eq!(s[0].carried, Some((1, 1)));
    assert_eq!(
        (s[0].from_cost, s[0].to_cost),
        (Some(2.5), None),
        "the earlier first; no cost is unknown"
    );
    let said = text(&s[0]);
    assert!(
        said.starts_with("b (/p) siblings on h from round 1: findings in both 1"),
        "{said}"
    );
    assert!(
        said.contains("carried from the prior round 1 and 1"),
        "{said}"
    );
}

#[test]
fn without_the_prior_round_s_record_every_row_is_compared_and_said_so() {
    let a = record(
        "/runs/r2",
        "1",
        "h",
        "/runs/gone",
        &json!([row("a.rs", "R1", "x")]),
    );
    let b = record(
        "/runs/r3",
        "2",
        "h",
        "/runs/gone",
        &json!([row("a.rs", "R1", "x")]),
    );
    let s = pairs_of(&[("r2", &a), ("r3", &b)]);
    assert_eq!((s[0].both, s[0].carried), (1, None));
    assert!(text(&s[0]).contains("not in the store"));
}

#[test]
fn an_unchained_round_or_one_with_no_ledger_is_no_sibling() {
    let mut unchained = record("/runs/r2", "1", "h", "/runs/r1", &json!([]));
    unchained.set(
        "reReview",
        parse(r#"{"chained": false, "priorRun": "/runs/r1"}"#).unwrap(),
    );
    let mut bare = record("/runs/r3", "2", "h", "/runs/r1", &json!([]));
    drop(bare.remove("ledger"));
    let c = record("/runs/r4", "3", "h", "/runs/r1", &json!([]));
    assert!(pairs_of(&[("r2", &unchained), ("r3", &bare), ("r4", &c)]).is_empty());
}

#[test]
fn a_prior_named_by_a_relative_runs_directory_is_still_found() {
    let prior = record(
        "/home/u/.craft/runs/cli/r1",
        "0",
        "h0",
        "",
        &json!([row("p.rs", "R0", "c")]),
    );
    let a = record(
        "/x/r2",
        "1",
        "h",
        "runs/r1",
        &json!([row("p.rs", "R0", "c")]),
    );
    let b = record(
        "/x/r3",
        "2",
        "h",
        "runs/r1/",
        &json!([row("p.rs", "R0", "c")]),
    );
    let s = pairs_of(&[("r1", &prior), ("r2", &a), ("r3", &b)]);
    assert_eq!((s[0].both, s[0].carried), (0, Some((1, 1))), "{s:?}");
}

#[test]
fn a_chained_round_naming_no_head_is_no_sibling() {
    let a = record(
        "/x/r2",
        "1",
        "",
        "/runs/r1",
        &json!([row("a.rs", "R1", "x")]),
    );
    let b = record(
        "/x/r3",
        "2",
        "",
        "/runs/r1",
        &json!([row("a.rs", "R1", "x")]),
    );
    assert!(pairs_of(&[("r2", &a), ("r3", &b)]).is_empty());
}

#[test]
fn only_the_prior_s_own_row_is_carried_and_a_new_defect_of_its_rule_is_found() {
    let carried = row("p.rs", "R0", "carried from round one");
    let prior = record("/runs/r1", "0", "h0", "", &json!([carried]));
    // Each sibling carries the prior's row once and finds another of its rule there.
    let rows = json!([
        carried.clone(),
        carried,
        row("p.rs", "R0", "a second site of R0")
    ]);
    let a = record("/runs/r2", "1", "h", "/runs/r1", &rows);
    let b = record("/runs/r3", "2", "h", "/runs/r1", &rows);
    let s = pairs_of(&[("r1", &prior), ("r2", &a), ("r3", &b)]);
    assert_eq!(s[0].carried, Some((1, 1)), "{s:?}");
    assert_eq!((s[0].both, s[0].only_first, s[0].only_second), (2, 0, 0));
}

#[test]
fn one_host_answers_one_repeat_only() {
    let a = [row("a.rs", "R1", "x"), row("a.rs", "R1", "y")];
    let b = [row("a.rs", "R1", "z")];
    assert_eq!(compare(&a, &b), (1, 1, 0));
}

#[test]
fn another_project_s_run_of_the_same_name_is_no_sibling_s_prior() {
    let mut other = record(
        "/elsewhere/r1",
        "0",
        "h0",
        "",
        &json!([row("p.rs", "R0", "c")]),
    );
    other.set("project", craft_store::js::Js::str("/q"));
    let a = record(
        "/x/r2",
        "1",
        "h",
        "/runs/r1",
        &json!([row("p.rs", "R0", "c")]),
    );
    let b = record(
        "/x/r3",
        "2",
        "h",
        "/runs/r1",
        &json!([row("p.rs", "R0", "c")]),
    );
    let s = pairs_of(&[("r1", &other), ("r2", &a), ("r3", &b)]);
    assert_eq!((s[0].both, s[0].carried), (1, None), "{s:?}");
}

#[test]
fn a_partial_cost_is_no_sibling_s_cost() {
    let whole = parse(r#"{"total": 1000, "rule": "per-message", "source": "/runs/b"}"#).unwrap();
    let partial =
        parse(r#"{"total": 1000, "rule": "per-message", "source": "/runs/b", "skipped": 2}"#)
            .unwrap();
    assert_eq!(super::total(Some(&whole)), Some(1000.0));
    assert_eq!(super::total(Some(&partial)), None);
}

#[test]
fn rounds_chained_from_different_directories_of_one_name_are_no_siblings_and_find_their_own_prior()
{
    let rows = json!([row("p.rs", "R0", "c")]);
    let here = record("/runs/a/r1", "0", "h0", "", &rows);
    let there = record(
        "/runs/b/r1",
        "0",
        "h0",
        "",
        &json!([row("q.rs", "R1", "d")]),
    );
    let a = record("/x/r2", "1", "h", "/runs/a/r1", &rows);
    let b = record("/x/r3", "2", "h", "/runs/b/r1", &rows);
    let s = pairs_of(&[("r1", &here), ("r1b", &there), ("r2", &a), ("r3", &b)]);
    assert!(s.is_empty(), "different priors: {s:?}");
    let c = record("/x/r4", "3", "h", "/runs/a/r1/", &rows);
    let s = pairs_of(&[("r1", &here), ("r1b", &there), ("r2", &a), ("r4", &c)]);
    assert_eq!(
        (s.len(), s[0].carried),
        (1, Some((1, 1))),
        "its own prior: {s:?}"
    );
    let named = |dir: &str, ts: &str| record(dir, ts, "h", "runs/r1", &rows);
    let s = pairs_of(&[
        ("r1", &here),
        ("r1b", &there),
        ("r5", &named("/x/r5", "4")),
        ("r6", &named("/x/r6", "5")),
    ]);
    assert_eq!(
        (s.len(), s[0].carried),
        (1, None),
        "a name two runs share: {s:?}"
    );
}

#[cfg(unix)]
#[test]
fn an_absolute_prior_is_its_run_however_the_path_is_spelled() {
    let tmp = tempfile::tempdir().unwrap();
    let real = tmp.path().join("runs/r1");
    std::fs::create_dir_all(&real).unwrap();
    let link = tmp.path().join("linked");
    std::os::unix::fs::symlink(tmp.path().join("runs"), &link).unwrap();
    let rows = json!([row("p.rs", "R0", "c")]);
    let prior = record(&real.display().to_string(), "0", "h0", "", &rows);
    for (what, named) in [
        ("through a link", link.join("r1").display().to_string()),
        (
            "with `.` and `..`",
            format!("{}/./runs/../runs/r1/", tmp.path().display()),
        ),
    ] {
        let a = record("/x/r2", "1", "h", &named, &rows);
        let b = record("/x/r3", "2", "h", &real.display().to_string(), &rows);
        let s = pairs_of(&[("r1", &prior), ("r2", &a), ("r3", &b)]);
        assert_eq!(s.len(), 1, "{what}: one prior, so siblings: {s:?}");
        assert_eq!(s[0].carried, Some((1, 1)), "{what}: its prior found: {s:?}");
    }
    let gone = record("/gone/runs/./r1", "0", "h0", "", &rows);
    let a = record("/x/r2", "1", "h", "/gone/runs/r1//", &rows);
    let b = record("/x/r3", "2", "h", "/gone/x/../runs/r1", &rows);
    let s = pairs_of(&[("r1", &gone), ("r2", &a), ("r3", &b)]);
    assert_eq!(
        s[0].carried,
        Some((1, 1)),
        "a directory gone, read lexically: {s:?}"
    );
}

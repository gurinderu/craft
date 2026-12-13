use craft_store::js::{Js, Obj, parse};
use serde_json::json;

use super::{candidate, compare, siblings, text};

fn record(ts: &str, head: &str, prior: &str, ledger: &serde_json::Value) -> Obj {
    let r = json!({"project": "/p", "branch": "b", "head": head, "ts": ts,
                   "reReview": {"chained": true, "priorRun": prior, "priorRound": 1},
                   "ledger": ledger});
    parse(&r.to_string()).unwrap().as_obj().unwrap().clone()
}

fn row(file: &str, rule: &str, title: &str) -> serde_json::Value {
    json!({"file": file, "ruleId": rule, "title": title, "disposition": "open", "line": 1})
}

#[test]
fn two_rounds_on_one_head_from_one_prior_compare_by_ledger_identity_not_wording() {
    let a = record(
        "1",
        "h",
        "/runs/r1",
        &json!([
            row("a.rs", "R1", "unwrap on a user path panics"),
            row("b.rs", "R2", "leaks the handle"),
            {"file": "c.rs", "ruleId": "R3", "title": "gone", "disposition": "closed"}
        ]),
    );
    // The same defect worded otherwise is the same finding; a closed row is no finding.
    let b = record(
        "2",
        "h",
        "/runs/r1",
        &json!([
            row("a.rs", "R1", "a panic where the input is the user's"),
            row("d.rs", "R4", "new")
        ]),
    );
    let other_head = record("3", "h2", "/runs/r1", &json!([]));
    let other_prior = record("4", "h", "/runs/r9", &json!([]));
    let cands = [&a, &b, &other_head, &other_prior]
        .into_iter()
        .filter_map(|r| candidate(r, &Obj::new()))
        .collect();
    let s = siblings(cands);
    assert_eq!(s.len(), 1, "{s:?}");
    assert_eq!((s[0].both, s[0].only_first, s[0].only_second), (1, 1, 1));
    assert_eq!(
        (s[0].from_cost, s[0].to_cost),
        (None, None),
        "no cost is unknown"
    );
    let said = text(&s[0]);
    assert!(
        said.starts_with("b (/p) siblings on h from round 1: findings in both 1"),
        "{said}"
    );
}

#[test]
fn an_unchained_round_or_one_with_no_ledger_is_no_sibling() {
    let mut r = record("1", "h", "/runs/r1", &json!([]));
    r.set(
        "reReview",
        Js::Obj(Obj::new().with("chained", Js::Bool(false))),
    );
    assert!(candidate(&r, &Obj::new()).is_none());
    let mut r = record("1", "h", "/runs/r1", &json!([]));
    drop(r.remove("ledger"));
    assert!(candidate(&r, &Obj::new()).is_none());
}

#[test]
fn one_host_answers_one_repeat_only() {
    let a = [row("a.rs", "R1", "x"), row("a.rs", "R1", "y")];
    let b = [row("a.rs", "R1", "z")];
    assert_eq!(compare(&a, &b), (1, 1, 0));
}

//! A finding its verifiers judge test strength at correct code is held at Low after every floor and
//! raise, and holds no verdict; one naming wrong behaviour or a promise with no test keeps its
//! severity, and only a strict majority of the votes marks it.

use serde_json::{Value, json};

use super::MARK;
use crate::harm::{raise_path_floor, raise_weak_floor};
use crate::report::{markdown, verdict};
use crate::settle::{finalize, tier_from_votes};
use crate::state::{RunState, STATE_VERSION};

const HELD: &str = "held at Low from High: test strength at correct code";

fn finding(extra: &Value) -> Value {
    let mut f = json!({"severity": "Medium", "title": "t", "file": "src/a.rs", "line": 3,
                       "why": "w", "ruleId": "", "source": "tests", "harmLevel": "intent-unmet",
                       "harm": "callers get the old value"});
    if let (Some(o), Some(e)) = (f.as_object_mut(), extra.as_object()) {
        o.extend(e.clone());
    }
    f
}

/// A vote confirming the finding and its harm `level`, judging it test strength at correct code
/// when `strength`.
fn vote(strength: bool, level: &str) -> Value {
    json!({"refuted": false, "citedLineMatches": true, "reachable": true,
           "premiseSupported": true, "behaviourIntended": false, "narrowEdgeCase": false, "harmSupported": true,
           "confirmedHarmLevel": level, "testStrengthOnly": strength, "reason": "r"})
}

/// Two votes confirming the intent-unmet harm, both judging test strength at correct code or not.
fn both(strength: bool) -> [Option<Value>; 2] {
    let v = vote(strength, "intent-unmet");
    [Some(v.clone()), Some(v)]
}

fn settled(f: &Value, votes: &[Option<Value>]) -> Value {
    finalize(&tier_from_votes(f, votes))
}

fn why(f: &Value) -> &str {
    f["why"].as_str().unwrap_or("")
}

#[test]
fn a_test_strength_finding_a_verified_harm_raised_to_high_is_held_at_low_saying_why() {
    let f = finding(&json!({}));
    let out = settled(&f, &both(true));
    assert_eq!(out["tier"], "confirmed", "{out}");
    assert_eq!(out["severity"], "Low", "{out}");
    assert_eq!(out[MARK], true, "{out}");
    assert!(why(&out).contains("raised to High from Medium"), "{out}");
    assert!(why(&out).contains(HELD), "{out}");
    assert!(why(&out).contains("does not hold the verdict"), "{out}");
}

#[test]
fn a_marked_finding_already_at_low_is_left_without_a_hold_note() {
    let low = settled(&finding(&json!({"harmLevel": "text"})), &both(true));
    assert_eq!(low[MARK], true, "{low}");
    assert_eq!(low["severity"], "Low", "{low}");
    assert!(!why(&low).contains("held at Low"), "{low}");
}

#[test]
fn the_floors_do_not_lift_a_test_strength_finding_past_low() {
    let weak = raise_weak_floor(&finding(&json!({"severity": "Low", "harmLevel": "outage",
        "testGap": "weak-assertion", "regression": "the field is no longer applied"})));
    assert_eq!(
        weak["severity"], "Medium",
        "the weak-assertion floor raised it: {weak}"
    );
    let path = raise_path_floor(&finding(&json!({"severity": "Low", "source": "reconciler",
        "harmLevel": "outage", "deletionOrRecoveryPath": true, "testGap": null})));
    assert_eq!(
        path["severity"], "Medium",
        "the path floor raised it: {path}"
    );
    for f in [weak, path] {
        let out = settled(
            &f,
            &[Some(vote(true, "outage")), Some(vote(true, "outage"))],
        );
        assert_eq!(out["severity"], "Low", "{out}");
        assert!(why(&out).contains("held at Low from "), "{out}");
    }
}

#[test]
fn a_finding_its_verifiers_say_is_more_than_test_strength_keeps_its_severity() {
    let wrong =
        finding(&json!({"title": "the handler drops the field; its test asserts the drop"}));
    let out = settled(&wrong, &both(false));
    assert_eq!(out["severity"], "High", "{out}");
    assert!(out.get(MARK).is_none(), "{out}");
    assert!(!why(&out).contains("test strength"), "{out}");
}

#[test]
fn a_missing_test_is_never_held_whatever_its_votes_say() {
    let intent = finding(&json!({"testGap": "missing",
        "title": "the promised retry has no test at all"}));
    let out = settled(&intent, &both(true));
    assert_eq!(out["severity"], "Medium", "{out}");
    assert!(!why(&out).contains("held at Low"), "{out}");
    let sec = finding(&json!({"testGap": "missing", "harmLevel": "security",
        "title": "the authz boundary has no test at all"}));
    let v = vote(true, "security");
    let out = settled(&sec, &[Some(v.clone()), Some(v)]);
    assert_eq!(out["severity"], "High", "{out}");
    assert!(!why(&out).contains("held at Low"), "{out}");
}

#[test]
fn a_missing_test_merged_under_a_weak_assertion_base_is_never_held() {
    let missing = finding(&json!({"severity": "Medium", "testGap": "missing",
        "title": "the egress side has no test at all"}));
    let weak = finding(&json!({"severity": "High", "testGap": "weak-assertion",
        "regression": "egress stops applying the rule", "title": "the rule test asserts only the status"}));
    let (pool, _) = crate::dedup::merge(&[missing, weak], Some(&json!({"groups": [[0, 1]]})));
    let [merged] = pool.as_slice() else {
        panic!("one merged finding: {pool:?}");
    };
    assert_eq!(
        merged["testGap"], "weak-assertion",
        "the base is the worst: {merged}"
    );
    let out = settled(merged, &both(true));
    assert_eq!(out[MARK], true, "{out}");
    assert_ne!(out["severity"], "Low", "{out}");
    assert!(!why(&out).contains("held at Low"), "{out}");
    let (alone, _) = crate::dedup::merge(
        &[
            finding(&json!({"severity": "High", "testGap": "weak-assertion",
            "regression": "r", "title": "a"})),
            finding(&json!({"severity": "Medium", "title": "b", "line": 9})),
        ],
        Some(&json!({"groups": [[0, 1]]})),
    );
    assert_eq!(
        settled(&alone[0], &both(true))["severity"],
        "Low",
        "no missing member: {alone:?}"
    );
}

#[test]
fn a_finding_naming_a_security_or_data_loss_harm_is_never_held() {
    let mut rejects = vote(true, "none");
    rejects["harmSupported"] = json!(false);
    for level in ["security", "data-loss"] {
        let confirmed = finding(&json!({"harmLevel": level}));
        let claimed = finding(&json!({"severity": "High", "harmLevel": level}));
        let merged = finding(&json!({"severity": "High", "harmClaims": [
            {"harmLevel": "intent-unmet"}, {"harmLevel": level}]}));
        for (f, v) in [
            (confirmed, vote(true, level)),
            (claimed, rejects.clone()),
            (merged, rejects.clone()),
        ] {
            let out = settled(&f, &[Some(v.clone()), Some(v)]);
            assert_eq!(out[MARK], true, "{out}");
            assert_eq!(out["severity"], "High", "{out}");
            assert!(!why(&out).contains("held at Low"), "{out}");
        }
    }
}

#[test]
fn only_a_strict_majority_of_the_votes_marks_it() {
    let f = finding(&json!({}));
    let split = [
        &[
            Some(vote(true, "intent-unmet")),
            Some(vote(false, "intent-unmet")),
        ][..],
        &[
            Some(vote(true, "intent-unmet")),
            Some(vote(false, "intent-unmet")),
            Some(vote(false, "intent-unmet")),
        ],
    ];
    for votes in split {
        let out = settled(&f, votes);
        assert_eq!(out["severity"], "High", "{out}");
    }
    // An answer from before the field: no mark.
    let old = json!({"refuted": false, "citedLineMatches": true, "reachable": true,
                     "premiseSupported": true, "reason": "r"});
    assert_eq!(settled(&f, &[Some(old)])["severity"], "Medium");
}

#[test]
fn a_refuted_finding_is_not_marked_and_a_lens_cannot_mark_its_own() {
    let mut refutes = vote(true, "intent-unmet");
    refutes["refuted"] = json!(true);
    let out = tier_from_votes(
        &finding(&json!({})),
        &[Some(refutes.clone()), Some(refutes)],
    );
    assert_eq!(out["tier"], "refuted", "{out}");
    assert!(out.get(MARK).is_none(), "{out}");
    let claimed = finding(&json!({"severity": "High", MARK: true}));
    let out = settled(&claimed, &both(false));
    assert_eq!(out["severity"], "High", "{out}");
}

/// A finished run whose settled findings are `settled`, nothing missing.
fn run(settled: &[Value]) -> RunState {
    let mut s: RunState = serde_json::from_value(json!({
        "version": STATE_VERSION,
        "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false,
                 "files": ["src/a.rs"], "stat": "", "log": ""},
        "tracks": [{"profile": "general", "files": ["src/a.rs"]}], "uncovered": [], "light": false,
        "phase": "done", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": settled, "notes": [], "notRun": []
    }))
    .unwrap();
    s.gate = crate::gate::Gate::not_asked();
    s
}

#[test]
fn a_held_finding_holds_no_verdict_and_the_report_says_why_it_is_low() {
    let f = finding(&json!({}));
    let held = settled(&f, &both(true));
    let s = run(std::slice::from_ref(&held));
    let v = verdict(&s);
    assert_eq!(v, "Approve");
    assert!(markdown(&s, &v).contains(HELD), "{}", markdown(&s, &v));
    let kept = settled(&f, &both(false));
    assert_eq!(verdict(&run(&[kept])), "Block");
}

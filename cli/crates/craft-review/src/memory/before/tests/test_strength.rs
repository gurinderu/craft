//! A missing test set aside before verification and reopened by a later round reaches its
//! verifiers still a missing test, so the test-strength hold never takes it, whatever its votes say
//! (realm @nick/craft, node #986).

use serde_json::{Value, json};

use super::{before, decision, finding, repo};
use crate::rereview::{self, Chain, Fate, PriorFinding};
use crate::settle::{finalize, tier_from_votes};

/// `extra` on a Medium finding naming an intent-unmet harm, set aside unverified by a human's
/// decision in round 1, its row filed and read back, then reopened in round 2 when its adjudicator
/// finds it still there, and settled by two votes confirming that harm and judging it test strength
/// at correct code.
fn reopened_and_settled(extra: &Value) -> Value {
    let (t, head) = repo();
    let mut f = finding("Medium");
    let obj = f.as_object_mut().unwrap();
    obj.insert("harmLevel".into(), json!("intent-unmet"));
    obj.insert("harm".into(), json!("callers get 1"));
    obj.extend(extra.as_object().unwrap().clone());
    let (m, out) = before(
        t.path(),
        vec![decision(&head, true)],
        &[f],
        &Chain::default(),
    );
    assert!(out.kept.is_empty(), "set aside in round 1: {out:?}");
    let filed = serde_json::to_string(&m.ledger_rows()[0]).unwrap();
    let mut chain = Chain {
        priors: vec![PriorFinding {
            row: serde_json::from_str(&filed).unwrap(),
            fate: Fate::StillOpen,
            located: false,
            contradicts: None,
            downgraded_from: None,
        }],
        ..Chain::default()
    };
    let (found, _) = rereview::reverify(&mut chain);
    assert_eq!(found.len(), 1, "reopened in round 2: {found:?}");
    let vote = json!({"refuted": false, "citedLineMatches": true, "reachable": true,
        "premiseSupported": true, "behaviourIntended": false, "narrowEdgeCase": false, "harmSupported": true,
        "confirmedHarmLevel": "intent-unmet", "testStrengthOnly": true, "reason": "r"});
    finalize(&tier_from_votes(
        &found[0],
        &[Some(vote.clone()), Some(vote)],
    ))
}

#[test]
fn a_reopened_missing_test_is_never_held_whatever_its_votes_say() {
    for extra in [
        json!({"testGap": "missing"}),
        json!({"missingTestMerged": true}),
    ] {
        let out = reopened_and_settled(&extra);
        assert_eq!(out["tier"], "confirmed", "{extra}: {out}");
        assert_eq!(out["severity"], "High", "{extra}: {out}");
        assert!(
            !out["why"].as_str().unwrap_or("").contains("held at Low"),
            "{extra}: {out}"
        );
    }
    let held = reopened_and_settled(&json!({}));
    assert_eq!(
        held["severity"], "Low",
        "the same finding with no missing test: {held}"
    );
}

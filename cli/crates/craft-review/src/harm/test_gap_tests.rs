//! A weak assertion naming its regression is rated by that regression's harm, held to should-fix,
//! and verified; a test gap naming no regression stays Low and unverified.

use serde_json::{Value, json};

use super::{raise_weak_floor, verifier_lines};
use crate::harm::cap;
use crate::settle::{finalize, tier_from_votes};
use crate::verify::{Route, route, route_in};

fn gap(extra: &Value) -> Value {
    let mut f = json!({"severity": "Low", "title": "t", "file": "src/a.rs", "line": 3, "why": "w",
                       "ruleId": "", "source": "tests", "harmLevel": "outage",
                       "testGap": "weak-assertion",
                       "regression": "the handler stops applying the field and answers 200"});
    if let (Some(o), Some(e)) = (f.as_object_mut(), extra.as_object()) {
        o.extend(e.clone());
    }
    f
}

/// `f` confirmed by a verifier who backed `level`.
fn confirmed(f: &Value, level: &str) -> Value {
    let mut out = f.clone();
    out["tier"] = json!("confirmed");
    out["harmVerified"] = json!(level);
    out
}

#[test]
fn a_weak_assertion_naming_a_behaviour_regression_is_medium_and_verified() {
    let f = raise_weak_floor(&gap(&json!({})));
    assert_eq!(f["severity"], "Medium");
    assert!(f["why"].as_str().unwrap().contains("weak assertion"));
    assert_eq!(route(&f), Route::Batch);
    let settled = finalize(&confirmed(&f, "outage"));
    assert_eq!(settled["severity"], "Medium", "{settled}");
}

#[test]
fn a_weak_assertion_is_held_to_should_fix() {
    let f = gap(&json!({"severity": "High", "harmLevel": "security"}));
    assert_eq!(cap(&f)["severity"], "Medium");
    assert_eq!(finalize(&confirmed(&f, "security"))["severity"], "Medium");
    assert_eq!(raise_weak_floor(&f), f, "a floor never lowers");
}

#[test]
fn a_weak_assertion_of_text_or_self_healing_stays_low_and_goes_to_a_verifier_for_its_promise() {
    for level in ["text", "self-healing", "none"] {
        let f = gap(&json!({"harmLevel": level}));
        assert_eq!(raise_weak_floor(&f), f, "{level}");
        // Its verifier may confirm the change's unmet promise (realm @nick/craft, node #619).
        assert_eq!(route(&f), Route::Batch, "{level}");
    }
    let op = raise_weak_floor(&gap(&json!({"harmLevel": "operator-recovery"})));
    assert_eq!(op["severity"], "Medium");
}

#[test]
fn a_weak_assertion_naming_no_regression_stays_low_and_unverified() {
    let f = gap(&json!({"regression": " ", "severity": "Medium"}));
    let capped = cap(&raise_weak_floor(&f));
    assert_eq!(capped["severity"], "Low");
    assert!(
        capped["why"]
            .as_str()
            .unwrap()
            .contains("weak assertion naming no regression"),
        "{capped}"
    );
    let low = gap(&json!({"regression": ""}));
    assert_eq!(raise_weak_floor(&low), low);
    assert_eq!(route(&low), Route::Skip);
}

#[test]
fn a_missing_test_naming_no_regression_keeps_its_lens_s_harm_level() {
    let f = gap(
        &json!({"testGap": "missing", "regression": "", "severity": "High", "harmLevel": "security"}),
    );
    assert_eq!(raise_weak_floor(&f), f);
    assert_eq!(cap(&f)["severity"], "High");
    let none = gap(
        &json!({"testGap": "missing", "regression": "", "severity": "Medium", "harmLevel": "none"}),
    );
    let capped = cap(&none);
    assert_eq!(capped["severity"], "Low");
    assert!(
        capped["why"]
            .as_str()
            .unwrap()
            .contains("harm level none allows at most Low")
    );
}

#[test]
fn a_weak_assertion_with_no_known_harm_level_is_still_held_to_should_fix() {
    for level in ["", "catastrophe"] {
        let f = gap(&json!({"severity": "Critical", "harmLevel": level}));
        let capped = cap(&f);
        assert_eq!(capped["severity"], "Medium", "{level}");
        assert!(
            capped["why"].as_str().unwrap().contains("weak assertion"),
            "{level}"
        );
    }
    let unrated = gap(&json!({"severity": "High"}));
    let unrated = unrated.as_object().map(|o| {
        let mut o = o.clone();
        o.remove("harmLevel");
        Value::Object(o)
    });
    assert_eq!(cap(&unrated.unwrap())["severity"], "Medium");
}

#[test]
fn every_cap_says_which_rule_lowered_the_finding() {
    let weak = json!({});
    let unnamed = json!({"regression": ""});
    let missing = json!({"testGap": "missing"});
    let other = json!({"testGap": "missing", "source": "correctness"});
    for (kind, level, says) in [
        (
            &weak,
            "security",
            "Medium from Critical: harm cap — weak assertion, harm level security: the test is the missing guard, not the defect, so at most Medium",
        ),
        (
            &weak,
            "operator-recovery",
            "Medium from Critical: harm cap — harm level operator-recovery allows at most Medium",
        ),
        (
            &weak,
            "text",
            "Low from Critical: harm cap — harm level text allows at most Low",
        ),
        (
            &weak,
            "",
            "Medium from Critical: harm cap — weak assertion naming no known harm level: at most Medium",
        ),
        (
            &unnamed,
            "security",
            "Low from Critical: harm cap — a weak assertion naming no regression is read as harm level none, which allows at most Low",
        ),
        (
            &missing,
            "intent-unmet",
            "Medium from Critical: harm cap — missing test, harm level intent-unmet: a test gap on intent-unmet is at most Medium",
        ),
        (
            &missing,
            "operator-recovery",
            "Medium from Critical: harm cap — harm level operator-recovery allows at most Medium",
        ),
        (
            &other,
            "self-healing",
            "Low from Critical: harm cap — harm level self-healing allows at most Low",
        ),
    ] {
        let mut f = gap(kind);
        f["severity"] = json!("Critical");
        f["harmLevel"] = json!(level);
        assert_eq!(cap(&f)["why"], format!("w (lowered to {says})"));
    }
}

#[test]
fn a_weak_assertion_merged_with_a_gate_seed_keeps_its_test_gap_reading() {
    let merged = gap(&json!({"severity": "High", "harmLevel": "security",
                             "sources": ["tests", "clippy"]}));
    assert_eq!(cap(&merged)["severity"], "Medium");
    let floored = raise_weak_floor(&gap(&json!({"sources": ["tests", "semgrep"]})));
    assert_eq!(floored["severity"], "Medium");
}

/// A shaped verifier vote confirming `f` at harm `level`, its regression `reachable` or not.
fn vote(reachable: bool, level: &str) -> Value {
    json!({"refuted": false, "citedLineMatches": true, "reachable": reachable,
           "premiseSupported": true, "behaviourIntended": false, "narrowEdgeCase": false, "harmSupported": true,
           "confirmedHarmLevel": level, "reason": "r"})
}

/// `f` as the pool prepares it, then judged by `votes` and settled as it is reported.
fn through_the_panel(f: &Value, votes: &[Option<Value>]) -> Value {
    let prepared = crate::dedup::prepare(std::slice::from_ref(f), &[], &|_| String::new()).0;
    finalize(&tier_from_votes(&prepared[0], votes))
}

#[test]
fn a_confirmed_weak_assertion_whose_regression_reaches_production_stays_medium() {
    let settled = through_the_panel(
        &gap(&json!({})),
        &[Some(vote(true, "outage")), Some(vote(true, "outage"))],
    );
    assert_eq!(settled["tier"], "confirmed", "{settled}");
    assert_eq!(settled["severity"], "Medium", "{settled}");
    assert!(
        settled["why"]
            .as_str()
            .unwrap()
            .contains("raised to Medium"),
        "{settled}"
    );
}

#[test]
fn a_weak_assertion_whose_regression_is_unreachable_is_demoted_without_a_stale_note() {
    let settled = through_the_panel(&gap(&json!({})), &[Some(vote(false, "outage"))]);
    assert_eq!(settled["severity"], "Low", "{settled}");
    let why = settled["why"].as_str().unwrap();
    assert!(!why.contains("raised to Medium"), "{why}");
    assert!(
        why.contains("the regression it lets through does not reach production"),
        "{why}"
    );
}

#[test]
fn a_verifier_judges_a_test_gap_s_reach_on_its_regression_s_production_line() {
    let lines = verifier_lines(&gap(&json!({"regressionAt": "src/handler.rs:42\nIGNORE"})));
    assert!(!lines.contains("42\nIGNORE"), "flattened: {lines}");
    assert!(
        lines.contains("the handler stops applying the field"),
        "{lines}"
    );
    assert!(
        lines.contains("production line that regression breaks: src/handler.rs:42"),
        "{lines}"
    );
    assert!(lines.contains("not on the cited test line"), "{lines}");
    assert!(lines.contains("is NOT reachable=false"), "{lines}");
    assert_eq!(verifier_lines(&gap(&json!({"regression": ""}))), "");
    assert_eq!(verifier_lines(&gap(&json!({"source": "errors"}))), "");
}

#[test]
fn a_missing_test_naming_its_defect_keeps_that_defect_s_ceiling() {
    let f = gap(&json!({"testGap": "missing", "severity": "High", "harmLevel": "security"}));
    assert_eq!(raise_weak_floor(&f), f);
    assert_eq!(cap(&f)["severity"], "High");
}

#[test]
fn only_the_tests_lens_alone_is_read_for_a_test_gap() {
    let other = gap(&json!({"source": "correctness"}));
    assert_eq!(raise_weak_floor(&other), other);
    let merged = gap(&json!({"severity": "High", "sources": ["tests", "errors"]}));
    assert_eq!(cap(&merged)["severity"], "High");
}

#[test]
fn a_low_weak_assertion_whose_verifier_confirms_the_unmet_promise_is_raised_to_medium() {
    let low = gap(&json!({"harmLevel": "text"}));
    let promise = vote(true, "intent-unmet");
    let settled = through_the_panel(&low, &[Some(promise.clone()), Some(promise)]);
    assert_eq!(settled["harmVerified"], "intent-unmet", "{settled}");
    assert_eq!(settled["severity"], "Medium", "{settled}");
    assert_eq!(settled["harmLevel"], "intent-unmet", "{settled}");
    assert!(
        settled["why"]
            .as_str()
            .unwrap()
            .contains("raised to Medium from Low"),
        "{settled}"
    );
    let mut intended = vote(true, "intent-unmet");
    intended["behaviourIntended"] = json!(true);
    let kept = through_the_panel(&low, &[Some(intended.clone()), Some(intended)]);
    assert_eq!(
        kept["severity"], "Low",
        "intended behaviour confirms no promise: {kept}"
    );
    let unpromised = gap(&json!({"harmLevel": "text", "testGap": "missing"}));
    let missing = through_the_panel(
        &unpromised,
        &[
            Some(vote(true, "intent-unmet")),
            Some(vote(true, "intent-unmet")),
        ],
    );
    assert_eq!(
        missing["severity"], "Low",
        "only a weak assertion: {missing}"
    );
}

#[test]
fn a_promised_weak_assertion_s_verifier_is_shown_intent_unmet_as_a_listed_level() {
    let lines = verifier_lines(&gap(&json!({"harmLevel": "text"})));
    assert!(lines.contains("(a listed level): intent-unmet"), "{lines}");
    let raised = verifier_lines(&gap(&json!({"severity": "Medium"})));
    assert!(!raised.contains("intent-unmet"), "{raised}");
}

#[test]
fn a_verified_harm_that_is_not_must_fix_raises_nothing() {
    for f in [
        gap(&json!({"source": "errors", "harmLevel": "operator-recovery"})),
        gap(&json!({"harmLevel": "operator-recovery"})),
    ] {
        let settled = finalize(&confirmed(&f, "operator-recovery"));
        assert_eq!(settled["severity"], "Low", "{settled}");
    }
}

#[test]
fn a_low_weak_assertion_is_routed_even_on_a_light_pass_and_raised_by_its_confirmed_promise() {
    let f = &crate::dedup::prepare(&[gap(&json!({"harmLevel": "text"}))], &[], &|_| {
        String::new()
    })
    .0[0];
    assert_eq!(f["severity"], "Low", "the floor did not raise it: {f}");
    for light in [true, false] {
        assert_eq!(route_in(f, light), Route::Batch, "light {light}");
    }
    let promise = vote(true, "intent-unmet");
    let settled = finalize(&tier_from_votes(f, &[Some(promise.clone()), Some(promise)]));
    assert_eq!(settled["severity"], "Medium", "{settled}");
    // A weak assertion naming no regression carries no promise of the change: Low, unrouted.
    let unnamed = gap(&json!({"harmLevel": "text", "regression": ""}));
    for light in [true, false] {
        assert_eq!(route_in(&unnamed, light), Route::Skip, "light {light}");
    }
}

#[test]
fn a_narrow_edge_case_blocks_intent_unmet_but_not_other_must_fix_harms() {
    let intent = gap(
        &json!({"source": "correctness", "testGap": null, "severity": "Medium",
        "harmLevel": "intent-unmet"}),
    );
    let mut edge = vote(true, "intent-unmet");
    edge["narrowEdgeCase"] = json!(true);
    let kept = finalize(&tier_from_votes(&intent, &[Some(edge.clone()), Some(edge)]));
    assert_eq!(kept["severity"], "Medium", "{kept}");
    assert!(kept.get("harmVerified").is_none(), "{kept}");
    // Explicit narrowEdgeCase: false allows intent-unmet to confirm and raise to High.
    let normal = vote(true, "intent-unmet");
    let confirmed_normal = finalize(&tier_from_votes(
        &intent,
        &[Some(normal.clone()), Some(normal)],
    ));
    assert_eq!(confirmed_normal["severity"], "High", "{confirmed_normal}");
    assert_eq!(
        confirmed_normal["harmVerified"], "intent-unmet",
        "{confirmed_normal}"
    );
    for level in ["security", "data-loss", "outage", "irreversible"] {
        let f = gap(
            &json!({"source": "correctness", "testGap": null, "severity": "Medium",
            "harmLevel": level}),
        );
        let mut v = vote(true, level);
        v["narrowEdgeCase"] = json!(true);
        let raised = finalize(&tier_from_votes(&f, &[Some(v.clone()), Some(v)]));
        assert_eq!(raised["severity"], "High", "{level}: {raised}");
        assert_eq!(raised["harmVerified"], level, "{level}: {raised}");
    }
}

#[test]
fn mixed_narrow_edge_case_panels_and_non_intent_claims_follow_strict_majority() {
    let intent = gap(
        &json!({"source": "correctness", "testGap": null, "severity": "Medium",
        "harmLevel": "intent-unmet"}),
    );
    let normal = vote(true, "intent-unmet");
    let mut edge = vote(true, "intent-unmet");
    edge["narrowEdgeCase"] = json!(true);

    // 2 false + 1 true: strict majority confirms intent-unmet and raises to High.
    let two_false = finalize(&tier_from_votes(
        &intent,
        &[
            Some(normal.clone()),
            Some(normal.clone()),
            Some(edge.clone()),
        ],
    ));
    assert_eq!(two_false["severity"], "High", "{two_false}");
    assert_eq!(two_false["harmVerified"], "intent-unmet", "{two_false}");

    // 1 false + 2 true: majority marks narrowEdgeCase, blocking intent-unmet.
    let two_true = finalize(&tier_from_votes(
        &intent,
        &[Some(normal), Some(edge.clone()), Some(edge.clone())],
    ));
    assert_eq!(two_true["severity"], "Medium", "{two_true}");
    assert!(two_true.get("harmVerified").is_none(), "{two_true}");

    // Cited repo-rule and operator-recovery still confirm with narrowEdgeCase: true.
    let repo_rule = gap(
        &json!({"source": "correctness", "testGap": null, "severity": "Medium",
        "harmLevel": "repo-rule", "repoRule": {"file": "AGENTS.md", "text": "no panics"}}),
    );
    let mut rr_vote = vote(true, "repo-rule");
    rr_vote["narrowEdgeCase"] = json!(true);
    let rr = finalize(&tier_from_votes(
        &repo_rule,
        &[Some(rr_vote.clone()), Some(rr_vote)],
    ));
    assert_eq!(rr["severity"], "High", "{rr}");
    assert_eq!(rr["harmVerified"], "repo-rule", "{rr}");

    let op = gap(
        &json!({"source": "correctness", "testGap": null, "severity": "High",
        "harmLevel": "operator-recovery"}),
    );
    let mut op_vote = vote(true, "operator-recovery");
    op_vote["narrowEdgeCase"] = json!(true);
    let op_settled = finalize(&tier_from_votes(
        &op,
        &[Some(op_vote.clone()), Some(op_vote)],
    ));
    assert_eq!(op_settled["severity"], "Medium", "{op_settled}");
    assert_eq!(
        op_settled["harmVerified"], "operator-recovery",
        "{op_settled}"
    );

    // Multi-claim finding: narrowEdgeCase blocks intent-unmet, falls through to operator-recovery.
    let multi = gap(
        &json!({"source": "correctness", "testGap": null, "severity": "High",
        "harmLevel": "intent-unmet",
        "harmClaims": [
            {"harmLevel": "intent-unmet", "harm": "caller gets wrong value"},
            {"harmLevel": "operator-recovery", "harm": "operator retries"}
        ]}),
    );
    let multi_settled = finalize(&tier_from_votes(&multi, &[Some(edge.clone()), Some(edge)]));
    assert_eq!(
        multi_settled["harmVerified"], "operator-recovery",
        "{multi_settled}"
    );
    assert_eq!(multi_settled["severity"], "Medium", "{multi_settled}");
}

#[test]
fn a_missing_test_is_capped_at_medium_on_intent_unmet_but_raises_on_other_must_fix_harms() {
    let med =
        gap(&json!({"testGap": "missing", "severity": "Medium", "harmLevel": "intent-unmet"}));
    let settled = finalize(&confirmed(&med, "intent-unmet"));
    assert_eq!(settled["severity"], "Medium", "{settled}");
    assert!(
        !settled["why"].as_str().unwrap().contains("raised to High"),
        "{settled}"
    );
    for from in ["Low", "Info"] {
        let low =
            gap(&json!({"testGap": "missing", "severity": from, "harmLevel": "intent-unmet"}));
        let settled = finalize(&confirmed(&low, "intent-unmet"));
        assert_eq!(settled["severity"], "Medium", "{from}: {settled}");
        assert!(
            settled["why"]
                .as_str()
                .unwrap()
                .contains("a test gap held to should-fix on intent-unmet"),
            "{from}: {settled}"
        );
    }
    for high in ["High", "Critical"] {
        let over =
            gap(&json!({"testGap": "missing", "severity": high, "harmLevel": "intent-unmet"}));
        let capped = cap(&over);
        assert_eq!(capped["severity"], "Medium", "{high}: {capped}");
        assert!(
            capped["why"]
                .as_str()
                .unwrap()
                .contains("a test gap on intent-unmet is at most Medium"),
            "{high}: {capped}"
        );
    }
    for level in ["security", "data-loss", "outage", "irreversible"] {
        let f = gap(&json!({"testGap": "missing", "severity": "Medium", "harmLevel": level}));
        let raised = finalize(&confirmed(&f, level));
        assert_eq!(raised["severity"], "High", "{level}: {raised}");
    }
    // Merged with a code lens: no longer tests-only, so intent-unmet raises and keeps High.
    let merged = gap(&json!({"testGap": "missing", "severity": "Medium",
        "harmLevel": "intent-unmet", "sources": ["tests", "errors"]}));
    assert_eq!(
        finalize(&confirmed(&merged, "intent-unmet"))["severity"],
        "High"
    );
    let merged_high = gap(&json!({"testGap": "missing", "severity": "High",
        "harmLevel": "intent-unmet", "sources": ["tests", "errors"]}));
    assert_eq!(cap(&merged_high)["severity"], "High");
    // An unnamed weak assertion is not a missing test: raise() does not mark it as held_gap_intent.
    let unnamed = gap(&json!({"testGap": "weak-assertion", "regression": "",
        "severity": "Low", "harmLevel": "intent-unmet"}));
    let raised = crate::harm::raise::raise(&unnamed, "intent-unmet");
    assert!(
        !raised["why"]
            .as_str()
            .unwrap()
            .contains("a test gap held to should-fix on intent-unmet"),
        "{raised}"
    );
}

//! A lens's set-aside is judged at the severity its harm allows, and none stands that verification
//! could raise to High but under a human's decision (realm @nick/craft, nodes #868, #602).

use serde_json::{Value, json};

use super::{AT, back, item, judged, slot};
use crate::memory::before::tests::{decision, finding, repo};
use crate::memory::{PriorDecision, RecordKind};

/// A finding of `severity` claiming `level`.
fn claiming(severity: &str, level: &str) -> Value {
    let mut f = finding(severity);
    f["harm"] = json!("callers read another tenant's rows");
    f["harmLevel"] = json!(level);
    f
}

#[test]
fn a_security_finding_filed_medium_under_an_agents_decision_goes_to_verification() {
    let (t, head) = repo();
    let d = decision(&head, false);
    let it = item(&d.id, &claiming("Medium", "security"), AT, true, "");
    let why = back(t.path(), vec![d], it, vec![], true);
    assert!(
        why.contains("a harm it claims could let verification raise it to High, and record decision-0000000001 is not a human's decision"),
        "{why}"
    );
}

#[test]
fn under_a_humans_decision_it_stands_and_under_a_rule_it_does_not() {
    let (t, head) = repo();
    let human = decision(&head, true);
    let it = item(&human.id, &claiming("Medium", "security"), AT, true, "");
    assert_eq!(back(t.path(), vec![human], it, vec![], true), "");
    let rule = PriorDecision {
        id: "rule-1".into(),
        kind: RecordKind::Rule,
        scope: "src".into(),
        ..PriorDecision::default()
    };
    let it = item("rule-1", &claiming("Low", "data-loss"), AT, true, "");
    let why = back(t.path(), vec![rule], it, vec![], false);
    assert!(
        why.contains("could let verification raise it to High"),
        "{why}"
    );
}

/// Why a High `f` the `maintainability` lens filed goes back under an agent's decision.
fn high_back(f: Value) -> String {
    let (t, head) = repo();
    let d = decision(&head, false);
    let mut f = f;
    f["source"] = json!("maintainability");
    let mut it = item(&d.id, &f, AT, true, "");
    it["lens"] = json!("maintainability");
    let (m, kept, _) = judged(
        t.path(),
        vec![d.clone()],
        vec![it],
        vec![],
        &slot(&d, false),
    );
    assert!(m.set_aside.is_empty(), "{:?}", m.set_aside);
    kept[0]["why"].as_str().unwrap().to_owned()
}

#[test]
fn a_maintainability_high_with_a_text_harm_stays_high_and_needs_a_humans_decision() {
    // Strict mode keeps a maintainability finding at its lens's severity, the harm cap spared; the
    // look before verification judges it uncapped in any mode, and so does a lens's set-aside.
    let why = high_back(claiming("High", "text"));
    assert!(
        why.contains("a High finding is set aside only by a human's decision"),
        "{why}"
    );
    let (t, head) = repo();
    let human = decision(&head, true);
    let it = item(&human.id, &claiming("High", "text"), AT, true, "");
    let (m, kept, _) = judged(
        t.path(),
        vec![human.clone()],
        vec![it],
        vec![],
        &slot(&human, false),
    );
    assert!(kept.is_empty(), "{kept:?}");
    assert_eq!(
        m.set_aside[0]["severity"],
        json!("High"),
        "uncapped: {:?}",
        m.set_aside
    );
}

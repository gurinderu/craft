use serde_json::json;

use super::{AT, back, item, judged, slot};
use crate::memory::before::tests::{decision, finding, repo};
use crate::memory::{PriorDecision, RecordKind};

#[test]
fn another_lens_raising_it_against_the_record_wins_and_a_repeat_is_left_out() {
    let (t, head) = repo();
    let d = decision(&head, false);
    let mut raised = finding("Medium");
    raised["line"] = json!(5);
    raised["title"] = json!("the guard is gone");
    raised["againstRecord"] = json!({"record": d.id, "why": "a.rs:3 changed"});
    let it = item(&d.id, &finding("Medium"), AT, true, "");
    let why = back(
        t.path(),
        vec![d.clone()],
        it.clone(),
        vec![raised.clone()],
        true,
    );
    assert!(
        why.contains("another lens raised it against record decision-0000000001 — raising wins"),
        "{why}"
    );
    raised["line"] = json!(9);
    assert_eq!(
        back(t.path(), vec![d.clone()], it.clone(), vec![raised], true),
        ""
    );
    let s = slot(&d, true);
    let (m, kept, notes) = judged(
        t.path(),
        vec![d],
        vec![it.clone(), it],
        vec![finding("Low")],
        &s,
    );
    assert_eq!((m.set_aside.len(), kept.len()), (0, 1), "{kept:?}");
    assert!(notes[0].ends_with("0 set aside on a checked ground, 0 sent back to verification, 2 already among the findings"), "{notes:?}");
}

#[test]
fn an_intent_the_history_cannot_show_sets_nothing_aside_and_asks_the_owner() {
    let (t, head) = repo();
    let d = decision(&head, false);
    let it = item(
        &d.id,
        &finding("Medium"),
        AT,
        true,
        "the flag stays off until the release",
    );
    let s = slot(&d, false);
    let (m, kept, _) = judged(
        t.path(),
        vec![d.clone()],
        vec![it.clone(), it.clone()],
        vec![],
        &s,
    );
    assert!(m.set_aside.is_empty());
    let owner = "record decision-0000000001 rests on an intent the history cannot show — owner: confirm, or re-record with `Links:`";
    assert_eq!(m.owner_questions, [owner]);
    assert!(
        kept[0]["why"].as_str().unwrap().ends_with(owner),
        "{kept:?}"
    );
    assert_eq!(back(t.path(), vec![d], it, vec![], true), "");
}

#[test]
fn a_rule_covers_a_medium_of_its_scope_and_never_a_high() {
    let (t, _) = repo();
    let r = PriorDecision {
        id: "rule-1".into(),
        kind: RecordKind::Rule,
        title: "returning 1 is the convention".into(),
        scope: "src".into(),
        ..PriorDecision::default()
    };
    let s = slot(&r, false);
    let (m, _, _) = judged(
        t.path(),
        vec![r.clone()],
        vec![item("rule-1", &finding("Medium"), AT, true, "")],
        vec![],
        &s,
    );
    assert_eq!(
        (&m.set_aside[0]["priorKind"], &m.set_aside[0]["priorTier"]),
        (&json!("rule"), &json!("skipped"))
    );
    assert_eq!(m.ledger_rows()[0].disposition, "covered");
    let high = back(
        t.path(),
        vec![r.clone()],
        item("rule-1", &finding("High"), AT, true, ""),
        vec![],
        false,
    );
    assert!(
        high.contains("never set aside by a lens on a rule"),
        "{high}"
    );
    let mut outside = finding("Low");
    outside["file"] = json!("docs/a.md");
    let far = back(
        t.path(),
        vec![r.clone()],
        item("rule-1", &outside, AT, true, ""),
        vec![],
        false,
    );
    assert!(
        far.contains("its file `docs/a.md` lies outside record rule-1's scope `src`"),
        "{far}"
    );
    let other_lens = PriorDecision {
        lens: "security".into(),
        ..r
    };
    let it = item("rule-1", &finding("Medium"), AT, true, "");
    let lens = back(t.path(), vec![other_lens], it, vec![], false);
    assert!(
        lens.contains("outside rule rule-1's scope or lens"),
        "{lens}"
    );
}

use serde_json::json;

use super::{before, decision, finding, repo};
use crate::ledger::LedgerRow;
use crate::rereview::{Chain, Fate, PriorFinding};

#[test]
fn a_repeat_of_a_live_prior_is_left_to_be_folded_into_it() {
    let (t, head) = repo();
    let mut chain = Chain::default();
    chain.priors.push(PriorFinding {
        row: LedgerRow::open(
            &json!({"file": "src/a.rs", "title": "f returns 1, not 0", "tier": "confirmed"}),
        ),
        fate: Fate::StillOpen,
        located: false,
        contradicts: None,
        downgraded_from: None,
    });
    let (m, out) = before(
        t.path(),
        vec![decision(&head, true)],
        &[finding("Medium")],
        &chain,
    );
    assert!(m.set_aside.is_empty() && out.kept.len() == 1);
    chain.priors[0].fate = Fate::Resolved;
    let (m, _) = before(
        t.path(),
        vec![decision(&head, true)],
        &[finding("Medium")],
        &chain,
    );
    assert_eq!(m.set_aside.len(), 1, "a resolved prior hosts nothing");
}

#[test]
fn a_live_repeat_takes_no_plan_from_a_later_finding() {
    let (t, head) = repo();
    let mut repeat = finding("Medium");
    repeat["file"] = json!("src/b.rs");
    let mut chain = Chain::default();
    chain.priors.push(PriorFinding {
        row: LedgerRow::open(&json!({"file": "src/b.rs", "title": "f returns 1, not 0",
                                     "tier": "confirmed"})),
        fate: Fate::StillOpen,
        located: false,
        contradicts: None,
        downgraded_from: None,
    });
    let (m, out) = before(
        t.path(),
        vec![decision(&head, true)],
        &[repeat.clone(), finding("Medium")],
        &chain,
    );
    assert_eq!(out.kept, [repeat], "the repeat is left to the fold");
    assert_eq!(m.set_aside.len(), 1, "{out:?}");
    assert_eq!(m.set_aside[0]["file"], json!("src/a.rs"));
    assert_eq!(
        m.set_aside[0]["priorDecision"],
        json!("decision-0000000001")
    );
}

#[test]
fn findings_keep_their_order_around_those_set_aside() {
    let (t, head) = repo();
    let mut other = finding("Medium");
    other["file"] = json!("src/b.rs");
    let mut third = other.clone();
    third["title"] = json!("third");
    let (_, out) = before(
        t.path(),
        vec![decision(&head, true)],
        &[other.clone(), finding("Medium"), third.clone()],
        &Chain::default(),
    );
    assert_eq!(out.kept, [other, third]);
}

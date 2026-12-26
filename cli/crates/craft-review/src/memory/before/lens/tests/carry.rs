//! A cover a lens's set-aside gave under a rule is named under that rule, but the next round of
//! the branch does not carry it as a ruling of the rule judge (realm @nick/craft, nodes #868, #874).

use super::{AT, item, judged, slot};
use crate::memory::before::tests::{finding, repo};
use crate::memory::{Memory, PriorDecision, RecordKind};
use crate::rereview::{Chain, Fate, PriorFinding};

fn rule() -> PriorDecision {
    PriorDecision {
        id: "rule-1".into(),
        kind: RecordKind::Rule,
        title: "returning 1 is the convention".into(),
        scope: "src".into(),
        ..PriorDecision::default()
    }
}

#[test]
fn a_lens_cover_under_a_rule_is_let_go_by_the_next_round() {
    let (t, _) = repo();
    let r = rule();
    let it = item("rule-1", &finding("Medium"), AT, true, "");
    let (m, _, _) = judged(
        t.path(),
        vec![r.clone()],
        vec![it],
        vec![],
        &slot(&r, false),
    );
    let aside = &m.set_aside[0];
    assert_eq!(aside["coveredBy"], "rule-1", "{aside}");
    assert!(aside.get("ruleBasis").is_none(), "{aside}");
    let row = m.ledger_rows().remove(0);
    assert_eq!(
        (row.disposition.as_str(), row.rule_basis.as_str()),
        ("covered", "")
    );
    let mut chain = Chain::default();
    chain.priors.push(PriorFinding {
        row,
        fate: Fate::Covered,
        located: false,
        contradicts: None,
        downgraded_from: None,
    });
    let mut next = Memory {
        decisions: vec![r],
        ..Memory::default()
    };
    let notes = next.hold_covered(&mut chain);
    assert_eq!(chain.priors[0].fate, Fate::StillOpen, "{notes:?}");
    assert!(next.set_aside.is_empty());
    assert!(notes[0].contains("no longer holds"), "{notes:?}");
}

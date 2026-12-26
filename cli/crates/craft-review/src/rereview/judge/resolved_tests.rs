use serde_json::json;

use super::fate_of;
use crate::absorbed::base_why;
use crate::ledger::LedgerRow;
use crate::rereview::{Fate, resolved_note};

fn row() -> LedgerRow {
    LedgerRow {
        why: "it breaks".into(),
        ..LedgerRow::default()
    }
}

/// The adjudicator's note on a prior it judged resolved is kept, after a mark the next round's
/// rationale drops; a resolved prior with no note keeps its rationale as it was (realm
/// @nick/craft, node #982).
#[test]
fn a_resolved_prior_keeps_its_adjudicators_note() {
    let said = |note: &str| json!({"status": "resolved", "note": note, "attack": ""});
    let (fate, why, downgrade) = fate_of(&row(), Some(&said("the guard now returns early")));
    assert_eq!(fate, Fate::Resolved);
    assert_eq!(why, "it breaks — resolved: the guard now returns early");
    assert_eq!(downgrade, None);
    assert_eq!(resolved_note(&why), Some("the guard now returns early"));
    assert_eq!(base_why(&why), "it breaks");
    let (fate, why, downgrade) = fate_of(&row(), Some(&said("")));
    assert_eq!(
        (fate, why.as_str(), downgrade),
        (Fate::Resolved, "it breaks", None)
    );
    assert_eq!(resolved_note(&why), None);
}

/// A prior that carries an earlier round's resolved note — reopened by a round that did not finish
/// — keeps none of it when this round finds it still open, or resolves it with no note of its own:
/// the note is never credited to this round (realm @nick/craft, node #982).
#[test]
fn an_earlier_rounds_resolved_note_is_never_carried_as_this_rounds() {
    let stale = LedgerRow {
        why: "it breaks — resolved: the guard returns early".into(),
        ..LedgerRow::default()
    };
    let said = |status: &str| json!({"status": status, "note": "", "attack": ""});
    let (fate, why, downgrade) = fate_of(&stale, Some(&said("still-open")));
    assert_eq!(
        (fate, why.as_str(), downgrade),
        (Fate::StillOpen, "it breaks", None)
    );
    let (fate, why, downgrade) = fate_of(&stale, Some(&said("resolved")));
    assert_eq!(
        (fate, why.as_str(), downgrade),
        (Fate::Resolved, "it breaks", None)
    );
    assert_eq!(resolved_note(&why), None);
}

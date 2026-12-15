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
    let (fate, why) = fate_of(&row(), Some(&said("the guard now returns early")));
    assert_eq!(fate, Fate::Resolved);
    assert_eq!(why, "it breaks — resolved: the guard now returns early");
    assert_eq!(resolved_note(&why), Some("the guard now returns early"));
    assert_eq!(base_why(&why), "it breaks");
    let (fate, why) = fate_of(&row(), Some(&said("")));
    assert_eq!((fate, why.as_str()), (Fate::Resolved, "it breaks"));
    assert_eq!(resolved_note(&why), None);
}

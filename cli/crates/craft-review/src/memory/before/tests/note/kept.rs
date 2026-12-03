//! Where the note a finding's record appended is no longer there to take out, its rationale reaches
//! the verifier as it is: no round's mark is lost (realm @nick/craft, node #847).

use super::{decided, marked, reopened};
use crate::ledger::LedgerRow;

#[test]
fn a_note_a_later_round_cut_into_stays_whole_with_every_mark() {
    let row = decided("1 is intended — fix incomplete in the old code");
    for mark in [" — fix incomplete: y", " (reopened: z (decision x))"] {
        let why = marked(&row.why, &[mark]);
        assert_eq!(why, format!("w · REJECTED BEFORE: 1 is intended{mark}"));
        assert_eq!(reopened(row.clone(), &[mark]), why, "no mark lost");
    }
}

#[test]
fn a_row_naming_no_note_keeps_its_rationale_as_it_is() {
    let why = "w · REJECTED BEFORE: r (decision d)";
    let row: LedgerRow = serde_json::from_value(serde_json::json!(
        {"file": "src/a.rs", "line": 3, "title": "t", "tier": "skipped", "why": why}
    ))
    .unwrap();
    let marks = [" (reopened: z)"];
    assert_eq!(reopened(row, &marks), marked(why, &marks));
}

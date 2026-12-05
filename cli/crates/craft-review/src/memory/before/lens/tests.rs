use std::path::Path;

use serde_json::{Value, json};

use super::super::tests::{decision, finding, repo};
use crate::memory::history::History;
use crate::memory::{Memory, PriorDecision, Slot, SlotRecord};

mod carry;
mod gates;
mod handed;
mod harm;
mod raised;
mod report;
mod stores;
mod take;

/// A lens's set-aside of `f` on record `id`, its ground checked at `at` and holding when `holds`,
/// claiming `intent`, its lens's prompt having shown that record.
pub(super) fn item(id: &str, f: &Value, at: &str, holds: bool, intent: &str) -> Value {
    json!({"record": id, "finding": f, "groundCheckedAt": at, "groundHolds": holds, "lens": "errors",
           "shownRecords": [id],
           "intent": {"claim": intent, "checkedAgainst": if intent.is_empty() { "" } else { "History: …" }}})
}

/// The slot holding `d`, its history `known` or not.
pub(super) fn slot(d: &PriorDecision, known: bool) -> Slot {
    let history = History {
        known,
        line: "History: PR #5 merged 2026-05-02, in no tag; scope unchanged since the merge".into(),
    };
    Slot {
        records: vec![SlotRecord {
            id: d.id.clone(),
            history,
            ..SlotRecord::default()
        }],
    }
}

/// The lenses' `items` judged with `records` in `dir`, `kept` the findings going on; the memory,
/// what goes on and the notes.
pub(super) fn judged(
    dir: &Path,
    records: Vec<PriorDecision>,
    items: Vec<Value>,
    kept: Vec<Value>,
    slot: &Slot,
) -> (Memory, Vec<Value>, Vec<String>) {
    let mut m = Memory {
        decisions: records,
        lens_aside: items,
        ..Memory::default()
    };
    let mut kept = kept;
    let notes = m.lens_set_aside(dir, &mut kept, slot);
    (m, kept, notes)
}

const AT: &str = "src/a.rs:3 returns the intended 1";

#[test]
fn a_set_aside_on_a_checked_ground_the_record_allows_leaves_as_skipped_naming_its_lens() {
    let (tmp, head) = repo();
    let rec = decision(&head, false);
    let handed = slot(&rec, false);
    let (m, kept, notes) = judged(
        tmp.path(),
        vec![rec.clone()],
        vec![item(&rec.id, &finding("Medium"), AT, true, "")],
        vec![],
        &handed,
    );
    assert!(kept.is_empty(), "{kept:?}");
    let g = &m.set_aside[0];
    assert_eq!(
        (&g["priorTier"], &g["priorDecision"]),
        (&json!("skipped"), &json!(rec.id))
    );
    assert_eq!(g["lensAside"]["groundCheckedAt"], json!(AT));
    let why = g["verifySkipped"].as_str().unwrap();
    assert!(why.starts_with("set aside by the errors lens on record decision-0000000001's ground, checked at src/a.rs:3"), "{why}");
    let row = &m.ledger_rows()[0];
    assert_eq!(
        (row.disposition.as_str(), row.tier.as_str()),
        ("rejected", "skipped")
    );
    assert_eq!(
        notes,
        [
            "lens set-asides: 1 given, 1 set aside on a checked ground, 0 sent back to verification, 0 already among the findings"
        ]
    );
    assert!(m.lens_aside.is_empty());
}

/// What one gate does to the Medium set-aside `it` against `records`: why it went back, '' when
/// it stood.
pub(super) fn back(
    dir: &Path,
    records: Vec<PriorDecision>,
    it: Value,
    kept: Vec<Value>,
    known: bool,
) -> String {
    let s = slot(&records[0], known);
    let (m, out, _) = judged(dir, records, vec![it], kept, &s);
    if !m.set_aside.is_empty() {
        return String::new();
    }
    let f = out.last().unwrap();
    assert_eq!(f["source"], json!("errors"), "{f}");
    let why = f["why"].as_str().unwrap().to_owned();
    // Only an intent the history cannot show is a question for the owner.
    let asks = why.contains("rests on an intent the history cannot show");
    assert_eq!(m.owner_questions.is_empty(), !asks, "{why}");
    why
}

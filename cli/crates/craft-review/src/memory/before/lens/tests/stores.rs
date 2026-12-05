//! A record is known to a lens's set-aside, and to a finding raised against it, by the store's own
//! id as by its own.

use serde_json::json;

use super::{AT, back, item};
use crate::memory::PriorDecision;
use crate::memory::before::tests::{decision, finding, repo};

/// The decision of `head`, the store knowing it as `store-7`.
fn stored(head: &str) -> PriorDecision {
    PriorDecision {
        stores: vec!["store-7".into()],
        ..decision(head, false)
    }
}

#[test]
fn a_set_aside_naming_the_stores_id_stands_as_one_naming_the_records() {
    let (t, head) = repo();
    let d = stored(&head);
    let mut it = item("store-7", &finding("Medium"), AT, true, "");
    // Its prompt showed the record under its own id.
    it["shownRecords"] = json!([d.id]);
    assert_eq!(back(t.path(), vec![d], it, vec![], true), "");
}

#[test]
fn a_finding_raised_against_the_stores_id_wins_over_the_set_aside() {
    let (t, head) = repo();
    let d = stored(&head);
    let mut raised = finding("Medium");
    raised["title"] = json!("the guard is gone");
    raised["againstRecord"] = json!({"record": "store-7", "why": "a.rs:3 changed"});
    let it = item(&d.id, &finding("Medium"), AT, true, "");
    let why = back(t.path(), vec![d], it, vec![raised], true);
    assert!(why.contains("raising wins"), "{why}");
}

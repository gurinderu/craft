//! A lens's set-aside stands only on a record the lenses were handed, over a finding in its scope
//! (realm @nick/craft, nodes #874, #230).

use serde_json::json;

use super::{AT, back, item, judged};
use crate::memory::before::tests::{decision, finding, repo};
use crate::memory::{Memory, PriorDecision, Slot};

#[test]
fn a_finding_outside_the_records_scope_goes_back_saying_so() {
    let (t, head) = repo();
    let d = decision(&head, true);
    let mut elsewhere = finding("Medium");
    elsewhere["file"] = json!("src/b.rs");
    let why = back(
        t.path(),
        vec![d.clone()],
        item(&d.id, &elsewhere, AT, true, ""),
        vec![],
        true,
    );
    assert!(
        why.contains(
            "its file `src/b.rs` lies outside record decision-0000000001's scope `src/a.rs`"
        ),
        "{why}"
    );
}

#[test]
fn a_record_the_lenses_were_not_handed_goes_back_saying_so() {
    let (t, head) = repo();
    let d = decision(&head, true);
    let it = item(&d.id, &finding("Medium"), AT, true, "");
    let (m, kept, _) = judged(t.path(), vec![d], vec![it], vec![], &Slot::default());
    assert!(m.set_aside.is_empty());
    let why = kept[0]["why"].as_str().unwrap();
    assert!(
        why.contains("record decision-0000000001 was not handed to the lenses"),
        "{why}"
    );
}

#[test]
fn a_superseded_record_is_not_handed_and_sets_nothing_aside() {
    let (t, head) = repo();
    let old = decision(&head, true);
    let newer = PriorDecision {
        id: "decision-0000000002".into(),
        supersedes: vec![old.id.clone()],
        ..decision(&head, true)
    };
    let records = vec![old.clone(), newer];
    let handed = Memory {
        decisions: records.clone(),
        ..Memory::default()
    }
    .slot(t.path(), &["src/a.rs".into()]);
    assert!(handed.record(&old.id).is_none(), "{handed:?}");
    let it = item(&old.id, &finding("Medium"), AT, true, "");
    let (m, kept, _) = judged(t.path(), records, vec![it], vec![], &handed);
    assert!(m.set_aside.is_empty());
    assert!(
        kept[0]["why"].as_str().unwrap().contains("was not handed"),
        "{kept:?}"
    );
}

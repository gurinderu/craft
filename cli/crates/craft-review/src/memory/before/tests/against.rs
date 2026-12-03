//! A finding a lens raised against a record is set aside by no step of the memory (realm
//! @nick/craft, nodes #874, #230).

use serde_json::{Value, json};

use super::rules::{lint, look, rule};
use super::{before, decision, finding, repo};
use crate::memory::Memory;
use crate::rereview::Chain;

fn against(mut f: Value, id: &str) -> Value {
    f["againstRecord"] = json!({"record": id, "why": "the ground at src/a.rs:3 is gone"});
    f
}

#[test]
fn the_sieve_before_verification_passes_it_on() {
    let (t, head) = repo();
    let d = decision(&head, true);
    let f = against(finding("Medium"), &d.id);
    let (m, out) = before(
        t.path(),
        vec![d],
        std::slice::from_ref(&f),
        &Chain::default(),
    );
    assert_eq!((out.kept, m.set_aside.len()), (vec![f], 0));
    let tool = against(lint("clippy::unwrap_used"), "rule-0000000001");
    let (m, kept) = look(vec![rule()], &tool, &Chain::default());
    assert_eq!((kept, m.set_aside.len()), (vec![tool], 0));
}

#[test]
fn the_decisions_never_set_it_aside_and_mark_it_against_its_record() {
    let (t, head) = repo();
    let d = decision(&head, true);
    let mut m = Memory {
        decisions: vec![d.clone()],
        ..Memory::default()
    };
    let (mut chain, mut notes) = (Chain::default(), Vec::new());
    let focus = ["src/a.rs".to_owned()];
    let task = m
        .match_task(
            t.path(),
            &[against(finding("Medium"), &d.id)],
            &chain,
            &focus,
        )
        .unwrap();
    assert!(task.is_none());
    let mut settled = vec![against(finding("Medium"), &d.id), finding("Low")];
    settled[1]["line"] = json!(40);
    settled[1]["title"] = json!("an unrelated defect");
    m.apply(
        t.path(),
        &mut settled,
        &mut chain,
        &mut notes,
        (None, &focus),
    );
    assert!(m.set_aside.is_empty(), "{:?}", m.set_aside);
    let raised = settled
        .iter()
        .find(|f| f.get("againstRecord").is_some())
        .unwrap();
    assert_eq!(raised["memoryContradicts"]["id"], json!(d.id));
    // Without the lens's word the same finding is the decision's.
    let mut plain = vec![finding("Medium")];
    m.apply(t.path(), &mut plain, &mut chain, &mut notes, (None, &focus));
    assert_eq!((plain.len(), m.set_aside.len()), (0, 1));
}

#[test]
fn the_rules_never_cover_it() {
    let mut m = Memory {
        decisions: vec![rule()],
        ..Memory::default()
    };
    let (mut chain, mut notes) = (Chain::default(), Vec::new());
    let mut settled = vec![against(finding("Low"), "rule-0000000001")];
    assert!(m.rule_tasks(&settled, &chain, &[]).unwrap().is_empty());
    let answers = [Some(
        json!({"verdicts": [{"pair": 0, "covered": true, "violates": false, "why": "w"}]}),
    )];
    m.cover(&mut settled, &mut chain, &mut notes, (&answers, &[]));
    assert_eq!((settled.len(), m.set_aside.len()), (1, 0));
}

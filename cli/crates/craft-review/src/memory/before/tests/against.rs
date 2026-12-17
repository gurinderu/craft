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

#[test]
fn with_no_record_the_decisions_leave_the_findings_as_they_were() {
    let mut m = Memory::default();
    let (mut chain, mut notes) = (Chain::default(), Vec::new());
    let mut refuted = finding("Low");
    refuted["tier"] = json!("refuted");
    let mut settled = vec![refuted, finding("Medium")];
    let was = settled.clone();
    m.apply(
        std::path::Path::new("."),
        &mut settled,
        &mut chain,
        &mut notes,
        (None, &[]),
    );
    assert_eq!((settled, notes.len()), (was, 0));
}

/// The chain whose one prior, still open, is the row filed from `f`.
fn prior_of(f: &Value) -> Chain {
    let mut f = f.clone();
    f["tier"] = json!("confirmed");
    let filed = serde_json::to_string(&crate::ledger::LedgerRow::open(&f)).unwrap();
    Chain {
        priors: vec![crate::rereview::PriorFinding {
            row: serde_json::from_str(&filed).unwrap(),
            fate: crate::rereview::Fate::StillOpen,
            located: false,
            contradicts: None,
        }],
        ..Chain::default()
    }
}

#[test]
fn a_reopened_prior_raised_against_a_record_is_not_set_aside_by_it() {
    let (t, head) = repo();
    let d = decision(&head, true);
    let mut m = Memory {
        decisions: vec![d.clone()],
        ..Memory::default()
    };
    let focus = ["src/a.rs".to_owned()];
    let mut chain = prior_of(&against(finding("Medium"), &d.id));
    let (mut settled, mut notes) = (Vec::new(), Vec::new());
    m.apply(
        t.path(),
        &mut settled,
        &mut chain,
        &mut notes,
        (None, &focus),
    );
    assert!(m.set_aside.is_empty(), "{:?}", m.set_aside);
    let p = &chain.priors[0];
    assert_eq!(p.fate, crate::rereview::Fate::StillOpen);
    assert_eq!(p.contradicts.as_ref().unwrap()["id"], json!(d.id));
    // Without the lens's word the same prior is the decision's.
    let mut plain = prior_of(&finding("Medium"));
    m.apply(
        t.path(),
        &mut settled,
        &mut plain,
        &mut notes,
        (None, &focus),
    );
    assert_eq!(plain.priors[0].fate, crate::rereview::Fate::SetAside);
}

use super::{AT, back, item};
use crate::memory::anchor::tests::repo::commit;
use crate::memory::before::tests::{decision, finding, repo};
use crate::memory::{PriorDecision, RecordKind};

#[test]
fn each_gate_sends_the_finding_back_to_verification_saying_why() {
    let (t, head) = repo();
    let d = decision(&head, false);
    let f = finding("Medium");
    let gone = back(
        t.path(),
        vec![d.clone()],
        item("decision-none", &f, AT, true, ""),
        vec![],
        true,
    );
    assert!(
        gone.contains("names record `decision-none`, which this run does not hold"),
        "{gone}"
    );
    let unheld = back(
        t.path(),
        vec![d.clone()],
        item(&d.id, &f, AT, false, ""),
        vec![],
        true,
    );
    assert!(
        unheld.contains("did not show record decision-0000000001's ground holding"),
        "{unheld}"
    );
    let unchecked = back(
        t.path(),
        vec![d.clone()],
        item(&d.id, &f, " ", true, ""),
        vec![],
        true,
    );
    assert!(unchecked.contains("did not show record"), "{unchecked}");
    let crit = back(
        t.path(),
        vec![d.clone()],
        item(&d.id, &finding("Critical"), AT, true, ""),
        vec![],
        true,
    );
    assert!(
        crit.contains("a Critical finding is never set aside"),
        "{crit}"
    );
    let high = back(
        t.path(),
        vec![d.clone()],
        item(&d.id, &finding("High"), AT, true, ""),
        vec![],
        true,
    );
    assert!(
        high.contains("set aside only by a human's decision"),
        "{high}"
    );
    let human = decision(&head, true);
    assert_eq!(
        back(
            t.path(),
            vec![human],
            item(&d.id, &finding("High"), AT, true, ""),
            vec![],
            true
        ),
        ""
    );
    let deferral = PriorDecision {
        kind: RecordKind::Question,
        ..d.clone()
    };
    let context = back(
        t.path(),
        vec![deferral],
        item(&d.id, &f, AT, true, ""),
        vec![],
        true,
    );
    assert!(
        context.contains("records no deferral — context only"),
        "{context}"
    );
    let deferred = PriorDecision {
        kind: RecordKind::Question,
        deferred: true,
        ..d.clone()
    };
    let deferred_why = back(
        t.path(),
        vec![deferred],
        item(&d.id, &f, AT, true, ""),
        vec![],
        true,
    );
    assert_eq!(
        deferred_why, "",
        "a deferral the record holds stands like a decision"
    );
}

#[test]
fn a_scope_changed_since_its_anchor_sends_it_back() {
    let (t, head) = repo();
    commit(
        t.path(),
        "src/a.rs",
        "changed\n",
        "2026-05-02T09:00:00+0000",
    );
    let d = decision(&head, false);
    let why = back(
        t.path(),
        vec![d.clone()],
        item(&d.id, &finding("Medium"), AT, true, ""),
        vec![],
        true,
    );
    assert!(why.contains("the code in src/a.rs changed since"), "{why}");
}

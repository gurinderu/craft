use serde_json::{Value, json};

use super::super::basis::basis;
use super::rules::{lint, look, notes, rule};
use crate::ledger::LedgerRow;
use crate::memory::{Memory, PriorDecision};
use crate::rereview::{Chain, Fate, PriorFinding};

/// A chain whose one prior was covered by `rule()` last round as `f` was.
fn covered_prior(f: &Value, fate: Fate) -> Chain {
    let mut row = LedgerRow::open(f);
    row.disposition = "covered".into();
    row.tier = "confirmed".into();
    row.covered_by = "rule-0000000001".into();
    row.rule_basis = basis(f, &rule());
    let mut chain = Chain::default();
    chain.priors.push(PriorFinding {
        row,
        fate,
        located: false,
        contradicts: None,
        downgraded_from: None,
    });
    chain
}

#[test]
fn a_repeat_of_a_held_cover_word_for_word_adds_nothing_to_judge() {
    let mut f = lint("");
    f["source"] = json!("errors");
    f["sources"] = json!(["errors"]);
    let chain = covered_prior(&f, Fate::SetAside);
    let (m, kept) = look(vec![rule()], &f, &chain);
    assert!(kept.is_empty() && m.set_aside.is_empty());
    let said = notes(vec![rule()], &f, &chain);
    assert!(
        said[0].starts_with("project rules: 1 re-reported finding(s) left out"),
        "{said:?}"
    );
    assert_eq!(said.len(), 2, "{said:?}");
    let mut reworded = f.clone();
    reworded["title"] = json!("unwrap on an Option");
    assert_eq!(look(vec![rule()], &reworded, &chain).1.len(), 1);
    let changed = PriorDecision {
        reason: "changed".into(),
        ..rule()
    };
    assert_eq!(
        look(vec![changed], &f, &chain).1.len(),
        1,
        "the rule's text changed"
    );
    let pending = covered_prior(&f, Fate::Pending);
    assert_eq!(
        look(vec![rule()], &f, &pending).1.len(),
        1,
        "only a held cover"
    );
}

#[test]
fn a_like_finding_at_another_line_or_from_a_lens_the_rule_does_not_name_goes_on_to_verification() {
    let mut f = lint("");
    f["source"] = json!("errors");
    f["sources"] = json!(["errors"]);
    let chain = covered_prior(&f, Fate::SetAside);
    let mut elsewhere = f.clone();
    elsewhere["line"] = json!(40);
    let (m, kept) = look(vec![rule()], &elsewhere, &chain);
    assert_eq!(
        kept,
        vec![elsewhere.clone()],
        "another line is another site"
    );
    assert!(m.set_aside.is_empty());
    let lensed = PriorDecision {
        lens: "errors".into(),
        ..rule()
    };
    let lensed_chain = {
        let mut c = chain;
        c.priors[0].row.rule_basis = basis(&f, &lensed);
        c
    };
    assert!(
        look(vec![lensed.clone()], &f, &lensed_chain).1.is_empty(),
        "the rule's own lens, at the prior's site, is the repeat"
    );
    let mut other_lens = f.clone();
    other_lens["source"] = json!("security");
    other_lens["sources"] = json!(["security"]);
    assert_eq!(
        look(vec![lensed], &other_lens, &lensed_chain).1,
        vec![other_lens],
        "a lens the rule does not name is not under its cover"
    );
}

#[test]
fn a_carried_cover_is_held_while_nothing_it_was_judged_on_changed_else_let_go() {
    let f = json!({"file": "src/a.rs", "line": 3, "title": "f returns 1", "severity": "Medium", "why": "w · COVERED"});
    let hold = |records: Vec<PriorDecision>| {
        let mut chain = covered_prior(&f, Fate::Covered);
        let mut m = Memory {
            decisions: records,
            ..Memory::default()
        };
        let notes = m.hold_covered(&mut chain);
        (m, chain, notes)
    };
    let (m, chain, notes) = hold(vec![rule()]);
    assert_eq!(chain.priors[0].fate, Fate::SetAside);
    let aside = &m.set_aside[0];
    assert_eq!(
        (&aside["priorKind"], &aside["priorTier"], &aside["why"]),
        (&json!("rule"), &json!("confirmed"), &json!("w · COVERED"))
    );
    assert!(
        aside["priorMatch"]
            .as_str()
            .unwrap()
            .starts_with("covered by rule rule-0000000001 in the prior round, reused")
    );
    let row = &m.ledger_rows()[0];
    assert_eq!(
        (row.disposition.as_str(), row.rule_basis.as_str()),
        ("covered", basis(&f, &rule()).as_str())
    );
    assert!(notes[0].starts_with(
        "project rules: 1 prior finding(s) a rule covered in the prior round stay covered"
    ));
    let changed = PriorDecision {
        reason: "only in tests".into(),
        ..rule()
    };
    let elsewhere = PriorDecision {
        scope: "lib".into(),
        ..rule()
    };
    for (records, why) in [
        (
            vec![changed],
            "the rule's text or the finding changed since it was judged",
        ),
        (vec![], "its rule is not in force this round"),
        (
            vec![elsewhere],
            "the finding is no longer in its rule's scope",
        ),
    ] {
        let (m, chain, notes) = hold(records);
        let p = &chain.priors[0];
        assert_eq!(
            (p.fate, p.row.disposition.as_str()),
            (Fate::StillOpen, "open")
        );
        assert!(
            p.row.covered_by.is_empty() && p.row.rule_basis.is_empty() && m.set_aside.is_empty()
        );
        assert!(
            notes[0].contains(why) && p.row.why.contains(why),
            "{notes:?}"
        );
    }
}

//! A finding set aside before verification, reopened by a later round, reaches its verifier with
//! the mark saying why it came back and none of its record's text (realm @nick/craft, node #847).

use super::rules::{lint, look, rule};
use super::{before, decision, finding, repo};
use crate::absorbed::{DEFERRAL_RELEASED, RULE_LET_GO};
use crate::ledger::LedgerRow;
use crate::memory::{Memory, PriorDecision, RecordKind};
use crate::profile::Profile;
use crate::prompts::{PromptContext, verify_prompt};
use crate::rereview::{self, Chain, Fate, PriorFinding};

/// The chain whose one prior is `row`, carried as `fate`.
fn carried(row: LedgerRow, fate: Fate) -> Chain {
    Chain {
        priors: vec![PriorFinding {
            row,
            fate,
            located: false,
            contradicts: None,
        }],
        ..Chain::default()
    }
}

/// The prompt of the verifier the one prior of `chain` reopened unverified goes to.
fn verifier(chain: &mut Chain) -> String {
    let (found, _) = rereview::reverify(chain);
    assert_eq!(found.len(), 1, "{found:?}");
    let general = Profile::load("general").unwrap();
    verify_prompt(&PromptContext::default(), &general, &found[0], 0, "").unwrap()
}

#[test]
fn a_cover_let_go_reaches_the_verifier_with_its_mark_and_not_the_rules_text() {
    let (m, _) = look(
        vec![rule()],
        &lint("clippy::unwrap_used"),
        &Chain::default(),
    );
    let row = m.ledger_rows()[0].clone();
    assert!(row.why.contains("COVERED BY PROJECT RULE"), "{}", row.why);
    let mut chain = carried(row, Fate::Covered);
    Memory::default().hold_covered(&mut chain);
    let prompt = verifier(&mut chain);
    assert!(
        prompt.contains(&format!(
            "w{RULE_LET_GO}its rule is not in force this round"
        )),
        "{prompt}"
    );
    assert!(
        !prompt.contains("COVERED BY PROJECT RULE") && !prompt.contains(&rule().title),
        "{prompt}"
    );
}

#[test]
fn a_deferral_released_reaches_the_verifier_with_its_mark_and_not_the_questions_text() {
    let (t, head) = repo();
    let question = PriorDecision {
        id: "question-0000000001".into(),
        kind: RecordKind::Question,
        deferred: true,
        ..decision(&head, true)
    };
    let (m, out) = before(
        t.path(),
        vec![question],
        &[finding("Medium")],
        &Chain::default(),
    );
    assert!(out.kept.is_empty(), "{out:?}");
    let row = m.ledger_rows()[0].clone();
    assert!(row.why.contains("KNOWN AND DEFERRED"), "{}", row.why);
    let mut chain = carried(row, Fate::Deferred);
    rereview::hold_deferrals(&mut chain, &|_| false);
    let prompt = verifier(&mut chain);
    assert!(
        prompt.contains(&format!("w{DEFERRAL_RELEASED}")),
        "{prompt}"
    );
    assert!(
        !prompt.contains("KNOWN AND DEFERRED") && !prompt.contains("1 is intended"),
        "{prompt}"
    );
}

#[test]
fn a_cover_let_go_reaches_the_verifier_with_every_field_its_finding_had() {
    let mut f = lint("clippy::unwrap_used");
    let kept = [
        (
            "testGap",
            serde_json::json!({"missing": true, "regression": "r"}),
        ),
        ("missingTestMerged", serde_json::json!(true)),
        ("whereChecked", serde_json::json!("src/a.rs:3")),
    ];
    for (k, v) in &kept {
        f.as_object_mut().unwrap().insert((*k).into(), v.clone());
    }
    f.as_object_mut()
        .unwrap()
        .insert("profile".into(), serde_json::json!("rust"));
    let f = crate::dedup::stamped(f, crate::dedup::LENS, Some(1));
    let (m, _) = look(vec![rule()], &f, &Chain::default());
    let filed = serde_json::to_string(&m.ledger_rows()[0]).unwrap();
    let mut chain = carried(serde_json::from_str(&filed).unwrap(), Fate::Covered);
    Memory::default().hold_covered(&mut chain);
    let (found, _) = rereview::reverify(&mut chain);
    for (k, v) in &kept {
        assert_eq!(found[0].get(*k), Some(v), "{k}: {}", found[0]);
    }
    for k in [
        "priorKind",
        "priorTier",
        "priorDecision",
        "priorMatch",
        "ruleTitle",
        "foundBy",
        "lensRound",
        "profile",
    ] {
        assert!(found[0].get(k).is_none(), "{k}: {}", found[0]);
    }
}

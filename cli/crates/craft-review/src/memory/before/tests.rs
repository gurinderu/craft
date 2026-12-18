use std::path::Path;

use serde_json::{Value, json};

use super::Before;
use super::mark::SKIPPED;
use crate::memory::anchor::tests::repo::{at, commit};
use crate::memory::{Memory, PriorDecision, RecordKind};
use crate::rereview::Chain;

mod against;
mod digest;
mod note;
mod order;
mod reopened;
mod reuse;
mod rules;
mod test_strength;

const DAY: &str = "2026-05-01T09:00:00+0000";

/// A repository whose `HEAD` holds `src/a.rs`, that commit returned.
pub(super) fn repo() -> (tempfile::TempDir, String) {
    let t = tempfile::tempdir().unwrap();
    at(t.path(), DAY, &["init", "-q", "-b", "main"]);
    std::fs::create_dir_all(t.path().join("src")).unwrap();
    let head = commit(t.path(), "src/a.rs", "0\n", DAY);
    (t, head)
}

/// A decision on `src/a.rs:3` of the `errors` lens anchored at `commit`, a human's when `human`.
pub(super) fn decision(commit: &str, human: bool) -> PriorDecision {
    PriorDecision {
        id: "decision-0000000001".into(),
        kind: RecordKind::Decision,
        title: "f returns 1".into(),
        reason: "1 is intended".into(),
        scope: "src/a.rs".into(),
        commit: commit.into(),
        line: 3,
        lens: "errors".into(),
        decided_by: if human { "human" } else { "" }.into(),
        ..PriorDecision::default()
    }
}

/// A finding of `errors` at `src/a.rs:3` of `severity`, claiming no harm.
pub(super) fn finding(severity: &str) -> Value {
    json!({"file": "src/a.rs", "line": 3, "title": "f returns 1, not 0", "severity": severity,
           "source": "errors", "ruleId": "", "why": "w"})
}

pub(super) fn before(
    dir: &Path,
    records: Vec<PriorDecision>,
    findings: &[Value],
    chain: &Chain,
) -> (Memory, Before) {
    let mut m = Memory {
        decisions: records,
        ..Memory::default()
    };
    let out = m.before_verify(dir, findings.to_vec(), chain, &["src/a.rs".into()]);
    (m, out)
}

#[test]
fn a_decision_matching_outright_sets_its_finding_aside_unverified_naming_itself() {
    let (t, head) = repo();
    let (m, out) = before(
        t.path(),
        vec![decision(&head, true)],
        &[finding("High")],
        &Chain::default(),
    );
    assert!(out.kept.is_empty(), "{out:?}");
    let aside = &m.set_aside[0];
    assert_eq!(aside["priorTier"], json!(SKIPPED));
    assert_eq!(aside["priorKind"], json!("decision"));
    let why = aside["verifySkipped"].as_str().unwrap();
    assert!(
        why.contains("set aside before verification by decision decision-0000000001"),
        "{why}"
    );
    assert!(
        aside["priorMatch"]
            .as_str()
            .unwrap()
            .starts_with("matched by file:line+lens · set aside before verification")
    );
    let row = &m.ledger_rows()[0];
    assert_eq!(
        (row.disposition.as_str(), row.tier.as_str()),
        ("rejected", SKIPPED)
    );
    assert_eq!(row.verify_skipped, why);
    assert!(
        out.notes[0].starts_with("prior decisions: 1 finding(s) set aside before verification"),
        "{:?}",
        out.notes
    );
    assert_eq!(
        out.notes.last().map(String::as_str),
        Some("memory before verification: 1 candidate(s), 1 set aside, 0 go on to verification")
    );
}

#[test]
fn a_finding_whose_severity_verification_could_still_decide_goes_on_to_it() {
    let (t, head) = repo();
    let keeps = |records: Vec<PriorDecision>, f: Value| {
        let (m, out) = before(t.path(), records, &[f], &Chain::default());
        m.set_aside.is_empty() && out.kept.len() == 1 && out.notes.is_empty()
    };
    let raisable = |sev: &str| {
        let mut f = finding(sev);
        f["harmLevel"] = json!("data-loss");
        f["harm"] = json!("rows are lost");
        f
    };
    // An agent's decision sets a Medium aside, but not one a verified harm may raise to High.
    assert!(!keeps(vec![decision(&head, false)], finding("Medium")));
    assert!(keeps(vec![decision(&head, false)], raisable("Medium")));
    assert!(
        !keeps(vec![decision(&head, true)], raisable("Medium")),
        "a human's decision sets a High aside"
    );
    assert!(keeps(vec![decision(&head, false)], finding("High")));
    assert!(keeps(vec![decision(&head, true)], finding("Critical")));
}

#[test]
fn a_doubtful_match_or_a_changed_scope_goes_on_to_verification() {
    let (t, first) = repo();
    // Another record of the lens near it is a candidate the match judge decides first.
    let near = PriorDecision {
        id: "decision-0000000002".into(),
        line: 12,
        ..decision(&first, true)
    };
    let (m, out) = before(
        t.path(),
        vec![near, decision(&first, true)],
        &[finding("Medium")],
        &Chain::default(),
    );
    assert!(m.set_aside.is_empty() && out.kept.len() == 1);
    commit(t.path(), "src/a.rs", "1\n", DAY);
    let (m, out) = before(
        t.path(),
        vec![decision(&first, true)],
        &[finding("Medium")],
        &Chain::default(),
    );
    assert!(
        m.set_aside.is_empty() && out.kept.len() == 1,
        "its scope changed since"
    );
    // No record: nothing to look at.
    let (_, out) = before(t.path(), vec![], &[finding("Medium")], &Chain::default());
    assert_eq!(
        out,
        Before {
            kept: vec![finding("Medium")],
            notes: vec![]
        }
    );
}

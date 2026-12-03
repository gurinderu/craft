use serde_json::{Value, json};

use super::super::basis::basis;
use super::super::mark::SKIPPED;
use crate::memory::{Memory, PriorDecision, RecordKind};
use crate::rereview::Chain;

pub(super) fn rule() -> PriorDecision {
    PriorDecision {
        id: "rule-0000000001".into(),
        kind: RecordKind::Rule,
        title: "unwrap is fine in this crate".into(),
        reason: "its panics are bugs we want loud".into(),
        scope: "src".into(),
        tool_rule: "clippy::unwrap_used".into(),
        ..PriorDecision::default()
    }
}

/// A Clippy warning at `src/a.rs:3` naming `lint`.
pub(super) fn lint(lint: &str) -> Value {
    json!({"file": "src/a.rs", "line": 3, "title": "used `unwrap()` on an `Option` value",
           "severity": "Low", "source": "clippy", "sources": ["clippy"], "toolRule": lint, "why": "w"})
}

pub(super) fn look(records: Vec<PriorDecision>, f: &Value, chain: &Chain) -> (Memory, Vec<Value>) {
    let mut m = Memory {
        decisions: records,
        ..Memory::default()
    };
    let out = m.before_verify(std::path::Path::new("."), vec![f.clone()], chain, &[]);
    (m, out.kept)
}

/// The notes the look before verification leaves over `f`.
pub(super) fn notes(records: Vec<PriorDecision>, f: &Value, chain: &Chain) -> Vec<String> {
    let mut m = Memory {
        decisions: records,
        ..Memory::default()
    };
    m.before_verify(std::path::Path::new("."), vec![f.clone()], chain, &[])
        .notes
}

#[test]
fn a_rule_naming_a_tool_warnings_own_rule_covers_it_with_no_judge() {
    let f = lint("clippy::unwrap_used");
    let (m, kept) = look(vec![rule()], &f, &Chain::default());
    assert!(kept.is_empty());
    let said = notes(vec![rule()], &f, &Chain::default());
    assert!(
        said[0].starts_with("project rules: 1 finding(s) covered before verification"),
        "{said:?}"
    );
    assert_eq!(said.len(), 2, "{said:?}");
    let aside = &m.set_aside[0];
    assert_eq!(
        (
            &aside["priorKind"],
            &aside["priorTier"],
            &aside["coveredBy"]
        ),
        (&json!("rule"), &json!(SKIPPED), &json!("rule-0000000001"))
    );
    assert_eq!(aside["ruleBasis"], json!(basis(&f, &rule())));
    assert!(aside["verifySkipped"].as_str().unwrap().contains(
        "rule rule-0000000001, which names this finding's tool rule `unwrap_used` exactly"
    ));
    let row = &m.ledger_rows()[0];
    assert_eq!(
        (row.disposition.as_str(), row.covered_by.as_str()),
        ("covered", "rule-0000000001")
    );
    let section = m.report(&[], &[]);
    assert!(section.contains("## Covered by project rules (not in the verdict)\n- Low · `src/a.rs:3` · used `unwrap()` on an `Option` value · rule rule-0000000001 \"unwrap is fine in this crate\" · covered before verification by rule rule-0000000001"), "{section}");
}

#[test]
fn another_lint_another_harm_or_a_rule_out_of_force_goes_on_to_verification() {
    let kept =
        |records: Vec<PriorDecision>, f: &Value| look(records, f, &Chain::default()).1.len() == 1;
    assert!(
        kept(vec![rule()], &lint("clippy::expect_used")),
        "another lint"
    );
    let mut read = lint("clippy::unwrap_used");
    read["sources"] = json!(["clippy", "errors"]);
    assert!(
        kept(vec![rule()], &read),
        "a lens read it too: its harm is the lens's to judge"
    );
    let mut critical = lint("clippy::unwrap_used");
    critical["severity"] = json!("Critical");
    assert!(kept(vec![rule()], &critical));
    let mut elsewhere = lint("clippy::unwrap_used");
    elsewhere["file"] = json!("tests/a.rs");
    assert!(kept(vec![rule()], &elsewhere), "out of its scope");
    let errors_only = PriorDecision {
        lens: "errors".into(),
        ..rule()
    };
    assert!(
        kept(vec![errors_only], &lint("clippy::unwrap_used")),
        "another lens's rule"
    );
    let mut bare = lint("");
    bare["toolRule"] = json!("");
    let no_rule = PriorDecision {
        tool_rule: String::new(),
        ..rule()
    };
    assert!(kept(vec![no_rule], &bare), "nothing exact: the judge's");
    let answers = PriorDecision {
        id: "rule-0000000002".into(),
        supersedes: vec!["rule-0000000001".into()],
        tool_rule: "clippy::other".into(),
        ..rule()
    };
    assert!(
        kept(vec![rule(), answers], &lint("clippy::unwrap_used")),
        "superseded"
    );
    // A decision near it is a candidate the match judge decides after verification.
    let near = PriorDecision {
        id: "decision-0000000009".into(),
        kind: RecordKind::Decision,
        line: 10,
        lens: "clippy".into(),
        scope: "src/a.rs".into(),
        ..rule()
    };
    assert!(
        kept(vec![rule(), near], &lint("clippy::unwrap_used")),
        "a decision's candidate"
    );
    // A revoked rule is refused as the records are read, so it covers nothing.
    let revoked = Memory::open(Some(Ok(json!([{
        "id": "rule-0000000001", "kind": "rule", "title": "unwrap is fine", "body": "b",
        "scope": "src", "toolRule": "clippy::unwrap_used", "status": "revoked"
    }]))));
    assert!(revoked.decisions.is_empty(), "{:?}", revoked.refused);
    let mut m = revoked;
    assert_eq!(
        m.before_verify(
            std::path::Path::new("."),
            vec![lint("clippy::unwrap_used")],
            &Chain::default(),
            &[]
        )
        .kept
        .len(),
        1
    );
}

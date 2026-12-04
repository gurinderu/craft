//! A rule's cover from the prior round of a branch end to end over a fixture repository (realm
//! @nick/craft, node #847): reused with no adjudicator or rule judge while nothing it was judged
//! on changed, and judged again once something did.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::remembered::{Asked, drive, git_out as git};
use common::{assert_contains_all, fixture, opts, titled};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

/// Round 1 covers its finding by the rule judge; `change` edits the repository and round 2 runs
/// with the rule's body `body`: round 2's asked tasks and its finished step.
fn second_round(change: &dyn Fn(&Path), body: &str) -> (Value, Asked) {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    let recall = |body: &str| {
        json!({"backend": "repo", "why": "the .craft/memory directory", "decisions": [],
        "rules": [{"id": "rule-0123456789", "title": "f may return any constant", "body": body, "scope": "src", "status": "active"}]})
    };
    let start = |name: &str| StartOptions {
        run_dir: runs.path().join(name),
        recall: true,
        ..opts(repo.path(), runs.path())
    };
    let found = [titled("Medium", 1, "f returns 1, not 0")];
    let (one, _) = drive(
        &runs.path().join("r1"),
        step::start(&start("r1")).unwrap(),
        &found,
        &recall("callers ignore it"),
    );
    let row = &one["ledger"][0];
    assert_eq!(
        (&row["disposition"], &row["coveredBy"]),
        (&json!("covered"), &json!("rule-0123456789")),
        "{one}"
    );
    change(repo.path());
    git(repo.path(), &["add", "."]);
    git(repo.path(), &["commit", "-qm", "fix: elsewhere"]);
    drive(
        &runs.path().join("r2"),
        step::start(&start("r2")).unwrap(),
        &[],
        &recall(body),
    )
}

fn elsewhere(d: &Path) {
    std::fs::write(d.join("src/other.rs"), "pub fn g() {}\n").unwrap();
}

#[test]
fn a_rules_cover_is_reused_while_nothing_it_was_judged_on_changed() {
    let (done, asked) = second_round(&elsewhere, "callers ignore it");
    assert!(
        !asked
            .ids
            .iter()
            .any(|id| id.starts_with("adjudicate-") || id.starts_with("rule-judge")),
        "{:?}",
        asked.ids
    );
    assert_eq!(done["ledger"][0]["disposition"], json!("covered"));
    assert_contains_all(
        &asked.report,
        &[
            "## Covered by project rules (not in the verdict)\n- Medium · `src/lib.rs:1` · f returns 1, not 0 · rule rule-0123456789 \"f may return any constant\" · covered by rule rule-0123456789 in the prior round, reused",
            "project rules: 1 prior finding(s) a rule covered in the prior round stay covered",
        ],
    );
}

#[test]
fn a_changed_rule_or_lint_configuration_has_the_cover_judged_again() {
    let (_, asked) = second_round(&elsewhere, "callers ignore it, but only in tests");
    assert!(
        asked.ids.iter().any(|id| id == "rule-judge"),
        "{:?}",
        asked.ids
    );
    assert!(
        asked.report.contains(
            "no longer holds — the rule's text or the finding changed since it was judged"
        )
    );
    let config = |d: &Path| std::fs::write(d.join(".clippy.toml"), "msrv = \"1.80\"\n").unwrap();
    let (_, asked) = second_round(&config, "callers ignore it");
    assert!(
        asked.ids.iter().any(|id| id == "adjudicate-0"),
        "{:?}",
        asked.ids
    );
}

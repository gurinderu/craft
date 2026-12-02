//! The memory's look before verification end to end over a fixture repository (realm @nick/craft,
//! node #847): a human's decision matching a finding outright spends no verifier on it, an
//! agent's on a finding whose claimed harm verification could raise still does.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use common::remembered::{Asked, drive, git_out as git, nothing};
use common::{assert_contains_all, fixture, opts, titled};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

/// One run over the fixture, a launcher's decision on `f` at line 1 (a human's when `human`)
/// passed in, `errors` reporting that finding and an unrelated one.
fn decided(human: bool) -> (Value, Asked) {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let mut record = json!({
        "kind": "decision", "title": "f returns 1 instead of 0", "body": "1 is the intended value",
        "scope": "src/lib.rs", "author": "rev", "date": "2026-05-01",
        "commit": git(repo.path(), &["rev-parse", "HEAD"]), "line": 1, "lens": "errors"
    });
    if human {
        record["decidedBy"] = json!("human");
    }
    let s = step::start(&StartOptions {
        recall: true,
        prior_decisions: Some(Ok(json!([record]))),
        ..opts(repo.path(), out.path())
    })
    .unwrap();
    let found = [
        titled("Medium", 1, "f returns 1, not 0"),
        titled("Medium", 40, "an unrelated defect"),
    ];
    drive(&out.path().join("run"), s, &found, &nothing())
}

#[test]
fn a_humans_decision_matching_outright_spends_no_verifier_on_its_finding() {
    let (done, asked) = decided(true);
    assert!(asked.verifiers.contains("an unrelated defect"));
    assert!(
        !asked.verifiers.contains("f returns 1, not 0"),
        "{}",
        asked.verifiers
    );
    let row = done["ledger"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["title"] == "f returns 1, not 0")
        .unwrap();
    assert_eq!(
        (&row["disposition"], &row["tier"]),
        (&json!("rejected"), &json!("skipped"))
    );
    assert!(
        row["verifySkipped"]
            .as_str()
            .unwrap()
            .starts_with("set aside before verification by decision decision-")
    );
    // The lens's yield counts only what went on to its verifiers: the set-aside one is neither a
    // unique finding nor a confirmed one of the round.
    let round = &done["lensRounds"][0];
    assert_eq!(
        (&round["raw"], &round["newUnique"], &round["confirmed"]),
        (&json!(2), &json!(1), &json!(1)),
        "{round}"
    );
    assert_contains_all(
        &asked.report,
        &[
            "## Rejected before (set aside — not in the verdict)\n- Medium · `src/lib.rs:1` · f returns 1, not 0",
            "· matched by file:line+lens · set aside before verification by decision decision-",
            "memory before verification: 2 candidate(s), 1 set aside, 1 go on to verification",
        ],
    );
}

#[test]
fn an_agents_decision_leaves_a_finding_verification_could_raise_to_its_verifier() {
    // The finding claims an unmet intent, which a verifier may confirm and raise to High: no
    // agent's decision sets a High aside, so only verification can say it may.
    let (done, asked) = decided(false);
    assert!(asked.verifiers.contains("f returns 1, not 0"));
    let row = done["ledger"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["title"] == "f returns 1, not 0")
        .unwrap();
    assert_eq!(
        (&row["disposition"], &row["tier"]),
        (&json!("rejected"), &json!("confirmed"))
    );
    assert!(row.get("verifySkipped").is_none());
}

use serde_json::json;

use super::{PriorDecision, RecordKind, set_aside, without_notes};
use crate::memory::Pull;

#[test]
fn a_rationale_sheds_every_records_note_and_keeps_its_own_text() {
    let q = PriorDecision {
        id: "question-1".into(),
        kind: RecordKind::Question,
        reason: "later".into(),
        ..PriorDecision::default()
    };
    let aside = set_aside(&json!({"why": "w · x"}), &q, "title", "why");
    assert!(
        aside["why"]
            .as_str()
            .unwrap()
            .contains("KNOWN AND DEFERRED")
    );
    assert_eq!(without_notes(aside["why"].as_str().unwrap()), "w · x");
    assert_eq!(
        without_notes("w · x — fix incomplete: y"),
        "w · x — fix incomplete: y"
    );
    assert_eq!(
        without_notes("REJECTED BEFORE: r (decision d)"),
        "REJECTED BEFORE: r (decision d)"
    );
}

const NOTE: &str = "REJECTED BEFORE: r — rev, 2026-05-01, no link (decision d)";
const RULE_LET_GO: &str =
    " (its project rule's cover no longer holds: the finding is no longer in its rule's scope)";
const RELEASED: &str = " (its deferral was released by a record that answers its question; not adjudicated this round, kept still open)";
const REOPENED: &str = " (reopened: set aside, but the code around it changed)";

#[test]
fn a_rule_covers_note_leaves_too() {
    assert_eq!(
        without_notes("w · COVERED BY PROJECT RULE: t (rule r)"),
        "w"
    );
    assert_eq!(
        without_notes(&format!("w · COVERED BY PROJECT RULE: t (rule r) · {NOTE}")),
        "w"
    );
}

#[test]
fn the_marks_a_later_round_put_after_the_notes_stay() {
    for mark in [
        RULE_LET_GO,
        RELEASED,
        REOPENED,
        " — fix incomplete: y",
        " — fix incomplete: y (decision to cache it)",
    ] {
        assert_eq!(
            without_notes(&format!("w · {NOTE}{mark}")),
            format!("w{mark}"),
            "{mark}"
        );
    }
    let marks = format!("{RULE_LET_GO}{REOPENED}");
    assert_eq!(
        without_notes(&format!("w · {NOTE}{marks}")),
        format!("w{marks}")
    );
    let marks = format!("{RELEASED} — fix incomplete: y");
    assert_eq!(
        without_notes(&format!("w · {NOTE}{marks}")),
        format!("w{marks}")
    );
}

#[test]
fn a_notes_own_text_that_reads_like_a_round_mark_leaves_with_the_note() {
    for fake in [
        RULE_LET_GO,
        RELEASED,
        REOPENED,
        " — fix incomplete: y",
        " — REGRESSED after fix",
    ] {
        let rejected =
            format!("w · REJECTED BEFORE: r{fake} — rev, 2026-05-01, no link (decision d)");
        assert_eq!(without_notes(&rejected), "w", "{fake}");
        let covered = format!("w · COVERED BY PROJECT RULE: t{fake} (rule r)");
        assert_eq!(without_notes(&covered), "w", "{fake}");
        let deferred = format!(
            "w · KNOWN AND DEFERRED: later{fake} — rev, 2026-05-01, no link (question q){RULE_LET_GO}"
        );
        assert_eq!(
            without_notes(&deferred),
            format!("w{RULE_LET_GO}"),
            "{fake}"
        );
    }
}

#[test]
fn a_questions_pull_requests_and_scope_ride_its_deferral_and_none_is_written_without_them() {
    let pr = Pull {
        repo: "owner/repo".into(),
        number: 7,
    };
    let mut q = PriorDecision {
        id: "question-abcdef0123".into(),
        kind: RecordKind::Question,
        link: "https://github.com/owner/repo/issues/3".into(),
        scope: "src/net".into(),
        pulls: vec![pr],
        ..PriorDecision::default()
    };
    let f = json!({"file": "a.rs", "why": "w"});
    let aside = set_aside(&f, &q, "title", "why");
    assert_eq!(
        aside["deferral"]["pulls"],
        json!([{"repo": "owner/repo", "number": 7}])
    );
    assert_eq!(aside["deferral"]["scope"], json!("src/net"));
    q.pulls.clear();
    q.scope.clear();
    let aside = set_aside(&f, &q, "title", "why");
    assert!(aside["deferral"].get("pulls").is_none(), "{aside}");
    assert!(aside["deferral"].get("scope").is_none(), "{aside}");
    assert_eq!(aside["deferral"]["link"], json!(q.link));
}

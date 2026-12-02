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
        " — UNVERIFIED (adjudicator could not tell): y",
        " — still-open (adjudicator did not run; kept still-open by default)",
        " — also reported at a.rs:1: t",
        " — (+2 more report(s) at this site)",
        " — fix incomplete: y (question q-2)",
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

const DEFERRED_NOTE: &str = "KNOWN AND DEFERRED: later — rev, 2026-05-01, no link (question q)";
const COVERED_NOTE: &str = "COVERED BY PROJECT RULE: t (rule r)";

#[test]
fn a_round_mark_whose_text_ends_as_a_records_note_does_stays() {
    let marks = [
        (" — fix incomplete: y", ""),
        (" — REGRESSED after fix: y", ""),
        (" — UNVERIFIED (adjudicator could not tell): y", ""),
        (" — also reported at a.rs:1: y", ""),
        (" (reopened: y", ")"),
    ];
    for note in [NOTE, DEFERRED_NOTE, COVERED_NOTE] {
        for echo in [" (decision x)", " (question q-2)", " (rule rule-1)"] {
            for (open, close) in marks {
                let mark = format!("{open}{echo}{close}");
                assert_eq!(
                    without_notes(&format!("w · {note}{mark}")),
                    format!("w{mark}"),
                    "{note} | {mark}"
                );
            }
        }
    }
}

#[test]
fn notes_and_marks_interleaved_as_rounds_put_them_lose_only_the_notes() {
    let site = " — also reported at a.rs:1: t (rule rule-1)";
    let fix = " — fix incomplete: y (decision x)";
    let why =
        format!("w · {COVERED_NOTE}{site}{REOPENED} · {NOTE} · {DEFERRED_NOTE}{RULE_LET_GO}{fix}");
    assert_eq!(
        without_notes(&why),
        format!("w{site}{REOPENED}{RULE_LET_GO}{fix}")
    );
    let echoed = format!("w · {NOTE} — fix incomplete: y · {NOTE}");
    assert_eq!(
        without_notes(&echoed),
        "w — fix incomplete: y",
        "a note a mark echoes is the record's text too"
    );
}

#[test]
fn a_note_closes_on_its_own_kind_and_a_one_word_id() {
    for inner in ["(rule )", "(rule a b)", "(rule a(b)", "(decision x)"] {
        let why = format!("w · COVERED BY PROJECT RULE: t {inner} — fix incomplete: y (rule r)");
        assert_eq!(without_notes(&why), "w", "{inner}");
    }
}

#[test]
fn a_note_followed_by_no_round_mark_ends_at_its_first_closing_and_one_unclosed_runs_to_the_end() {
    assert_eq!(
        without_notes(&format!("w · {NOTE} [metrics: x]")),
        "w [metrics: x]"
    );
    assert_eq!(
        without_notes("w · REJECTED BEFORE: r — fix incomplete: y"),
        "w"
    );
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

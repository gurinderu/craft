//! A reopened finding's rationale loses exactly the note its record appended when it was set aside
//! before verification, and keeps every mark later rounds put after it, whatever their text (realm
//! @nick/craft, node #847).

use super::rules::{lint, look, rule};
use super::{before, decision, finding, repo};
use crate::absorbed::{DEFERRAL_RELEASED, RULE_LET_GO, base_why};
use crate::ledger::LedgerRow;
use crate::memory::PriorDecision;
use crate::rereview::{self, Chain, Fate, PriorFinding};

/// The row a human's decision giving `reason` sets aside before verification.
fn decided(reason: &str) -> LedgerRow {
    let (t, head) = repo();
    let d = PriorDecision {
        reason: reason.into(),
        ..decision(&head, true)
    };
    let (m, out) = before(t.path(), vec![d], &[finding("Medium")], &Chain::default());
    assert!(out.kept.is_empty(), "{out:?}");
    m.ledger_rows()[0].clone()
}

/// The row rule `r` covers before verification.
fn covered(r: PriorDecision) -> LedgerRow {
    let (m, kept) = look(vec![r], &lint("clippy::unwrap_used"), &Chain::default());
    assert!(kept.is_empty(), "{kept:?}");
    m.ledger_rows()[0].clone()
}

/// `why` with `marks` put after it one by one, as rounds put them: each after the rationale
/// without the latest round's marker.
fn marked(why: &str, marks: &[&str]) -> String {
    marks
        .iter()
        .fold(why.to_owned(), |w, m| format!("{}{m}", base_why(&w)))
}

/// The rationale `row`'s finding reaches its verifier with once rounds put `marks` after it.
fn reopened(mut row: LedgerRow, marks: &[&str]) -> String {
    row.why = marked(&row.why, marks);
    let mut chain = Chain {
        priors: vec![PriorFinding {
            row,
            fate: Fate::StillOpen,
            located: false,
            contradicts: None,
        }],
        ..Chain::default()
    };
    let (found, _) = rereview::reverify(&mut chain);
    assert_eq!(found.len(), 1, "{found:?}");
    found[0]["why"].as_str().unwrap().to_owned()
}

#[test]
fn a_finding_set_aside_keeps_the_exact_note_its_record_appended() {
    for (row, opening) in [
        (
            decided("1 is intended"),
            " · REJECTED BEFORE: 1 is intended — ",
        ),
        (
            covered(rule()),
            " · COVERED BY PROJECT RULE: unwrap is fine",
        ),
    ] {
        assert!(row.memory_note.starts_with(opening), "{row:?}");
        assert_eq!(row.why, format!("w{}", row.memory_note));
    }
}

#[test]
fn marks_echoing_a_records_closing_stay_after_its_note_leaves() {
    let echoes: [&[&str]; 4] = [
        &[" — fix incomplete: y (decision decision-0000000001)"],
        &[" — also reported at src/a.rs:3: t (rule rule-0000000001)"],
        &[" (reopened: z (question q-2))"],
        &[
            " — fix incomplete: y (rule rule-0000000001)",
            " (reopened: z (decision x))",
        ],
    ];
    for row in [decided("1 is intended"), covered(rule())] {
        for marks in echoes {
            assert_eq!(
                reopened(row.clone(), marks),
                marked("w", marks),
                "{marks:?}"
            );
        }
    }
}

#[test]
fn a_notes_own_closing_and_mark_like_text_leave_with_it() {
    let own = format!(
        "1 is intended (decision decision-0000000001){RULE_LET_GO}x) — also reported at a.rs:1: t"
    );
    let r = PriorDecision {
        title: format!("unwrap is fine (rule rule-0000000001){RULE_LET_GO}x)"),
        ..rule()
    };
    let marks = [" (reopened: z)"];
    for (row, text) in [
        (decided(&own), own.as_str()),
        (covered(r), "unwrap is fine"),
    ] {
        let why = reopened(row, &marks);
        assert_eq!(why, marked("w", &marks), "{text}");
        assert!(!why.contains(text), "{why}");
    }
}

#[test]
fn a_rule_whose_id_holds_a_space_leaves_the_marks_after_its_note() {
    let row = covered(PriorDecision {
        id: "rule one".into(),
        ..rule()
    });
    let marks = [" — fix incomplete: y", " (reopened: z)"];
    assert_eq!(reopened(row, &marks), marked("w", &marks));
}

#[test]
fn a_mark_quoting_a_notes_opening_stays_whole() {
    let marks = [" — fix incomplete: it still says · REJECTED BEFORE: no (decision x)"];
    assert_eq!(
        reopened(decided("1 is intended"), &marks),
        marked("w", &marks)
    );
    let marks = [" (reopened: · COVERED BY PROJECT RULE: t)"];
    assert_eq!(reopened(covered(rule()), &marks), marked("w", &marks));
}

#[test]
fn a_let_go_or_released_mark_and_a_mark_after_it_stay() {
    let let_go = format!("{RULE_LET_GO}its rule is not in force this round)");
    let marks = [
        let_go.as_str(),
        " — fix incomplete: y (rule rule-0000000001)",
    ];
    assert_eq!(reopened(covered(rule()), &marks), marked("w", &marks));
    let marks = [
        DEFERRAL_RELEASED,
        " (reopened: z (decision decision-0000000001))",
    ];
    assert_eq!(
        reopened(decided("1 is intended"), &marks),
        marked("w", &marks)
    );
}

#[test]
fn a_note_a_later_round_cut_into_stays_whole_with_every_mark() {
    let row = decided("1 is intended — fix incomplete in the old code");
    for mark in [" — fix incomplete: y", " (reopened: z (decision x))"] {
        let why = marked(&row.why, &[mark]);
        assert_eq!(why, format!("w · REJECTED BEFORE: 1 is intended{mark}"));
        assert_eq!(reopened(row.clone(), &[mark]), why, "no mark lost");
    }
}

#[test]
fn a_row_naming_no_note_keeps_its_rationale_as_it_is() {
    let why = "w · REJECTED BEFORE: r (decision d)";
    let row: LedgerRow = serde_json::from_value(serde_json::json!(
        {"file": "src/a.rs", "line": 3, "title": "t", "tier": "skipped", "why": why}
    ))
    .unwrap();
    let marks = [" (reopened: z)"];
    assert_eq!(reopened(row, &marks), marked(why, &marks));
}

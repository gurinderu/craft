use serde_json::json;

use super::hold_deferrals;
use crate::absorbed::DEFERRAL_RELEASED;
use crate::ledger::LedgerRow;
use crate::rereview::{Chain, Fate, PriorFinding};

/// A prior at `src/a.rs:line` carried as `fate`, its question deferring it.
fn prior(line: i64, fate: Fate) -> PriorFinding {
    let f = json!({"file": "src/a.rs", "line": line, "title": "t", "severity": "Medium",
                   "source": "errors", "why": "w · KNOWN AND DEFERRED: later (question q) — fix incomplete: y"});
    let mut row = LedgerRow::open(&f);
    row.disposition = "deferred".into();
    PriorFinding {
        row,
        fate,
        located: false,
        contradicts: None,
        downgraded_from: None,
    }
}

#[test]
fn a_deferral_a_record_answers_counts_again_kept_open_and_one_still_held_stays_deferred() {
    let mut chain = Chain {
        priors: vec![
            prior(1, Fate::Deferred),
            prior(2, Fate::Deferred),
            prior(3, Fate::StillOpen),
        ],
        ..Chain::default()
    };
    let before: Vec<LedgerRow> = chain.priors.iter().map(|p| p.row.clone()).collect();
    let notes = hold_deferrals(&mut chain, &|row| row.line == 1);
    assert_eq!(
        notes,
        [
            "the deferral on src/a.rs:2 no longer holds — a record answers its question: kept still open, adjudicated next round"
        ]
    );
    let [held, released, open] = &chain.priors[..] else {
        panic!("three priors");
    };
    assert_eq!((held.fate, &held.row), (Fate::Deferred, &before[0]));
    assert_eq!(
        (released.fate, released.row.disposition.as_str()),
        (Fate::StillOpen, "open")
    );
    assert_eq!(
        released.row.why,
        format!("w · KNOWN AND DEFERRED: later (question q){DEFERRAL_RELEASED}"),
        "the round's marker gives way to the release"
    );
    assert_eq!(
        (open.fate, &open.row),
        (Fate::StillOpen, &before[2]),
        "only a deferred prior"
    );
    assert!(
        hold_deferrals(&mut chain, &|row| row.line == 1).is_empty(),
        "a released one is released once"
    );
}

use serde_json::json;

use super::ledger;
use crate::ledger::LedgerRow;
use crate::rereview::{Chain, Fate, PriorFinding};

fn prior(title: &str, disposition: &str, fate: Fate) -> PriorFinding {
    PriorFinding {
        row: LedgerRow {
            file: "src/lib.rs".into(),
            severity: "High".into(),
            tier: "confirmed".into(),
            disposition: disposition.into(),
            title: title.into(),
            ..LedgerRow::default()
        },
        fate,
        located: false,
        contradicts: None,
    }
}

/// A round that did not finish closes nothing: a prior its adjudicator judged resolved stays open
/// for the next round (its red team may never have run) without that adjudicator's note, the
/// author's word stands, the carried tombstones stay, what its verifiers settled is kept, a refuted
/// finding aside, and the open findings of a round a new chain dropped are kept. Each finding once:
/// a prior the memory set aside is left to the memory's row, one sent to the verifiers to this
/// round's finding, and a dropped one this round found again to its settled finding.
#[test]
fn an_incomplete_round_closes_no_prior_and_keeps_what_it_settled() {
    let chain = Chain {
        priors: vec![
            prior("resolved", "open", Fate::Resolved),
            prior("pending", "open", Fate::Pending),
            prior("set aside", "rejected", Fate::Retired),
            prior("absorbed", "open", Fate::SetAside),
            prior("deferral gone", "deferred", Fate::Pending),
            prior("reverified", "open", Fate::Reverify),
            prior("merged by the dedup", "open", Fate::Reverify),
        ],
        dropped: vec![
            LedgerRow {
                title: "dropped".into(),
                disposition: "open".into(),
                ..LedgerRow::default()
            },
            LedgerRow {
                file: "src/a.rs".into(),
                title: "new".into(),
                disposition: "open".into(),
                ..LedgerRow::default()
            },
        ],
        tombstones: vec![LedgerRow {
            title: "old".into(),
            disposition: "closed".into(),
            ..LedgerRow::default()
        }],
        ..Chain::default()
    };
    let settled = [
        json!({"file": "src/a.rs", "title": "new", "severity": "Medium", "tier": "confirmed"}),
        json!({"file": "src/a.rs", "title": "refuted", "severity": "Medium", "tier": "refuted"}),
        json!({"file": "src/lib.rs", "line": 0, "title": "reverified", "severity": "High", "tier": "unverified"}),
    ];
    let rows: Vec<(String, String)> = ledger(&chain, &settled, &[])
        .into_iter()
        .map(|r| (r.title, r.disposition))
        .collect();
    let want = [
        ("new", "open"),
        ("reverified", "open"),
        ("resolved", "open"),
        ("pending", "open"),
        ("set aside", "rejected"),
        ("deferral gone", "open"),
        ("dropped", "open"),
        ("old", "closed"),
    ]
    .map(|(t, d)| (t.to_owned(), d.to_owned()));
    assert_eq!(rows, want);
}

/// A prior an adjudicator judged resolved, reopened by a round that did not finish, carries none of
/// that adjudicator's note.
#[test]
fn a_reopened_resolved_prior_drops_its_adjudicators_note() {
    let mut p = prior("resolved", "open", Fate::Resolved);
    p.row.why = "it breaks — resolved: the guard returns early".into();
    let chain = Chain {
        priors: vec![p],
        ..Chain::default()
    };
    let rows = ledger(&chain, &[], &[]);
    assert_eq!(rows[0].why, "it breaks");
}

/// A dropped finding the memory set aside in this round is the memory's row, not a second one.
#[test]
fn a_dropped_finding_the_memory_set_aside_is_left_to_its_row() {
    let chain = Chain {
        dropped: vec![LedgerRow {
            file: "src/a.rs".into(),
            title: "undocumented".into(),
            disposition: "open".into(),
            ..LedgerRow::default()
        }],
        ..Chain::default()
    };
    let aside = [json!({"file": "src/a.rs", "title": "undocumented"})];
    assert_eq!(ledger(&chain, &[], &aside), Vec::<LedgerRow>::new());
}

/// A dropped finding found again in its own words is this round's, though its line moved; another
/// defect under its rule elsewhere in its file is not it, nor one that now sits on its old line.
#[test]
fn a_dropped_finding_is_found_again_by_its_words_never_its_rule_or_old_line() {
    let dropped = LedgerRow {
        file: "src/a.rs".into(),
        line: 3,
        rule_id: "R".into(),
        title: "f returns one, not zero".into(),
        disposition: "open".into(),
        ..LedgerRow::default()
    };
    let chain = Chain {
        dropped: vec![dropped],
        ..Chain::default()
    };
    let moved = json!({"file": "src/a.rs", "line": 40, "ruleId": "R", "title": "f returns one not zero", "tier": "confirmed"});
    assert_eq!(
        ledger(&chain, &[moved], &[]).len(),
        1,
        "the settled one alone"
    );
    let other = json!({"file": "src/a.rs", "line": 40, "ruleId": "R", "title": "an unwrap on the read", "tier": "confirmed"});
    assert_eq!(ledger(&chain, &[other], &[]).len(), 2, "both");
    let on_its_line = json!({"file": "src/a.rs", "line": 3, "ruleId": "R", "title": "an unwrap on the read", "tier": "confirmed"});
    assert_eq!(
        ledger(&chain, &[on_its_line], &[]).len(),
        2,
        "both, by a stale line"
    );
}

/// Two findings of one gate tool in one file under one catalog rule are told apart by the tool's own
/// lint, however alike their titles: the other lint's finding is not the dropped one found again.
#[test]
fn a_dropped_tool_finding_is_not_found_again_by_another_lint_of_the_tool() {
    let dropped = LedgerRow {
        file: "src/a.rs".into(),
        line: 3,
        rule_id: "R".into(),
        source: "clippy".into(),
        tool_rule: "clippy::unwrap_used".into(),
        title: "called unwrap on a Result value".into(),
        disposition: "open".into(),
        ..LedgerRow::default()
    };
    let chain = Chain {
        dropped: vec![dropped],
        ..Chain::default()
    };
    let other_lint = json!({"file": "src/a.rs", "line": 3, "ruleId": "R", "source": "clippy",
        "toolRule": "clippy::expect_used", "title": "called expect on a Result value", "tier": "confirmed"});
    assert_eq!(ledger(&chain, &[other_lint], &[]).len(), 2, "both");
    let same_lint = json!({"file": "src/a.rs", "line": 7, "ruleId": "R", "source": "clippy",
        "toolRule": "clippy::unwrap_used", "title": "called unwrap on a Result value", "tier": "confirmed"});
    assert_eq!(
        ledger(&chain, &[same_lint], &[]).len(),
        1,
        "the same lint's, found again"
    );
}

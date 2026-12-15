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
/// for the next round (its red team may never have run), the author's word stands, the carried
/// tombstones stay, and what its verifiers settled is kept, a refuted finding aside.
#[test]
fn an_incomplete_round_closes_no_prior_and_keeps_what_it_settled() {
    let chain = Chain {
        priors: vec![
            prior("resolved", "open", Fate::Resolved),
            prior("pending", "open", Fate::Pending),
            prior("set aside", "rejected", Fate::Retired),
            prior("absorbed", "open", Fate::SetAside),
            prior("deferral gone", "deferred", Fate::Pending),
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
    ];
    let rows: Vec<(String, String)> = ledger(&chain, &settled)
        .into_iter()
        .map(|r| (r.title, r.disposition))
        .collect();
    let want = [
        ("new", "open"),
        ("resolved", "open"),
        ("pending", "open"),
        ("set aside", "rejected"),
        ("absorbed", "open"),
        ("deferral gone", "open"),
        ("old", "closed"),
    ]
    .map(|(t, d)| (t.to_owned(), d.to_owned()));
    assert_eq!(rows, want);
}

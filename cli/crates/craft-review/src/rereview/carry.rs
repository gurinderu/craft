//! What a run carries to its branch's next round: its ledger.

use serde_json::Value;

use super::absorb::LEDGER_DUP;
use super::{Chain, Fate};
use crate::absorbed::RESOLVED;
use crate::ledger::LedgerRow;
use crate::report::Tier;

/// How many tombstones a ledger keeps, the newest ones: a forgotten one only turns a regression
/// into a plain new finding.
pub(super) const TOMBSTONES_MAX: usize = 100;

/// The note the adjudicator gave a prior it judged resolved, as its rationale carries it; `None`
/// when it gave none.
#[must_use]
pub fn resolved_note(why: &str) -> Option<&str> {
    let at = why.rfind(RESOLVED)?;
    why.get(at + RESOLVED.len()..).filter(|n| !n.is_empty())
}

/// The ledger the run leaves for its next round, from its settled findings: every reported one
/// open, the priors as they fared (a resolved one as a tombstone of this round), the carried
/// tombstones, newest kept.
#[must_use]
pub fn ledger(chain: &Chain, settled: &[Value]) -> Vec<LedgerRow> {
    let mut rows: Vec<LedgerRow> = settled
        .iter()
        .filter(|f| Tier::of(f) != Tier::Refuted)
        .filter(|f| f.get(LEDGER_DUP) != Some(&Value::Bool(true)))
        .map(LedgerRow::open)
        .collect();
    let mut tombstones = chain.tombstones.clone();
    for p in &chain.priors {
        match p.fate {
            Fate::Resolved => tombstones.push(LedgerRow {
                disposition: "closed".into(),
                why: match resolved_note(&p.row.why) {
                    Some(note) => format!("resolved in round {}: {note}", chain.round),
                    None => format!("resolved in round {}", chain.round),
                },
                ..p.row.clone()
            }),
            // An unverified one keeps what its author said of it: no round judged it since.
            Fate::Unverified if p.row.author_set_aside() => rows.push(p.row.clone()),
            Fate::Unverified => rows.push(LedgerRow {
                disposition: "open".into(),
                ..p.row.clone()
            }),
            Fate::Pending | Fate::StillOpen | Fate::Regressed => rows.push(LedgerRow {
                disposition: "open".into(),
                rounds_open: p.row.rounds_open.max(1).saturating_add(1),
                ..p.row.clone()
            }),
            Fate::Retired => tombstones.push(LedgerRow {
                disposition: "closed".into(),
                why: format!("dismissed in round {}", chain.round),
                ..p.row.clone()
            }),
            Fate::Carried | Fate::Deferred | Fate::Covered => rows.push(p.row.clone()),
            // A set-aside one leaves its row to the memory's; a reverified one to its settled
            // finding; a cleared unverified one was not re-reported when its lens re-read cleanly
            // and leaves neither an open row nor a verified tombstone.
            Fate::SetAside | Fate::Reverify | Fate::Cleared => {}
        }
    }
    let drop = tombstones.len().saturating_sub(TOMBSTONES_MAX);
    rows.extend(tombstones.into_iter().skip(drop));
    rows
}

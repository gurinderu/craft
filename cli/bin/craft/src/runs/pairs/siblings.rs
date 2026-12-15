//! Sibling runs (realm @nick/craft, node #89): two rounds of one branch on the same head that
//! chain from the same prior round — a full repeat beside a narrowed one, say. Their findings are
//! compared by the ledger's identity of a finding ([`craft_review::ledger::repeats`]), never by
//! wording: what both found, and what each found alone — a row the shared prior round already held
//! is carried by both whatever they read, so it is counted apart, not as found by both.

use std::collections::BTreeMap;

use craft_store::cost::problem;
use craft_store::js::Js;
use serde_json::Value;

mod compare;
mod said;
mod seen;

pub(super) use compare::compare;
use compare::own;
pub(super) use said::{json, text};
pub(super) use seen::Seen;

/// One round as a sibling: its group's key, its time and its live ledger rows.
struct Candidate {
    id: String,
    key: (String, String, String, String),
    /// The prior run as it names it.
    prior: String,
    prior_round: Js,
    ts: Js,
    rows: Vec<Value>,
}

/// Two sibling rounds, the earlier first, and how their findings compare.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Sibling {
    pub project: String,
    pub branch: String,
    pub head: String,
    pub prior_round: Js,
    pub from_ts: Js,
    pub to_ts: Js,
    pub from_cost: Option<f64>,
    pub to_cost: Option<f64>,
    pub both: usize,
    pub only_first: usize,
    pub only_second: usize,
    /// The rows each held that the prior round already held; `None` when the store holds no record
    /// of that round, so every row was compared.
    pub carried: Option<(usize, usize)>,
}

/// The usable total of a round's `cost`, `None` when it has none, one that is no cost, or a lower
/// bound only.
pub(super) fn total(cost: Option<&Js>) -> Option<f64> {
    // A partial cost is a lower bound, as a round pair's confound says: no sibling's cost.
    let usable = problem::problem(cost).is_none();
    cost.and_then(Js::as_obj)
        .filter(|_| usable)
        .map(problem::total)
}

fn pair(
    a: &Candidate,
    b: &Candidate,
    prior: Option<&Vec<Value>>,
    cost: &dyn Fn(&str) -> Option<f64>,
) -> Sibling {
    let (ra, rb) = prior.map_or_else(
        || (a.rows.clone(), b.rows.clone()),
        |p| (own(&a.rows, p), own(&b.rows, p)),
    );
    let carried = prior.map(|_| (a.rows.len() - ra.len(), b.rows.len() - rb.len()));
    let (both, only_first, only_second) = compare(&ra, &rb);
    Sibling {
        project: a.key.0.clone(),
        branch: a.key.1.clone(),
        head: a.key.2.clone(),
        prior_round: a.prior_round.clone(),
        from_ts: a.ts.clone(),
        to_ts: b.ts.clone(),
        from_cost: cost(&a.id),
        to_cost: cost(&b.id),
        both,
        only_first,
        only_second,
        carried,
    }
}

/// Each two consecutive siblings `seen` holds, by time, ordered by the later one's time; each
/// round's cost by its record's id from `cost`.
pub(super) fn siblings(mut seen: Seen, cost: &dyn Fn(&str) -> Option<f64>) -> Vec<Sibling> {
    let mut groups: BTreeMap<(String, String, String, String), Vec<Candidate>> = BTreeMap::new();
    for c in std::mem::take(&mut seen.cands) {
        groups.entry(c.key.clone()).or_default().push(c);
    }
    let mut out = Vec::new();
    for (key, mut rs) in groups {
        rs.sort_by_key(|c| c.ts.to_js_text());
        let prior = rs
            .first()
            .and_then(|c| seen.prior_rows(&key.0, &key.1, &c.prior));
        for w in rs.windows(2) {
            if let [a, b] = w {
                out.push(pair(a, b, prior, cost));
            }
        }
    }
    out.sort_by_key(|s| s.to_ts.to_js_text());
    out
}

#[cfg(test)]
#[path = "siblings_tests.rs"]
mod tests;

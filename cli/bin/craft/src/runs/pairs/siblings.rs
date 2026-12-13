//! Sibling runs (realm @nick/craft, node #89): two rounds of one branch on the same head that
//! chain from the same prior round — a full repeat beside a narrowed one, say. Their findings are
//! compared by the ledger's identity of a finding ([`craft_review::ledger::repeats`]), never by
//! wording: what both found, and what each found alone — a row the shared prior round already held
//! is carried by both whatever they read, so it is counted apart, not as found by both.

use std::collections::BTreeMap;

use craft_store::cost::problem::{self, Problem};
use craft_store::js::{Js, Obj};
use serde_json::Value;

mod said;

pub(super) use said::{json, text};

/// One round as a sibling: its group's key, its time and its live ledger rows.
struct Candidate {
    id: String,
    key: (String, String, String, String),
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

/// The rounds the store walk saw, kept for pairing siblings: the chained ones as candidates, and
/// every round's live ledger rows by its run directory, which a sibling names as its prior.
#[derive(Default)]
pub(super) struct Seen {
    cands: Vec<Candidate>,
    by_run: BTreeMap<String, Vec<Value>>,
}

fn field(r: &Obj, k: &str) -> String {
    r.text_units(k).to_utf8_lossy()
}

/// `r`'s ledger rows that are no tombstone; `None` when it has no ledger that reads.
fn live_rows(r: &Obj) -> Option<Vec<Value>> {
    let ledger: Value = serde_json::from_str(&r.get("ledger")?.compact()).ok()?;
    let rows = ledger.as_array()?.iter();
    Some(
        rows.filter(|row| row.get("disposition").and_then(Value::as_str) != Some("closed"))
            .cloned()
            .collect(),
    )
}

impl Seen {
    /// Keeps the round record `r`, filed as `id`.
    pub(super) fn see(&mut self, id: &str, r: &Obj) {
        let Some(rows) = live_rows(r) else { return };
        let run = field(r, "cliRun");
        if !run.is_empty() {
            self.by_run.insert(run, rows.clone());
        }
        let Some(re) = r.get("reReview").and_then(Js::as_obj) else {
            return;
        };
        let prior = re.get("priorRun").and_then(Js::as_str).unwrap_or_default();
        let head = field(r, "head");
        if prior.is_empty() || head.is_empty() || !re.get("chained").is_some_and(Js::truthy) {
            return;
        }
        let project = r
            .get("project")
            .map_or_else(String::new, |p| p.to_js_text().to_utf8_lossy());
        self.cands.push(Candidate {
            id: id.to_owned(),
            key: (project, field(r, "branch"), head, prior.to_owned()),
            prior_round: re.get("priorRound").cloned().unwrap_or(Js::Null),
            ts: r.get("ts").cloned().unwrap_or(Js::Null),
            rows,
        });
    }
}

/// The usable total of a round's `cost`, `None` when it has none or one that is no cost.
pub(super) fn total(cost: Option<&Js>) -> Option<f64> {
    let usable = matches!(problem::problem(cost), None | Some(Problem::Partial));
    cost.and_then(Js::as_obj)
        .filter(|_| usable)
        .map(problem::total)
}

/// `rows` less those repeating one of `prior`'s.
fn own(rows: &[Value], prior: &[Value]) -> Vec<Value> {
    let carried = |f: &Value| {
        prior
            .iter()
            .any(|p| craft_review::ledger::repeats(f, p, false))
    };
    rows.iter().filter(|f| !carried(f)).cloned().collect()
}

/// How many of `a`'s rows `b` holds again, each of `b`'s matched at most once, and how many each
/// holds alone.
pub(super) fn compare(a: &[Value], b: &[Value]) -> (usize, usize, usize) {
    let mut taken = vec![false; b.len()];
    let mut both = 0;
    for f in a {
        let hit = b.iter().enumerate().find(|(i, host)| {
            !taken.get(*i).copied().unwrap_or(true) && craft_review::ledger::repeats(f, host, false)
        });
        if let Some((i, _)) = hit {
            if let Some(t) = taken.get_mut(i) {
                *t = true;
            }
            both += 1;
        }
    }
    (both, a.len() - both, b.len() - both)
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
pub(super) fn siblings(seen: Seen, cost: &dyn Fn(&str) -> Option<f64>) -> Vec<Sibling> {
    let mut groups: BTreeMap<(String, String, String, String), Vec<Candidate>> = BTreeMap::new();
    for c in seen.cands {
        groups.entry(c.key.clone()).or_default().push(c);
    }
    let mut out = Vec::new();
    for (key, mut rs) in groups {
        rs.sort_by_key(|c| c.ts.to_js_text());
        let prior = seen.by_run.get(&key.3);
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

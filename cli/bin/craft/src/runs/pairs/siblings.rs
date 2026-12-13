//! Sibling runs (realm @nick/craft, node #89): two rounds of one branch on the same head that
//! chain from the same prior round — a full repeat beside a narrowed one, say. Their findings are
//! compared by the ledger's identity of a finding ([`craft_review::ledger::repeats`]), never by
//! wording: what both found, and what each found alone.

use std::collections::BTreeMap;

use craft_store::cost::problem::{self, Problem};
use craft_store::js::{Js, Obj, number_text};
use serde_json::Value;

/// One round as a sibling: its group's key, its time, its cost and its live ledger rows.
pub(super) struct Candidate {
    key: (String, String, String, String),
    prior_round: Js,
    ts: Js,
    cost: Option<f64>,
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
}

fn field(r: &Obj, k: &str) -> String {
    r.text_units(k).to_utf8_lossy()
}

/// `r` as a sibling candidate when it chained from a prior round, on a head, with its ledger: the
/// record itself, `kept` its pairing cut with its cost set.
pub(super) fn candidate(r: &Obj, kept: &Obj) -> Option<Candidate> {
    let re = r.get("reReview").and_then(Js::as_obj)?;
    let prior = re
        .get("priorRun")
        .and_then(Js::as_str)
        .filter(|s| !s.is_empty())?;
    let head = field(r, "head");
    if head.is_empty() || !re.get("chained").is_some_and(Js::truthy) {
        return None;
    }
    let ledger: Value = serde_json::from_str(&r.get("ledger")?.compact()).ok()?;
    let rows = ledger
        .as_array()?
        .iter()
        .filter(|row| row.get("disposition").and_then(Value::as_str) != Some("closed"))
        .cloned()
        .collect();
    let cost = kept.get("cost");
    let usable = matches!(problem::problem(cost), None | Some(Problem::Partial));
    let project = r
        .get("project")
        .map_or_else(String::new, |p| p.to_js_text().to_utf8_lossy());
    Some(Candidate {
        key: (project, field(r, "branch"), head, prior.to_owned()),
        prior_round: re.get("priorRound").cloned().unwrap_or(Js::Null),
        ts: r.get("ts").cloned().unwrap_or(Js::Null),
        cost: cost
            .and_then(Js::as_obj)
            .filter(|_| usable)
            .map(problem::total),
        rows,
    })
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

/// The siblings among `rounds` (each by its record's id, cut for pairing with its cost set), the
/// whole records of those that chained in `chained`.
pub(super) fn of_rounds(rounds: &[(String, Obj)], chained: &BTreeMap<String, Obj>) -> Vec<Sibling> {
    siblings(
        rounds
            .iter()
            .filter_map(|(id, kept)| candidate(chained.get(id)?, kept))
            .collect(),
    )
}

/// Each two consecutive siblings among `cands`, by time, ordered by the later one's time.
pub(super) fn siblings(cands: Vec<Candidate>) -> Vec<Sibling> {
    let mut groups: BTreeMap<(String, String, String, String), Vec<Candidate>> = BTreeMap::new();
    for c in cands {
        groups.entry(c.key.clone()).or_default().push(c);
    }
    let mut out = Vec::new();
    for (key, mut rs) in groups {
        rs.sort_by_key(|c| c.ts.to_js_text());
        for w in rs.windows(2) {
            let [a, b] = w else { continue };
            let (both, only_first, only_second) = compare(&a.rows, &b.rows);
            out.push(Sibling {
                project: key.0.clone(),
                branch: key.1.clone(),
                head: key.2.clone(),
                prior_round: a.prior_round.clone(),
                from_ts: a.ts.clone(),
                to_ts: b.ts.clone(),
                from_cost: a.cost,
                to_cost: b.cost,
                both,
                only_first,
                only_second,
            });
        }
    }
    out.sort_by_key(|s| s.to_ts.to_js_text());
    out
}

/// Whether `r` says it chained from a prior round: a candidate worth keeping whole.
pub(super) fn chained(r: &Obj) -> bool {
    r.get("reReview")
        .and_then(Js::as_obj)
        .and_then(|o| o.get("chained"))
        .is_some_and(Js::truthy)
}

fn cost_js(c: Option<f64>) -> Js {
    c.map_or(Js::Null, Js::Num)
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a finding count is far below 2^52"
)]
fn count(n: usize) -> Js {
    Js::Num(n as f64)
}

/// A sibling pair as its NDJSON line.
pub(super) fn json(s: &Sibling) -> Obj {
    Obj::new()
        .with("section", Js::str("siblingPair"))
        .with("project", Js::str(s.project.as_str()))
        .with("branch", Js::str(s.branch.as_str()))
        .with("head", Js::str(s.head.as_str()))
        .with("priorRound", s.prior_round.clone())
        .with("fromTs", s.from_ts.clone())
        .with("toTs", s.to_ts.clone())
        .with("fromCost", cost_js(s.from_cost))
        .with("toCost", cost_js(s.to_cost))
        .with("both", count(s.both))
        .with("onlyFirst", count(s.only_first))
        .with("onlySecond", count(s.only_second))
}

/// A sibling pair in words, the branch and project spelled (realm @nick/craft, node #884).
pub(super) fn text(s: &Sibling) -> String {
    let cost = |c: Option<f64>| c.map_or_else(|| "unknown".to_owned(), number_text);
    format!(
        "{} ({}) siblings on {} from round {}: findings in both {}, only the first {}, only the second {} (by ledger identity); cost {} → {}",
        craft_review::plain::visible(&s.branch),
        craft_review::plain::visible(&s.project),
        s.head.get(..12).unwrap_or(&s.head),
        s.prior_round.to_js_text().to_utf8_lossy(),
        s.both,
        s.only_first,
        s.only_second,
        cost(s.from_cost),
        cost(s.to_cost)
    )
}

#[cfg(test)]
#[path = "siblings_tests.rs"]
mod tests;

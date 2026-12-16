//! Two siblings' findings compared by the ledger's identity of a finding.

use serde_json::Value;

/// The text of `row`'s field `k`, trimmed.
fn text<'a>(row: &'a Value, k: &str) -> &'a str {
    row.get(k)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
}

/// Whether `row` is `prior`'s own row carried on: a carried row keeps its prior's file, rule and
/// title whatever its line or disposition became, where a new defect of the same rule in the same
/// file is a finding of its own.
fn carries(row: &Value, prior: &Value) -> bool {
    ["file", "ruleId", "title"]
        .iter()
        .all(|k| text(row, k) == text(prior, k))
}

/// `rows` less those carrying one of `prior`'s on, each prior row carried by at most one of them.
pub(super) fn own(rows: &[Value], prior: &[Value]) -> Vec<Value> {
    let mut taken = vec![false; prior.len()];
    rows.iter()
        .filter(|f| {
            let hit = prior
                .iter()
                .enumerate()
                .find(|(i, p)| !taken.get(*i).copied().unwrap_or(true) && carries(f, p));
            if let Some(t) = hit.and_then(|(i, _)| taken.get_mut(i)) {
                *t = true;
            }
            hit.is_none()
        })
        .cloned()
        .collect()
}

/// How many of `a`'s rows `b` holds again, each of `b`'s matched at most once, and how many each
/// holds alone.
pub(in crate::runs::pairs) fn compare(a: &[Value], b: &[Value]) -> (usize, usize, usize) {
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

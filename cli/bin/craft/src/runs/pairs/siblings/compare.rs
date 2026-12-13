//! Two siblings' findings compared by the ledger's identity of a finding.

use serde_json::Value;

/// `rows` less those repeating one of `prior`'s.
pub(super) fn own(rows: &[Value], prior: &[Value]) -> Vec<Value> {
    let carried = |f: &Value| {
        prior
            .iter()
            .any(|p| craft_review::ledger::repeats(f, p, false))
    };
    rows.iter().filter(|f| !carried(f)).cloned().collect()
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

//! The rows summed by lens, host and model: what a lens's price — overhead plus a rate per changed
//! line — is fitted from (realm @nick/craft, node #892). Only a task whose host said its spend
//! counts toward the tokens; one it did not say is counted apart, never as zero.

use std::collections::BTreeMap;

use serde::Serialize;

use super::Row;

/// One lens on one host and model.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Fit {
    /// `profile:lens`, else the task's kind.
    pub(crate) lens: String,
    pub(crate) backend: String,
    pub(crate) model: String,
    pub(crate) tasks: u64,
    /// The tasks whose spend their host said: the ones the tokens below are over.
    pub(crate) n: u64,
    pub(crate) median_tokens: Option<u64>,
    pub(crate) median_lines: Option<u64>,
    /// Their tokens per thousand changed lines, over the tasks with both known and lines given.
    pub(crate) tokens_per_1k_lines: Option<f64>,
    pub(crate) raised: u64,
    /// `None` when no run of these tasks has its findings' tiers yet.
    pub(crate) confirmed: Option<u64>,
}

/// The middle of `v`, the lower one's and the upper one's mean between two.
fn median(mut v: Vec<u64>) -> Option<u64> {
    v.sort_unstable();
    let mid = v.len() / 2;
    match v.len() {
        0 => None,
        n if n % 2 == 1 => v.get(mid).copied(),
        _ => Some(v.get(mid - 1)?.midpoint(*v.get(mid)?)),
    }
}

/// The tokens and the changed lines a lens's rate is over; `None` once a sum is past what a count
/// holds, and the rate unknown.
type Per = Option<(u64, u64)>;

fn add(fit: &mut Fit, r: &Row, spent: &mut Vec<u64>, lines: &mut Vec<u64>, per: &mut Per) {
    fit.tasks += 1;
    fit.raised += r.raised.unwrap_or(0);
    if let Some(c) = r.confirmed {
        *fit.confirmed.get_or_insert(0) += c;
    }
    if let Some(l) = r.lines {
        lines.push(l);
    }
    let Some(t) = r.tokens else { return };
    fit.n += 1;
    spent.push(t.total);
    if let Some(l) = r.lines.filter(|l| *l > 0) {
        *per = per.and_then(|(tokens, lines)| {
            Some((tokens.checked_add(t.total)?, lines.checked_add(l)?))
        });
    }
}

/// The rows grouped by lens (else kind), host and model, each group's sums.
pub(crate) fn by_lens(rows: &[Row]) -> Vec<Fit> {
    type Acc = (Fit, Vec<u64>, Vec<u64>, Per);
    let mut groups: BTreeMap<(String, String, String), Acc> = BTreeMap::new();
    let dash = || "-".to_owned();
    for r in rows {
        let key = (
            r.lens
                .clone()
                .or_else(|| r.kind.clone())
                .unwrap_or_else(dash),
            r.backend.clone().unwrap_or_else(dash),
            r.model.clone().unwrap_or_else(dash),
        );
        let g = groups.entry(key.clone()).or_insert_with(|| {
            let fit = Fit {
                lens: key.0,
                backend: key.1,
                model: key.2,
                ..Fit::default()
            };
            (fit, Vec::new(), Vec::new(), Some((0, 0)))
        });
        add(&mut g.0, r, &mut g.1, &mut g.2, &mut g.3);
    }
    groups
        .into_values()
        .map(|(mut fit, spent, lines, per)| {
            fit.median_tokens = median(spent);
            fit.median_lines = median(lines);
            #[expect(clippy::cast_precision_loss, reason = "a rate shown, not summed again")]
            let rate = per
                .filter(|(_, lines)| *lines > 0)
                .map(|(tokens, lines)| tokens as f64 * 1000.0 / lines as f64);
            fit.tokens_per_1k_lines = rate;
            fit
        })
        .collect()
}

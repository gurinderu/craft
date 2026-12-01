//! What the matched PRs add up to: each finding's severity label, the `<pr>|<severity>|<bucket>` counts and the
//! decisions no finding carries.

use std::collections::{BTreeMap, BTreeSet};

use craft_store::js::Obj;

use super::PrMatch;
use crate::external::parse::Finding;

/// The severity as the reviewer wrote it, with its tier when that is another word: `important(should-fix)`.
pub fn sev_label(f: &Finding) -> String {
    let sev = f.sev.clone().unwrap_or_else(|| "null".to_owned());
    match f.tier.as_deref() {
        Some(tier) if !tier.is_empty() && f.sev.as_deref() != Some(tier) => {
            format!("{sev}({tier})")
        }
        _ => sev,
    }
}

/// `<pr>|<severity>|<bucket>` counts (the severity by [`sev_label`]), each also under `ALL`, in the order
/// JavaScript's `localeCompare` sorts the keys.
pub fn tally(prs: &BTreeMap<u64, PrMatch>) -> Vec<(String, usize)> {
    let mut sum: Vec<(String, usize)> = Vec::new();
    for (n, p) in prs {
        for r in &p.results {
            let Some(bucket) = r.bucket() else { continue };
            let label = sev_label(&r.finding);
            for k in [
                format!("{n}|{label}|{bucket}"),
                format!("ALL|{label}|{bucket}"),
            ] {
                match sum.iter_mut().find(|(have, _)| *have == k) {
                    Some((_, count)) => *count += 1,
                    None => sum.push((k, 1)),
                }
            }
        }
    }
    sum.sort_by(|(a, _), (b, _)| crate::external::collate::compare(a, b));
    sum
}

/// Decision keys no finding of the matched PRs carries: an id that changed, a finding excluded, a typo.
pub fn unmatched_decisions(decisions: &Obj, prs: &BTreeMap<u64, PrMatch>) -> Vec<String> {
    let keys: BTreeSet<String> = prs
        .iter()
        .flat_map(|(n, p)| {
            p.results
                .iter()
                .map(move |r| format!("{n}:{}", r.finding.id))
        })
        .collect();
    decisions
        .iter()
        .map(|(k, _)| k.to_utf8_lossy())
        .filter(|k| !keys.contains(k))
        .collect()
}

//! A run's ledger lines gathered by task, in the order its first line names each.

use std::collections::BTreeMap;

use craft_step::ledger::{self, Attempt, Launched, Line, Settled};

use super::Source;
use super::row::{Row, row_of};

/// Every task of a run's ledger `lines`, in the order its first line names it.
pub(super) fn rows(s: &Source, lines: &[Line]) -> Vec<Row> {
    let mut order: Vec<&str> = Vec::new();
    let mut settled: BTreeMap<&str, &Settled> = BTreeMap::new();
    let mut attempts: BTreeMap<&str, Vec<&Attempt>> = BTreeMap::new();
    let mut unmatched: BTreeMap<&str, Vec<&Launched>> = BTreeMap::new();
    let mut tiers = None;
    for launch in ledger::unmatched_launches(lines) {
        unmatched.entry(&launch.id).or_default().push(launch);
    }
    for line in lines {
        let id = match line {
            Line::Launched(l) => l.id.as_str(),
            Line::Attempt(a) => {
                attempts.entry(&a.id).or_default().push(a);
                a.id.as_str()
            }
            Line::Settled(x) => {
                settled.insert(&x.id, x);
                x.id.as_str()
            }
            Line::Verified(v) => {
                tiers = Some(v);
                continue;
            }
        };
        if !order.contains(&id) {
            order.push(id);
        }
    }
    order
        .into_iter()
        .map(|id| {
            let tried = attempts.get(id).map_or(&[][..], Vec::as_slice);
            let missing = unmatched.get(id).map_or(&[][..], Vec::as_slice);
            row_of(s, (settled.get(id).copied(), tried, missing), tiers)
        })
        .collect()
}

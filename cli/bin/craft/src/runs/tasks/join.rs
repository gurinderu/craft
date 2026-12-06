//! A run's ledger lines gathered by task, in the order its first line names each.

use std::collections::BTreeMap;

use craft_step::ledger::{Attempt, Line, Settled};

use super::Source;
use super::row::{Row, row_of};

/// Every task of a run's ledger `lines`, in the order its first line names it.
pub(super) fn rows(s: &Source, lines: &[Line]) -> Vec<Row> {
    let mut order: Vec<&str> = Vec::new();
    let mut settled: BTreeMap<&str, &Settled> = BTreeMap::new();
    let mut attempts: BTreeMap<&str, Vec<&Attempt>> = BTreeMap::new();
    let mut tiers = None;
    for line in lines {
        let id = match line {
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
            row_of(s, (settled.get(id).copied(), tried), tiers)
        })
        .collect()
}

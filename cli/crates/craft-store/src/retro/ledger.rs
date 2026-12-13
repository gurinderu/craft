//! A run priced from its task ledger when its record carries no usable cost: the tokens each
//! process's host said it spent, summed over the run directory the record names (`cliRun`) — an
//! OpenCode or pi run files no cost of its own (realm @nick/craft, nodes #923, #904). The ledger
//! is the run directory's, so it prices that directory once, by the newest record naming it — an
//! older record naming the same directory stays unpriced, `missing` when it carries no cost of its
//! own; a spend the ledger says is unknown leaves the run a lower bound, unpriced (`partial`),
//! never priced as zero; a directory a record naming it is priced by its own cost lends its ledger
//! to no other record, both decided over every record read before any filter (#966); dollars only as the host said them for every ledgered process — tokens
//! are not turned into money here (#892). A spend the ledger never recorded is not seen, so even a
//! priced total is at least what was spent (#954).

use std::collections::BTreeMap;

use super::kinds::Deferred;
use super::plan::PARTS;
use crate::cost::COST_RULE;
use crate::cost::problem;
use crate::js::{Js, Obj};
use crate::parts::Parts;

/// What a run directory's ledger says its processes spent.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Spent {
    /// The processes its host drivers wrote of.
    pub attempts: u64,
    /// Of them, those whose host said no tokens; the ledger's lines that did not read; and the asks
    /// of a settled task it holds no attempt of.
    pub unknown: u64,
    /// [`PARTS`] summed over the attempts whose host said them.
    pub parts: [f64; 4],
    /// The host's own dollars: `None` unless every ledgered attempt said a price.
    pub usd: Option<f64>,
}

impl Spent {
    /// As a record's cost, for [`problem`] to judge: a lower bound while any spend is unknown.
    #[must_use]
    pub fn cost(&self) -> Js {
        let mut c = Obj::new();
        for (k, v) in PARTS.iter().zip(self.parts) {
            c.set(*k, Js::Num(v));
        }
        c.set("total", Js::Num(self.parts.iter().sum()));
        #[expect(clippy::cast_precision_loss, reason = "a count far below 2^52")]
        let n = |c: u64| Js::Num(c as f64);
        Js::Obj(
            c.with("agents", n(self.attempts))
                .with("skipped", n(self.unknown))
                .with("rule", Js::str(COST_RULE))
                .with("source", Js::str("ledger")),
        )
    }

    /// Why a run priced by this spend is not priced: an unknown spend leaves it a lower bound
    /// (`partial`) even when nothing was measured, never `empty`; else as [`problem`] judges it.
    #[must_use]
    pub fn problem(&self) -> Option<problem::Problem> {
        if self.unknown > 0 {
            return Some(problem::Problem::Partial);
        }
        problem::problem(Some(&self.cost()))
    }
}

/// Why a run priced by `cost`, or by the ledger it `took`, is not priced.
#[must_use]
pub fn why(cost: Option<&Js>, took: Option<&Spent>) -> Option<problem::Problem> {
    took.map_or_else(|| problem::problem(cost), Spent::problem)
}

/// Where a run's price came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    /// Its record's own cost.
    Record,
    /// Its run directory's task ledger.
    Ledger,
}

impl By {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Record => "record",
            Self::Ledger => "ledger",
        }
    }
}

/// One run as the retro priced it.
#[derive(Debug, Clone, PartialEq)]
pub struct Price {
    /// The record standing for the run, by the id it was read under.
    pub run: String,
    pub kind: String,
    /// `None`: not priced.
    pub by: Option<By>,
    /// Why it is not priced.
    pub why: Option<problem::Problem>,
    /// The cost it was judged by.
    pub cost: Option<Js>,
    /// The host's own dollars, on a price from the ledger alone.
    pub usd: Option<f64>,
}

/// The ledgers the deferred runs take, by their place in `deferred`: of the runs whose record cost
/// `costs` is not usable, the one naming each run directory that is the newest of every record read
/// naming it ([`Parts::owner`]), its ledger read once by `ledger`; a directory whose ledger holds no
/// attempt prices nothing, nor does one a record naming it is priced by its own cost — whether or
/// not the filter keeps that record —, which covers part of what its ledger holds (realm
/// @nick/craft, node #966).
pub(super) fn takers(
    deferred: &[Deferred],
    costs: &[Option<Js>],
    parts: &Parts,
    ledger: &mut dyn FnMut(&str) -> Option<Spent>,
) -> BTreeMap<usize, Spent> {
    let mut newest: BTreeMap<&str, (&str, usize)> = BTreeMap::new();
    for (i, (d, cost)) in deferred.iter().zip(costs).enumerate() {
        if problem::problem(cost.as_ref()).is_none() {
            continue;
        }
        // The owner is decided over every record read, before the filter: one kept record never
        // takes a ledger a record the filter drops owns or holds.
        if parts
            .owner(&d.run)
            .is_some_and(|o| o.held || o.newest != d.ts)
        {
            continue;
        }
        match newest.get(d.run.as_str()) {
            Some((ts, _)) if *ts >= d.ts.as_str() => {}
            _ => {
                newest.insert(&d.run, (&d.ts, i));
            }
        }
    }
    newest
        .into_iter()
        .filter_map(|(run, (_, i))| Some((i, ledger(run).filter(|s| s.attempts > 0)?)))
        .collect()
}

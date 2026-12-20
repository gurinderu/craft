//! A run priced from its task ledger when its record carries no usable cost: the tokens each
//! process's host said it spent, summed over the run directory the record names (`cliRun`) — an
//! OpenCode or pi run files no cost of its own (realm @nick/craft, nodes #923, #904). The ledger
//! is the run directory's, so it prices that directory once, by the record that owns it over the
//! whole store — the newest record the retro counts naming it, none where one of those is priced
//! by its own cost ([`crate::parts::Parts::owner`]; #966) —, and a view that counts an own-priced
//! record naming it prices it from no ledger; any other record naming it stays unpriced,
//! `missing` when it carries no cost of its own. A spend the ledger says is unknown leaves the run
//! a lower bound, unpriced (`partial`), never priced as zero; dollars only as the host said them
//! for every ledgered process — tokens are not turned into money here (#892). A process whose
//! launch was recorded without a matching completion stays an unknown spend even when a later retry
//! succeeds (#954).

use std::collections::{BTreeMap, BTreeSet};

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

/// The ledgers the deferred runs take, by their place in `deferred`: each run directory's ledger,
/// read once by `ledger`, goes to the deferred run that owns it over every record read
/// ([`Parts::owner`]) — none where no record owns it — and only when no record this view counts
/// naming it is priced by its own cost: those `claimed`, priced as they were read, and the deferred
/// runs whose cost in `costs` is usable (realm @nick/craft, node #966). A directory whose ledger
/// holds no attempt prices nothing.
pub(super) fn takers(
    deferred: &[Deferred],
    costs: &[Option<Js>],
    (parts, claimed): (&Parts, &BTreeSet<String>),
    ledger: &mut dyn FnMut(&str) -> Option<Spent>,
) -> BTreeMap<usize, Spent> {
    let usable = |cost: &Option<Js>| problem::problem(cost.as_ref()).is_none();
    let held: BTreeSet<&str> = deferred
        .iter()
        .zip(costs)
        .filter(|(_, cost)| usable(cost))
        .map(|(d, _)| d.run.as_str())
        .chain(claimed.iter().map(String::as_str))
        .collect();
    deferred
        .iter()
        .zip(costs)
        .enumerate()
        .filter(|(_, (d, cost))| {
            !usable(cost)
                && !held.contains(d.run.as_str())
                && parts.owner(&d.run) == Some(d.id.as_str())
        })
        .filter_map(|(i, (d, _))| Some((i, ledger(&d.run).filter(|s| s.attempts > 0)?)))
        .collect()
}

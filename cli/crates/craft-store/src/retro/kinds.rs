//! The retro's runs by kind — the workflow, and a review's depth and lens scope beside it — with
//! the time and agents their records carry, which every host records, and the cost of the runs
//! whose cost is usable ([`crate::cost::problem`]), the others counted by why (realm @nick/craft,
//! node #658); a run whose record carries none is priced from its task ledger
//! ([`super::ledger`]).

use std::collections::BTreeMap;

use super::ledger::{By, Price, Spent, why};
use crate::cost::problem::{self, Problem};
use crate::js::{Js, Obj, Utf16Error};
use crate::parts::Parts;
use crate::tally::round2;

/// One kind of run: how many, and what the ones that recorded it took.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Kind {
    pub runs: u64,
    /// The runs whose record carries its wall-clock minutes.
    pub timed: u64,
    pub minutes: f64,
    /// The runs whose record carries its agent count.
    pub counted: u64,
    pub agents: f64,
    /// The runs whose cost is usable, and that cost summed.
    pub priced: u64,
    pub cost: f64,
    /// Of the priced runs, those priced from their task ledger, not their record.
    pub ledger: u64,
    /// The runs whose host said its own dollars for every process, and those dollars summed.
    pub dollars: u64,
    pub usd: f64,
    /// The runs whose cost is not usable, by why.
    pub unpriced: BTreeMap<Problem, u64>,
}

#[expect(clippy::cast_precision_loss, reason = "a run count is far below 2^52")]
fn per(sum: f64, n: u64) -> Option<f64> {
    (n > 0).then(|| round2(sum / n as f64))
}

impl Kind {
    /// The minutes of a run that recorded them, to two places.
    #[must_use]
    pub fn minutes_per_run(&self) -> Option<f64> {
        per(self.minutes, self.timed)
    }

    /// The agents of a run that recorded them, to two places.
    #[must_use]
    pub fn agents_per_run(&self) -> Option<f64> {
        per(self.agents, self.counted)
    }

    /// The cost of a run whose cost is usable, to two places.
    #[must_use]
    pub fn cost_per_run(&self) -> Option<f64> {
        per(self.cost, self.priced)
    }

    /// The host's dollars of a run it said them for, to two places.
    #[must_use]
    pub fn usd_per_run(&self) -> Option<f64> {
        per(self.usd, self.dollars)
    }
}

/// The kind of `r`, a run of the workflow named `name`: the name, then its depth and lens scope
/// where the record names them (`review (cli) · light · delta`).
fn key(name: &str, r: &Obj) -> Result<String, Utf16Error> {
    let mut key = name.to_owned();
    for k in ["depth", "lensScope"] {
        if let Some(v) = r.get(k).filter(|v| v.truthy()) {
            key.push_str(" · ");
            key.push_str(&v.to_js_string()?);
        }
    }
    Ok(key)
}

/// A run whose cost waits until every record is read: its stopped parts with it, or the ledger
/// of the run directory it names.
#[derive(Debug, Clone, PartialEq)]
pub struct Deferred {
    kind: String,
    /// Its run's key when it was filed in parts ([`crate::parts::part_key`]).
    key: Option<String>,
    pub(super) id: String,
    cost: Option<Js>,
    /// The run directory its record names (`cliRun`), and its time.
    pub(super) run: String,
    pub(super) ts: String,
    /// The workflow whose full-plan sums ([`super::plan`]) wait for the same cost.
    pub(super) flow: Option<(String, super::plan::Input)>,
}

/// Adds `r`, a finished run of the workflow named `name`, to its kind, and returns its price; the
/// cost of a run filed in parts, or of one whose record names a run directory and carries no
/// usable cost, waits in `deferred` for [`settle`].
/// # Errors
/// When the record's depth or lens scope cannot be represented as Unicode.
pub fn add(
    (id, r): (&str, &Obj),
    name: &str,
    kinds: &mut BTreeMap<String, Kind>,
    deferred: &mut Vec<Deferred>,
) -> Result<Option<Price>, Utf16Error> {
    let at = key(name, r)?;
    let kind = kinds.entry(at.clone()).or_default();
    kind.runs += 1;
    let stats = r.get("runtimeStats").and_then(Js::as_obj);
    let count = |k: &str| {
        stats
            .and_then(|s| s.get(k))
            .and_then(Js::as_num)
            .filter(|n| n.is_finite() && *n >= 0.0)
    };
    if let Some(m) = count("wallClockMinutes") {
        kind.timed += 1;
        kind.minutes += m;
    }
    if let Some(a) = count("agents") {
        kind.counted += 1;
        kind.agents += a;
    }
    let key = crate::parts::part_key(r);
    let run = r.text_units("cliRun").to_utf8_lossy();
    let cost = r.get("cost").cloned();
    if key.is_none() && (run.is_empty() || problem::problem(cost.as_ref()).is_none()) {
        let by = price(kind, cost.as_ref(), None);
        return Ok(Some(priced((id, at), by, cost, None)));
    }
    deferred.push(Deferred {
        kind: at,
        key,
        id: id.to_owned(),
        cost,
        run,
        ts: r.text_units("ts").to_utf8_lossy(),
        flow: None,
    });
    Ok(None)
}

/// The record cost of a deferred run: a run filed in parts by its parts' cost summed once
/// ([`Parts::cost_for`]), any other by its own.
#[must_use]
pub fn record_cost(d: &Deferred, parts: &Parts) -> Option<Js> {
    match &d.key {
        Some(key) => parts.cost_for(Some(key), &d.id, d.cost.clone()),
        None => d.cost.clone(),
    }
}

/// Prices a deferred run by its record `cost`, or by the ledger it took when it took one, and
/// returns the cost it was priced by with its price.
pub fn settle(
    kinds: &mut BTreeMap<String, Kind>,
    d: Deferred,
    cost: Option<Js>,
    took: Option<Spent>,
) -> (Option<Js>, Price) {
    let cost = took.map_or(cost, |s| Some(s.cost()));
    let by = price(
        kinds.entry(d.kind.clone()).or_default(),
        cost.as_ref(),
        took,
    );
    let price = priced((&d.id, d.kind), by, cost.clone(), took);
    (cost, price)
}

fn priced(
    (id, kind): (&str, String),
    by: Option<By>,
    cost: Option<Js>,
    took: Option<Spent>,
) -> Price {
    Price {
        run: id.to_owned(),
        kind,
        by,
        why: by
            .is_none()
            .then(|| why(cost.as_ref(), took.as_ref()))
            .flatten(),
        usd: took.filter(|_| by.is_some()).and_then(|s| s.usd),
        cost,
    }
}

/// Prices `kind` by `cost`, priced from the ledger `took` when it took one; how it was priced.
fn price(kind: &mut Kind, cost: Option<&Js>, took: Option<Spent>) -> Option<By> {
    match (why(cost, took.as_ref()), cost.and_then(Js::as_obj)) {
        (None, Some(c)) => {
            kind.priced += 1;
            kind.cost += problem::total(c);
            let Some(s) = took else {
                return Some(By::Record);
            };
            kind.ledger += 1;
            if let Some(usd) = s.usd {
                kind.dollars += 1;
                kind.usd += usd;
            }
            Some(By::Ledger)
        }
        (p, _) => {
            *kind
                .unpriced
                .entry(p.unwrap_or(Problem::Malformed))
                .or_default() += 1;
            None
        }
    }
}

#[cfg(test)]
mod tests;

//! The code graph's part of the list: its callers of the changed symbols, asked only of an index
//! of this repository made of a commit holding the review's base, and each caller's lines in head
//! that name the symbol.

use std::path::Path;
use std::time::{Duration, Instant};

use super::cbm::{Asked, Cbm, CbmError};
use super::fresh;
use super::symbols::Symbol;
use crate::cancel::Cancel;
use crate::project::CodeGraph;

mod ask;
#[cfg(test)]
mod budget_tests;
mod error;
mod found;
mod metrics;
mod owner;
mod recheck;
#[cfg(test)]
mod recheck_first_tests;
#[cfg(test)]
mod recheck_tests;
mod sites;
mod target;
mod whole;

pub use target::own as craft_project;

/// The part of the graph's budget kept for reading its index again once its callers are asked.
const RECHECK: Duration = Duration::from_secs(5);

pub(super) use ask::{ask, walk};
pub use error::GraphError;
pub use found::{graph_found, graph_of};
pub use metrics::Measured;
pub(super) use metrics::Read;
pub(super) use sites::graph_sites;
pub use whole::{Whole, is_test_file, whole_graph};

/// The graph brought to `top` and found ready to ask: its program, craft's own project, that
/// project's index and the deadline of the graph's budget, counted from when the index was found
/// ready, so the time its index took is not the questions'.
pub(super) struct Ready {
    cbm: Cbm,
    project: String,
    pub(super) index: super::cbm::Index,
    deadline: Instant,
    /// Whether the index was not ready as it stood when this run came: it waited for another
    /// review's index lock, or its own index changed the graph (a first index, another
    /// checkout's, or this one's moved on). A question the time cut in such a run was cut by the
    /// machine's indexing, not by this head, so its answer is not kept (realm @nick/craft, node
    /// #89).
    pub(super) unsettled: bool,
}

/// The graph indexed at `top` under craft's own project (realm @nick/craft, node #529) within the
/// graph's budget, its index lock under `locks`, until `cancel` is; why it is not ready otherwise:
/// the lock held past the budget, the index not done in time (left running), not ready, naming
/// no root, of another checkout than `top`, or made of a commit not holding `merge_base`.
///
/// # Errors
/// Why the graph is not ready to ask.
pub(super) fn ready(
    top: &Path,
    merge_base: &str,
    (g, locks): (&CodeGraph, &Path),
    cancel: &Cancel,
) -> Result<Ready, GraphError> {
    let cbm = Cbm::new(&g.tool).stopped_by(cancel).locked_in(locks);
    let indexed_by = Instant::now() + cbm.budget;
    let project = target::own(top)?;
    let checkout = top.display().to_string();
    // What the graph held before this run indexed: an incremental index that finds nothing
    // changed keeps its time (`indexed_at`), so the same time and root after it say the index
    // was ready as it stood.
    let before = match cbm.index(&project, indexed_by) {
        Ok(index) => Some(index),
        Err(CbmError::Stopped) => return Err(CbmError::Stopped.into()),
        Err(_) => None,
    };
    let waited = cbm
        .reindex(&checkout, &project, indexed_by)
        .map_err(|why| GraphError::Reindex {
            checkout: checkout.clone(),
            why,
        })?;
    let index = cbm.index(&project, indexed_by)?;
    target::of_this_checkout(&project, &index, top)?;
    fresh::stale(merge_base, &project, &index)?;
    let moved = before.is_none_or(|b| (&b.at, &b.root) != (&index.at, &index.root));
    Ok(Ready {
        // The questions' budget starts once the index is ready.
        deadline: Instant::now() + cbm.budget,
        cbm,
        project,
        index,
        unsettled: waited || moved,
    })
}

/// The question the callers ask, as an error about it names it.
const CALLERS: &str = "its callers were asked";

/// The longest a run holds the graph from its start: its index's budget, then its questions'
/// (each counted on its own, [`ready`]), and a share of one more for what neither bounds — the git
/// reads that place the index and the checkout. A run waiting for another of the same head waits
/// this long before it asks itself (realm @nick/craft, node #89).
pub(super) fn held_at_most(budget: Duration) -> Duration {
    budget * 2 + budget / 2
}

impl Ready {
    /// Whether another review holds the project's index lock now, indexing it while this run's
    /// answers were read: a question the time cut was cut by that index, not by this head (realm
    /// @nick/craft, node #89).
    pub(super) fn indexing_elsewhere(&self) -> bool {
        super::cbm::index_held(&self.cbm.locks, &self.project)
    }
}

#[cfg(test)]
impl Ready {
    /// What is left of the questions' budget.
    pub(super) fn time_left(&self) -> Duration {
        self.deadline.saturating_duration_since(Instant::now())
    }

    /// This, its questions' budget `left` from now.
    pub(super) fn with_left(self, left: Duration) -> Self {
        Self {
            deadline: Instant::now() + left,
            ..self
        }
    }
}

/// The callers of `found` the ready graph names, asked and the index read again within its budget
/// less `reserve` (what is kept for the metrics read, [`metrics::kept_for_metrics`]); why its answers are
/// not used: no answer, the budget above the reserve spent, or the index moved while they were
/// asked (node #533).
///
/// # Errors
/// Why the graph's callers are not in the list.
pub(super) fn graph_callers(
    r: &Ready,
    found: &[Symbol],
    reserve: Duration,
) -> Result<Asked, GraphError> {
    let (cbm, project, index) = (&r.cbm, &r.project, &r.index);
    let (left_out, asked): (Vec<&Symbol>, Vec<&Symbol>) =
        found.iter().partition(|s| index.leaves_out(&s.file));
    let symbols: Vec<(&str, &str)> = asked
        .iter()
        .map(|s| (s.name.as_str(), s.file.as_str()))
        .collect();
    // The callers stop short of the deadline less what is kept for the metrics read, so the index
    // can still be read once after them.
    let deadline = r.deadline.checked_sub(reserve).unwrap_or(r.deadline);
    let asked_until = deadline.checked_sub(RECHECK).unwrap_or(deadline);
    let spent = |e: CbmError| {
        if matches!(e, CbmError::TimeBound) {
            GraphError::Spent { what: CALLERS }
        } else {
            e.into()
        }
    };
    let mut out = match cbm.callers(project, &symbols, asked_until) {
        Ok(out) => out,
        // A first question the time cut is checked too, within the whole budget: the callers'
        // share may be spent, and one read of the index takes little of the metrics' floor.
        Err(e) if e.of_time() => {
            recheck::recheck(r, r.deadline, CALLERS)?;
            return Err(spent(e));
        }
        Err(e) => return Err(spent(e)),
    };
    // A question that failed before, otherwise than by time, is what cut the answer, however the
    // index then failed to be read again.
    recheck::recheck(r, deadline, CALLERS).map_err(|e| match (e, out.failed.clone()) {
        (GraphError::Unchecked { .. }, Some(first)) if !first.of_time() => first.into(),
        (e, _) => e,
    })?;
    let not_indexed = left_out
        .iter()
        .map(|s| format!("{} (file not indexed by the graph)", s.name));
    out.unasked.extend(not_indexed);
    if index.unindexed_cut {
        out.unasked.extend(unanswered(&asked, &out));
    }
    Ok(out)
}

/// The symbols of `asked` the graph named no caller of, each said as one whose file may not be
/// indexed: the graph's list of the files it left out was cut.
fn unanswered(asked: &[&Symbol], out: &Asked) -> Vec<String> {
    let called = |s: &Symbol| {
        out.callers
            .iter()
            .any(|c| c.symbol == s.name && c.defined_in == s.file)
    };
    asked
        .iter()
        .filter(|s| !called(s))
        .map(|s| {
            format!(
                "{} (no callers, and the graph's list of the files it left out was cut: its file \
                 may not be indexed)",
                s.name
            )
        })
        .collect()
}

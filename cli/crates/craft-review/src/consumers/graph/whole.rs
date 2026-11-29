//! The code graph of a whole project, as an audit's dimensions are given it (realm @nick/craft,
//! nodes #774, #529): found, indexed under craft's own project and checked as the review's
//! consumers list finds, indexes and checks it ([`super::ready`], the same budget and locks),
//! then asked its functions and the calls into them; the index read again after, so answers of
//! two indexes never mix (node #533). Each question fails alone: its part says why.

use std::path::Path;

use super::{GraphError, RECHECK, graph_found};
use crate::cancel::Cancel;
use crate::consumers::cbm::{Call, CbmError, Defined, Rows};
use crate::project::CodeGraph;

/// The questions asked, as an error about them names them.
const ASKED: &str = "the whole project's functions and calls were read";

/// What the graph said of a whole project: each question's rows or why it gave none, and the
/// files its index left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Whole {
    pub defined: Result<Rows<Defined>, String>,
    pub calls: Result<Rows<Call>, String>,
    pub unindexed: Vec<String>,
    pub unindexed_cut: bool,
}

/// Whether `path` is a test file: by any language's naming (`crate::paths`) or Cargo's layout.
#[must_use]
pub fn is_test_file(path: &str) -> bool {
    crate::paths::is_test_path(path) || crate::consumers::symbols::is_test_path(path)
}

/// The graph of the repository at `top` — the one the profiles under `projects` record, else
/// `probe` once it answers —, read whole within the graph's budget until `cancel` is.
///
/// # Errors
/// Why the graph is not to be asked, could not be brought to this checkout, or moved meanwhile.
pub fn whole_graph(
    top: &Path,
    (projects, probe): (Option<&Path>, &str),
    cancel: &Cancel,
) -> Result<Whole, GraphError> {
    let locks = crate::consumers::make::locks_beside(projects);
    let g = graph_found(projects, top, probe)?;
    read_whole(top, (&g, &locks), cancel)
}

/// A question's error as the read names it: the budget spent, said as such.
fn spent(e: CbmError) -> GraphError {
    if matches!(e, CbmError::TimeBound) {
        GraphError::Spent { what: ASKED }
    } else {
        e.into()
    }
}

fn said(e: CbmError) -> String {
    spent(e).to_string()
}

/// [`whole_graph`] of the graph `g`, its index locks under `locks`. An audit reads the checkout as
/// it stands, so the index must hold its HEAD.
pub(in crate::consumers) fn read_whole(
    top: &Path,
    (g, locks): (&CodeGraph, &Path),
    cancel: &Cancel,
) -> Result<Whole, GraphError> {
    let r = super::ready(top, "HEAD", (g, locks), cancel)?;
    let until = r.deadline.checked_sub(RECHECK).unwrap_or(r.deadline);
    let defined = r.cbm.defined(&r.project, until).map_err(said);
    let calls = r.cbm.calls_into(&r.project, until).map_err(said);
    let after = r.cbm.index(&r.project, r.deadline).map_err(spent)?;
    if (&after.at, &after.root) != (&r.index.at, &r.index.root) {
        return Err(GraphError::Moved {
            project: r.project,
            during: ASKED,
        });
    }
    Ok(Whole {
        defined,
        calls,
        unindexed: r.index.unindexed.clone(),
        unindexed_cut: r.index.unindexed_cut,
    })
}

#[cfg(test)]
#[path = "whole_tests.rs"]
mod tests;

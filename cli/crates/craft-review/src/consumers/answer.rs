//! What the code graph's two questions came to, as the list takes them, and whether a later run
//! of the same head may take it as it is ([`super::kept`], realm @nick/craft, node #89).

use serde::{Deserialize, Serialize};

use super::Consumers;
use super::cbm::{Asked, CbmError};
use super::graph::{self, GraphError, Ready};
use super::symbols::Symbol;
use crate::gate::lines::Lines;

/// The graph's part of a list: whether its index was ready and stayed this checkout's, its
/// callers when asked or why the graph is no source, and its numbers when read or why not.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Answer {
    pub(super) indexed: bool,
    pub(super) callers: Option<Asked>,
    pub(super) skipped: String,
    pub(super) read: Option<graph::Read>,
    pub(super) metrics_failed: String,
}

/// Whether an answer that failed this way may stand for a later run of the same head: a question
/// past the budget or its own limit is the partial answer this head keeps, so its repeats agree,
/// and the graph holding no numbers is its index's own; anything else — the program not run, its
/// output unread, an error or no answer from it, an index another run moved, a stop — is this
/// host's at this moment, asked again next run.
fn lasting(why: &GraphError) -> bool {
    matches!(why, GraphError::Spent { .. } | GraphError::NoNumbers)
        || matches!(why, GraphError::Cbm(e) if e.of_time())
}

/// Whether an answer a question failed `why` in may be kept: the failure [`lasting`], and the
/// index not taken only after waiting for another review's lock out of the budget (`contended`),
/// which cut it, not this head.
fn keeps(why: &GraphError, contended: bool) -> bool {
    lasting(why) && !contended
}

impl Answer {
    /// What asking `ready` of `found` (and, when `metrics`, of the numbers `changed` touches) came
    /// to, and whether it may be kept for a later run of the same head: only an index that was
    /// ready, whose every question answered, or failed in a way [`lasting`] keeps without having
    /// waited for another review's index lock out of its budget.
    pub(super) fn of(
        ready: Result<Ready, GraphError>,
        found: &[Symbol],
        changed: &Lines,
        metrics: bool,
    ) -> (Self, bool) {
        let r = match ready {
            Ok(r) => r,
            Err(why) => {
                let skipped = why.to_string();
                return (
                    Self {
                        skipped,
                        ..Self::default()
                    },
                    false,
                );
            }
        };
        let (asked, read) = graph::ask(&r, found, changed, metrics);
        let mut out = Self {
            indexed: true,
            ..Self::default()
        };
        let contended = r.contended;
        // A failure after the first question rides inside the answer; it decides as one before.
        let mut later: Vec<&CbmError> = Vec::new();
        if let Ok(Some(a)) = &asked {
            later.extend(a.failed.as_ref());
        }
        if let Some(Ok(r)) = &read {
            later.extend(&r.failed);
        }
        let mut keep = later
            .into_iter()
            .all(|why| keeps(&GraphError::Cbm(why.clone()), contended));
        let mut failed = |why: GraphError| {
            // An index that moved meanwhile may be another checkout's now.
            out.indexed &= !matches!(why, GraphError::Moved { .. });
            keep &= keeps(&why, contended);
            why.to_string()
        };
        let (callers, skipped) = match asked {
            Ok(a) => (a, String::new()),
            Err(why) => (None, failed(why)),
        };
        let (read, metrics_failed) = match read {
            Some(Ok(r)) => (Some(r), String::new()),
            Some(Err(why)) => (None, failed(why)),
            None => (None, String::new()),
        };
        out.callers = callers;
        out.skipped = skipped;
        out.read = read;
        out.metrics_failed = metrics_failed;
        (out, keep)
    }

    /// Whether the graph left something unasked or unread: its budget spent, a symbol or a file
    /// it was not asked of or did not wholly read.
    pub(super) fn partial(&self) -> bool {
        !self.skipped.is_empty()
            || !self.metrics_failed.is_empty()
            || self.callers.as_ref().is_some_and(|a| !a.unasked.is_empty())
            || self.read.as_ref().is_some_and(|r| !r.unread.is_empty())
    }

    /// This answer into `out`, the list its callers were merged into.
    pub(super) fn into_list(self, out: &mut Consumers) {
        if let Some(a) = self.callers {
            out.graph_truncated = a.truncated;
            out.graph_unasked = a.unasked;
        }
        out.graph_skipped = self.skipped;
        if let Some(r) = self.read {
            (out.metrics, out.metrics_unread, out.metrics_empty) = (r.measured, r.unread, r.empty);
        }
        out.metrics_failed = self.metrics_failed;
        out.graph_indexed = self.indexed;
    }
}

#[cfg(test)]
#[path = "answer_tests.rs"]
mod tests;

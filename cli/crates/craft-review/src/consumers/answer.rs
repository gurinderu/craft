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
    /// Whether a later run of the same head asks again and may get more: a question failed, or the
    /// time cut one and the answer is not kept ([`super::kept`] says once it is). What the graph
    /// leaves out of every answer is none of it. Never kept, as no such answer is.
    #[serde(skip)]
    pub(super) again: bool,
    /// The commit the index named when it was found ready: never kept, only checked before a keep.
    #[serde(skip)]
    pub(super) head: String,
}

/// Whether an answer that failed this way may stand for a later run of the same head: a question
/// past the budget or its own limit is the partial answer this head keeps, so its repeats agree,
/// and the graph holding no numbers is its index's own; anything else — the program not run, its
/// output unread, an error or no answer from it, an index another run moved or one not read again
/// after the questions, a stop — is this host's at this moment, asked again next run.
fn lasting(why: &GraphError) -> bool {
    matches!(why, GraphError::NoNumbers) || timed(why)
}

/// Whether the time cut the question that failed `why`.
fn timed(why: &GraphError) -> bool {
    matches!(why, GraphError::Spent { .. }) || matches!(why, GraphError::Cbm(e) if e.of_time())
}

/// Whether an answer a question failed `why` in may be kept: a graph holding no numbers stands
/// regardless; a time cut stands only in a run whose index was ready as it stood when it came
/// (not `unsettled`), since one that had to index, or wait for another review indexing, had its
/// time cut by the machine, not by this head.
fn keeps(why: &GraphError, unsettled: bool) -> bool {
    matches!(why, GraphError::NoNumbers) || (lasting(why) && !unsettled)
}

impl Answer {
    /// What a stopped run leaves as the graph's answer: never kept.
    pub(super) fn stopped() -> Self {
        Self {
            skipped: crate::cancel::STOPPED.to_owned(),
            again: true,
            ..Self::default()
        }
    }

    /// What asking `ready` of `found` (and, when `metrics`, of the numbers `changed` touches) came
    /// to, and whether it may be kept for a later run of the same head: only an index that was
    /// ready, whose every question answered, or failed in a way [`keeps`] keeps. The answer
    /// carries the commit the index named, which a keep checks against the key's head, and reads as
    /// asked again when the time cut it, until it is kept.
    pub(super) fn of(
        ready: Result<Ready, GraphError>,
        found: &[Symbol],
        changed: &Lines,
        metrics: bool,
    ) -> (Self, bool) {
        let r = match ready {
            Ok(r) => r,
            Err(why) => {
                return (
                    Self {
                        skipped: why.to_string(),
                        again: !matches!(why, GraphError::NothingToAsk),
                        ..Self::default()
                    },
                    false,
                );
            }
        };
        let (asked, read) = graph::ask(&r, found, changed, metrics);
        let mut out = Self {
            indexed: true,
            head: r.index.head.clone(),
            ..Self::default()
        };
        // Read once the questions and the index's second read are done: another review indexing
        // now cut them as much as one this run waited for.
        let unsettled = r.unsettled || r.indexing_elsewhere();
        // A failure after the first question rides inside the answer; it decides as one before.
        let mut later: Vec<&CbmError> = Vec::new();
        if let Ok(Some(a)) = &asked {
            later.extend(a.failed.as_ref());
        }
        if let Some(Ok(r)) = &read {
            later.extend(&r.failed);
        }
        let mut cut = later.iter().any(|why| why.of_time());
        let mut keep = later
            .into_iter()
            .all(|why| keeps(&GraphError::Cbm(why.clone()), unsettled));
        let mut failed = |why: GraphError| {
            // An index that moved meanwhile may be another checkout's now.
            out.indexed &= !matches!(why, GraphError::Moved { .. });
            keep &= keeps(&why, unsettled);
            cut |= timed(&why);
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
        out.again = cut || !keep;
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
        out.graph_again = self.again;
    }
}

#[cfg(test)]
#[path = "answer_tests.rs"]
mod tests;

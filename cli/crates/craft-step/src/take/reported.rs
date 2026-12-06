//! A missing answer named by the error its host reported (realm @nick/craft, node #639): a task
//! whose host failed for its provider — not for want of an answer file — says so in its failure
//! and the run's record, rather than only that no answer came back. Its retry's prompt says only
//! that the host reported an error ([`for_the_agent`]): the host's words may quote the provider or
//! the reviewed repository, and never reach the agent's instruction.

use std::borrow::Cow;

use super::NOT_SUBMITTED;
use crate::handoff::NO_ANSWER;
use crate::kind::Kind;
use crate::task::Task;

/// Names in the failure of each task of `reported` (`<task id>=<line>`, the host's own error line)
/// whose agent gave no answer what its host reported — no answer file, or none among the answers
/// handed in. Another failure keeps its own reason; an entry with no `=`, a blank line or an id
/// that is no such task is passed over.
pub fn name_host_errors<K: Kind>(tasks: &mut [Task<K>], reported: &[String]) {
    for (id, line) in reported.iter().filter_map(|r| r.split_once('=')) {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        for task in tasks.iter_mut().filter(|t| t.id == id) {
            if let Some(missing) = task
                .error
                .as_deref()
                .filter(|e| *e == NO_ANSWER || *e == NOT_SUBMITTED)
            {
                task.error = Some(format!("{missing}{HOST_REPORTED}{line}"));
            }
        }
    }
}

/// How a task's failure opens the error its host reported.
const HOST_REPORTED: &str = "; its host reported: ";

/// A task's failure as its retry's prompt says it: the error its host reported left out, said
/// only to have been reported.
#[must_use]
pub fn for_the_agent(error: &str) -> Cow<'_, str> {
    match error.split_once(HOST_REPORTED) {
        Some((missing, _)) => Cow::Owned(format!("{missing}; its host reported an error")),
        None => Cow::Borrowed(error),
    }
}

#[cfg(test)]
mod tests;

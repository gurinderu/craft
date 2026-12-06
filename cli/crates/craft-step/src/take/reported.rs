//! A missing answer named by the error its host reported (realm @nick/craft, node #639): a task
//! whose host failed for its provider — not for want of an answer file — says so in its failure,
//! its retry's prompt and the run's record, rather than only that no answer came back.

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
                task.error = Some(format!("{missing}; its host reported: {line}"));
            }
        }
    }
}

#[cfg(test)]
mod tests;

//! Why a dimension none of whose tasks answered with evidence did not run, in one line.

use craft_step::TaskState;

use crate::state::Task;

/// Why a blocked task failed, as [`craft_review::blocked::failure`] words it.
const BLOCKED: &str = "could not review: ";

/// Why the tasks of a dimension none of which answered with evidence gave it nothing.
pub(super) fn why_not(tasks: &[&Task]) -> String {
    let Some(last) = tasks.last() else {
        return "no agent was handed it".to_owned();
    };
    if last.state == TaskState::Pending {
        return "its agent has not answered yet".to_owned();
    }
    if last.abandoned {
        return "its agent was abandoned at its deadline".to_owned();
    }
    let error = last.error.as_deref().unwrap_or_default();
    if let Some(what) = error.strip_prefix(BLOCKED) {
        return format!("it said it could not run: {what}");
    }
    if last.state == TaskState::Answered {
        return "its answer names no evidence of what it read and ran".to_owned();
    }
    if error.is_empty() {
        "its agent gave no answer".to_owned()
    } else {
        format!("its agent gave no answer — {error}")
    }
}

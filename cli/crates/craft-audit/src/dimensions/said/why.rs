//! Why a dimension none of whose tasks answered with evidence did not run, in one line.

use craft_step::TaskState;

use crate::state::Task;

/// Why a blocked task failed, as [`craft_review::blocked::failure`] words it.
const BLOCKED: &str = "could not review: ";

pub(super) fn unavailable(task: &Task) -> bool {
    task.state == TaskState::Failed
        && !task.abandoned
        && task.marks.rubric_missing.is_empty()
        && task
            .error
            .as_deref()
            .is_some_and(|e| e.starts_with(BLOCKED))
}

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
        if let Some(why) = last
            .answer
            .as_ref()
            .and_then(|a| crate::prompts::rubric::unread(last, a))
        {
            return why;
        }
        return "its answer names no evidence of what it read and ran".to_owned();
    }
    if error.is_empty() {
        "its agent gave no answer".to_owned()
    } else {
        format!("its agent gave no answer — {error}")
    }
}

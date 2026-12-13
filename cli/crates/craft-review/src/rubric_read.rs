//! Whether each judging lens read its rubric: a lens answers `rubricRead`, the files it read whole
//! with the Read tool. One whose prompt points it at a skill file and whose answer names no
//! `SKILL.md` may have judged without its rubric — a partial `head` or no read at all — and the
//! report names it as degraded; the verdict stands, since what it found is still verified. A metrics
//! lens judges from the graph's numbers alone and is not asked, and a lens shown no skill file —
//! the plugin root unknown — is named once, by the report's note on the skills no path was found
//! for, not again here.

use serde_json::Value;

use crate::profile::Profile;
use crate::prompts::PromptContext;
use crate::state::{Task, TaskKind, TaskState};

/// The answer's field.
pub const FIELD: &str = "rubricRead";

/// Whether `answer` names a skill file it read whole.
fn read_one(answer: &Value) -> bool {
    answer
        .get(FIELD)
        .and_then(Value::as_array)
        .is_some_and(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .any(|p| p.trim().ends_with("SKILL.md"))
        })
}

/// Whether the answered lens `task` was shown a skill file and named none it read whole; false for
/// a task of another kind, unanswered, or a metrics lens, which is not asked.
#[must_use]
pub fn judged_without(ctx: &PromptContext, task: &Task, profiles: &[Profile]) -> bool {
    if task.state != TaskState::Answered {
        return false;
    }
    let (TaskKind::Lens { profile, lens, .. } | TaskKind::CriticLens { profile, lens, .. }) =
        &task.kind
    else {
        return false;
    };
    let metrics = profiles
        .iter()
        .any(|p| &p.id == profile && p.metrics_only(lens));
    !metrics
        && crate::prompts::skills::names_found_skill(ctx, &task.prompt)
        && !task.answer.as_ref().is_some_and(read_one)
}

/// The degraded note naming the answered lenses among `tasks` that read no rubric file whole;
/// `None` when each did.
#[must_use]
pub fn unread(ctx: &PromptContext, tasks: &[Task], profiles: &[Profile]) -> Option<String> {
    let names: Vec<String> = tasks
        .iter()
        .filter(|t| judged_without(ctx, t, profiles))
        .map(|t| t.label.clone())
        .collect();
    (!names.is_empty()).then(|| {
        format!(
            "{} lens task(s) named no rubric file they read whole (`{FIELD}`), so they may have \
             judged without their rubric: {}",
            names.len(),
            names.join(" · ")
        )
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::read_one;

    #[test]
    fn only_a_skill_file_read_whole_counts() {
        assert!(read_one(
            &json!({"rubricRead": ["/p/skills/rust-review/SKILL.md"]})
        ));
        assert!(!read_one(
            &json!({"rubricRead": ["/p/skills/rust-review/rules.md"]})
        ));
        assert!(!read_one(&json!({"rubricRead": []})));
        assert!(!read_one(&json!({"findings": []})));
    }
}

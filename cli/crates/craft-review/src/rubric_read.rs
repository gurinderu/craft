//! Whether each judging lens read its rubric: a lens answers `rubricRead`, the files it read whole
//! with the Read tool. Rubrics compiled into craft and inlined directly into the prompt are already
//! delivered and need no disk read. A lens whose prompt still points it at an external specialty
//! skill file (in `SKILL FILES:`) and whose answer names no `SKILL.md` may have judged without it —
//! a partial `head` or no read at all — and the report names it as degraded; the verdict stands,
//! since what it found is still verified. A metrics lens judges from the graph's numbers alone and
//! is not asked, and a lens shown no skill file — the plugin root unknown — is named once, by the
//! report's note on the skills no path was found for, not again here.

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
    use std::path::Path;

    use serde_json::json;

    use super::{judged_without, read_one};
    use crate::plan::Plan;
    use crate::profile::Profile;
    use crate::prompts::{LensIn, PromptContext, lens_prompt};
    use crate::state::{Task, TaskKind, TaskState};

    fn answered_lens(lens: &str, prompt: String, rubric_read: &[&str]) -> Task {
        let mut t = Task::new(
            lens.into(),
            lens.into(),
            prompt,
            crate::agent::Model::Opus,
            json!({}),
            TaskKind::Lens {
                profile: "rust".into(),
                lens: lens.into(),
                round: 1,
                slice: None,
                with: Vec::new(),
            },
        );
        t.state = TaskState::Answered;
        t.answer = Some(json!({"lens": lens, "findings": [], "rubricRead": rubric_read}));
        t
    }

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

    #[test]
    fn inlined_rubric_needs_no_disk_read_while_external_specialty_skill_still_requires_it() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../integrations/claude-code");
        let ctx = PromptContext {
            craft_root: Some(root.display().to_string()),
            ..PromptContext::fixture("/work/repo", "origin/main")
        };
        let rust = Profile::load("rust").unwrap();
        let profiles = [rust.clone()];
        let plan: Plan = serde_json::from_value(json!({
            "sizeBucket": "small", "lenses": ["correctness", "safety"], "maxRounds": 1,
            "verifyVotes": 1, "isLibrary": false, "securitySensitive": false, "intent": "",
            "spec": "", "churn": [], "repoRules": [], "surfaceDropped": [], "lightSkipped": []
        }))
        .unwrap();
        let pathspec = rust.pathspec(&[]);
        let render = |lens: &str| {
            lens_prompt(
                &ctx,
                &LensIn {
                    profile: &rust,
                    lens,
                    plan: &plan,
                    pathspec: &pathspec,
                    prior: "none yet",
                },
            )
            .unwrap()
        };

        // `correctness` has all rubrics inlined and no external specialty skill.
        let corr = answered_lens("correctness", render("correctness"), &[]);
        assert!(
            !judged_without(&ctx, &corr, &profiles),
            "inlined rubric must not trigger judged_without"
        );

        // `safety` still mentions external specialty skill `rust-unsafe`.
        let safety_missing = answered_lens("safety", render("safety"), &[]);
        assert!(
            judged_without(&ctx, &safety_missing, &profiles),
            "missing non-inlined specialty skill must still trigger judged_without"
        );
        let safety_read = answered_lens(
            "safety",
            render("safety"),
            &["/p/skills/rust-unsafe/SKILL.md"],
        );
        assert!(
            !judged_without(&ctx, &safety_read, &profiles),
            "reading the external specialty skill satisfies rubric_read"
        );
    }
}

//! Tasks and answers travel as files, never through a model's copy (realm @nick/craft, node #453),
//! as every kind of run lays them out ([`craft_step::handoff`]): the review renders each pending
//! task's prompt with the skills it names — a lens's with what of them is not its own —, and, when
//! its schema asks, the note on saying it could not look.

use std::path::Path;

pub use craft_step::handoff::{answers_dir, tasks_dir};

use crate::Error;
use crate::blocked;
use crate::state::{RunState, Task, TaskKind};

/// Marks each pending task whose rubrics are all inlined and which needs no external `skills/`
/// files on disk (not `installed_only`, no consumer agent, no `SKILL FILES:` block, and no lens
/// catalogue file), so host drivers decide `needs_skills` from trusted task metadata rather than
/// scraping rendered prompts containing untrusted repository text.
///
/// # Errors
/// When the profiles cannot be loaded.
pub(crate) fn mark_inline_only(run: &mut RunState) -> Result<(), Error> {
    if run.context.installed_only {
        for task in &mut run.tasks {
            if task.pending() {
                task.flags.inline_only = false;
            }
        }
        return Ok(());
    }
    let profiles = crate::profile::Profile::all()?;
    for task in &mut run.tasks {
        if !task.pending() {
            continue;
        }
        if !supports_inline_rubrics(&task.kind) {
            task.flags.inline_only = false;
            continue;
        }
        let needs_external_or_metrics = task.kind.lens_members().is_some_and(|(lens, members)| {
            members.iter().any(|pid| {
                profiles
                    .iter()
                    .find(|p| p.id == *pid)
                    .and_then(|p| p.lens(lens))
                    .is_some_and(|l| l.catalogue.is_some() || l.metrics)
            })
        });
        let has_inlined = !crate::rubric_inline::inlined_skills(&task.prompt).is_empty();
        let needs_skill_block =
            !crate::prompts::skills::block(&run.context, &task.prompt).is_empty();
        task.flags.inline_only = task.consumer_agent.is_none()
            && !needs_external_or_metrics
            && has_inlined
            && !needs_skill_block;
    }
    Ok(())
}

/// Whether `kind` is a task kind that inlines rubrics (lenses, verifiers, adjudicators); all other
/// task kinds (`Scout`, `Seam`, `Dedup`, `Touched`, `CarryCheck`, `Recall`, `RedTeam`, `MatchJudge`,
/// `RuleJudge`, `Warmup`, `Critic`, `Extra`) never set `inline_only`.
fn supports_inline_rubrics(kind: &TaskKind) -> bool {
    matches!(
        kind,
        TaskKind::Lens { .. }
            | TaskKind::CriticLens { .. }
            | TaskKind::Verify { .. }
            | TaskKind::VerifyBatch { .. }
            | TaskKind::Adjudicate { .. }
    )
}

/// Writes every pending task's prompt (a retry's with why its last answer was refused) and schema,
/// and makes the answers directory.
///
/// # Errors
/// When a task id is not file-safe, a prompt's content is missing, or a file cannot be written.
pub(crate) fn write_pending(dir: &Path, run: &RunState) -> Result<(), Error> {
    craft_step::handoff::write_pending(dir, &run.tasks, |task: &Task| {
        let skills = crate::prompts::skills::block(&run.context, &task.prompt);
        let scope = if is_lens(&task.kind) && !skills.is_empty() {
            crate::prompts::skills::lens_scope()?
        } else {
            String::new()
        };
        Ok(format!(
            "{}{skills}{scope}{}",
            task.prompt_text(),
            blocked::note(&task.schema)?
        ))
    })
}

/// Whether a task of `kind` is a lens, judging by its rubric: a lens of the roster or a critic's.
fn is_lens(kind: &TaskKind) -> bool {
    matches!(kind, TaskKind::Lens { .. } | TaskKind::CriticLens { .. })
}

#[cfg(test)]
#[path = "handoff_tests.rs"]
mod tests;

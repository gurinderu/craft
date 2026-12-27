//! The craft installation every task's rubrics are read from (realm @nick/craft, #714): unknown,
//! no task is handed out, since each would be INCOMPLETE before its agent ran; moved, a resume
//! binds what it hands out from then on against the root its invocation names.

use std::path::Path;

use craft_review::prompts::holds_skills;

use craft_step::TaskState;

use super::task::Render;
use crate::AuditError;
use crate::state::AuditState;

/// What a run whose installation is unknown says, in its step and its report.
pub const UNROOTED: &str = "INCOMPLETE: no agent was handed out — the craft installation root is \
     unknown (none was named, or the one named holds no `skills/review-rules/SKILL.md`), and every task \
     must read its rubrics from the installation. Resume naming it: \
     `--craft-root <the craft plugin directory>` (or `CRAFT_ROOT`) on `craft audit submit --resume` \
     or `craft audit run --run`.";

/// Why a pending task was not handed out again under a moved installation, before what it lacks.
pub const UNRENDERED: &str = "not handed out again under the moved craft installation, which \
     cannot render it: ";

/// Whether the run knows where its installation is: a root it names that holds the review's skills, as
/// [`rehome`] and the prompts' skill files take one.
#[must_use]
pub fn known(s: &AuditState) -> bool {
    s.args
        .craft_root
        .as_deref()
        .is_some_and(|r| !r.is_empty() && holds_skills(Path::new(r)))
}

/// Whether nothing may be handed out, as the installation is unknown; says so in the run's notes.
pub(crate) fn unrooted(s: &mut AuditState) -> bool {
    if known(s) {
        return false;
    }
    craft_step::take::note(&mut s.notes, &[UNROOTED.to_owned()]);
    true
}

/// Takes `given`, the root the invocation names, in place of the saved one when it holds the
/// review's skills and differs from it; says whether it did. A root holding none of them is no
/// installation, and the saved one is kept.
pub(crate) fn rehome(s: &mut AuditState, given: Option<&str>) -> bool {
    let Some(root) = given.filter(|r| !r.is_empty()) else {
        return false;
    };
    if s.args.craft_root.as_deref() == Some(root) || !holds_skills(Path::new(root)) {
        return false;
    }
    s.args.craft_root = Some(root.to_owned());
    s.notes.retain(|n| n != UNROOTED);
    true
}

/// Renders each task still pending again against the run's current installation and binds its
/// rubric there, as it is handed out again under it: a memory task, whose prompt names no
/// installation, only has its rubric bound again; one this craft can no longer render is never
/// handed out with its old prompt, which names the old root — it fails, a degraded note naming it
/// and why, and the run goes on.
///
/// # Errors
/// When the profiles cannot be read or a prompt this craft can render fails to.
pub(crate) fn rebind(s: &mut AuditState) -> Result<(), AuditError> {
    let ctx = super::context(s);
    let profiles = crate::scout::profiles()?;
    let pool = crate::pool::pool(&s.seeds, &s.tasks, &s.scout);
    let mut fresh = Vec::new();
    for (k, task) in s.tasks.iter().enumerate().filter(|(_, t)| t.pending()) {
        fresh.push((k, super::task::of(s, &ctx, &profiles, &pool, &task.kind)?));
    }
    let mut gone = Vec::new();
    for (k, rendered) in fresh {
        let Some(task) = s.tasks.get_mut(k) else {
            continue;
        };
        match rendered {
            Render::Prompt(r) => {
                task.prompt = r.prompt;
                super::rubric::bind(&ctx, task, &r.own);
            }
            Render::Kept => super::rubric::rebind(&ctx, task),
            Render::Gone(why) => {
                task.state = TaskState::Failed;
                task.error = Some(format!("{UNRENDERED}{why}"));
                gone.push(format!(
                    "{}: {UNRENDERED}{why}; failed, so the run goes on without it",
                    task.id
                ));
            }
        }
    }
    craft_step::take::note(&mut s.degraded, &gone);
    Ok(())
}

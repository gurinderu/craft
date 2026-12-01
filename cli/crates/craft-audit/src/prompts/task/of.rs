//! What a task already handed out is handed out with again, as [`super::super::root::rebind`]
//! binds it to a moved installation.

use craft_review::content::ContentError;
use craft_review::profile::Profile;
use craft_review::prompts::PromptContext;

use super::Render;
use crate::kind::AuditKind;
use crate::plan::Job;
use crate::pool::Pooled;
use crate::state::AuditState;

/// The prompt of dimension `name` over the run; [`Render::Gone`] for a name this craft ships no
/// dimension of.
fn dimension_of(s: &AuditState, ctx: &PromptContext, name: &str) -> Result<Render, ContentError> {
    if !super::super::ships(name) {
        return Ok(Render::Gone(format!(
            "this craft ships no dimension `{name}`"
        )));
    }
    super::dimension(s, ctx, name).map(Render::Prompt)
}

/// What a task of `kind` is handed out with over the run: its prompt; [`Render::Kept`] for a memory
/// task, whose prompt names no installation; [`Render::Gone`], with why, for one this craft can no
/// longer render — a profile, lens, batch or dimension it no longer holds.
///
/// # Errors
/// When a prompt it can render fails to, its content broken.
pub(crate) fn of(
    s: &AuditState,
    ctx: &PromptContext,
    profiles: &[Profile],
    pool: &[Pooled],
    kind: &AuditKind,
) -> Result<Render, ContentError> {
    match kind {
        AuditKind::Lens {
            profile,
            lens: l,
            batch,
        } => {
            let job = Job {
                profile: profile.clone(),
                lens: l.clone(),
                batch: *batch,
            };
            super::lens(s, ctx, profiles, &job)
        }
        AuditKind::Dimension { name } => dimension_of(s, ctx, name),
        AuditKind::Verify { profile, findings } => {
            super::verifier(s, ctx, profiles, pool, (profile, findings))
        }
        AuditKind::Recall { .. } | AuditKind::Match | AuditKind::Rule => Ok(Render::Kept),
    }
}

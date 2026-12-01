//! A task's prompt rendered from what the run keeps — its scout, seeds, dimensions and pool — so a
//! task is handed out with the same text whether it is new or bound again to a moved installation
//! (realm @nick/craft, #714).

use craft_review::content::ContentError;
use craft_review::profile::Profile;
use craft_review::prompts::PromptContext;
use serde_json::Value;

use crate::batch::Tracked;
use crate::plan::{self, Job};
use crate::pool::Pooled;
use crate::state::AuditState;

mod of;

pub(crate) use of::of;

/// A task's prompt, and the text of craft's own in it that its rubric is bound by.
pub(crate) struct Rendered {
    pub prompt: String,
    pub own: String,
}

/// What a task is handed out with over the run.
pub(crate) enum Render {
    /// Its prompt, rendered anew.
    Prompt(Rendered),
    /// A memory task's: its prompt names no installation, so only its rubric is bound again.
    Kept,
    /// None: this craft can no longer render it, and why.
    Gone(String),
}

/// The gate's seeds of `profile` in `files`: what the tools already reported where a lens reads.
fn seeds_in<'a>(seeds: &'a [Value], profile: &str, files: &[Tracked]) -> Vec<&'a Value> {
    let at = |f: &Value, k: &str| {
        f.get(k)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    seeds
        .iter()
        .filter(|f| at(f, "profile") == profile && files.iter().any(|t| t.path == at(f, "file")))
        .collect()
}

fn no_profile(profile: &str) -> Render {
    Render::Gone(format!("this craft has no profile `{profile}`"))
}

/// The prompt of `job` over the files of its batch it reads, told the gate's seeds there; gone
/// when the run's profiles or scout no longer hold its profile, lens or batch.
pub(crate) fn lens(
    s: &AuditState,
    ctx: &PromptContext,
    profiles: &[Profile],
    job: &Job,
) -> Result<Render, ContentError> {
    let Some(p) = plan::profile(profiles, &job.profile) else {
        return Ok(no_profile(&job.profile));
    };
    let Some(l) = p.lens(&job.lens) else {
        let why = format!(
            "this craft's profile `{}` has no lens `{}`",
            job.profile, job.lens
        );
        return Ok(Render::Gone(why));
    };
    let Some(b) = plan::batch(&s.scout, job) else {
        let why = format!(
            "the run's scout holds no batch {} of `{}`",
            job.batch + 1,
            job.profile
        );
        return Ok(Render::Gone(why));
    };
    let files = plan::read_by(p, &job.lens, b);
    let seeds = seeds_in(&s.seeds, &job.profile, &files);
    Ok(Render::Prompt(Rendered {
        prompt: super::lens_prompt(ctx, p, l, &files, &seeds)?,
        own: super::lens_prompt(ctx, p, l, &[], &[])?,
    }))
}

/// The prompt of dimension `name` over the run.
pub(crate) fn dimension(
    s: &AuditState,
    ctx: &PromptContext,
    name: &str,
) -> Result<Rendered, ContentError> {
    Ok(Rendered {
        prompt: super::dimension_prompt(ctx, s, name)?,
        own: super::dimension_own(ctx, name)?,
    })
}

/// The prompt of the verifier of `profile`'s findings at `group` in `pool`, told how the gate ran
/// its tool when the group holds a seed; gone when the run's profiles no longer hold `profile`.
pub(crate) fn verifier(
    s: &AuditState,
    ctx: &PromptContext,
    profiles: &[Profile],
    pool: &[Pooled],
    (profile, group): (&str, &[usize]),
) -> Result<Render, ContentError> {
    let Some(p) = plan::profile(profiles, profile) else {
        return Ok(no_profile(profile));
    };
    let findings: Vec<&Value> = group
        .iter()
        .filter_map(|&i| pool.get(i).map(|f| &f.finding))
        .collect();
    // The seeds lead the pool: a group holding one is told how the gate ran its tool.
    let gate = if group.iter().any(|&i| i < s.seeds.len()) {
        s.gate.provenance(profile)
    } else {
        ""
    };
    Ok(Render::Prompt(Rendered {
        prompt: super::verify_prompt(ctx, p, &findings, gate)?,
        own: super::verify_own(ctx, p, &findings, gate)?,
    }))
}

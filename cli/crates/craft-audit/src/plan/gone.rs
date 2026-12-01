//! Whether this craft can run a job a run planned: one started under another craft may name a
//! profile or lens this one no longer ships (realm @nick/craft, #714).

use craft_review::profile::{Lens, Profile};

use super::{Job, batch, profile};
use crate::batch::Batch;
use crate::scout::Scouted;

/// Why this craft cannot run what profile `id` names: it ships no such profile.
#[must_use]
pub fn no_profile(id: &str) -> String {
    format!("this craft has no profile `{id}`")
}

/// The profile, lens and batch `job` runs with, or why this craft cannot run it: a profile or
/// lens it no longer ships, or a batch the run's scout does not hold.
///
/// # Errors
/// Why, in one line, when this craft cannot run `job`.
pub fn resolve<'a>(
    profiles: &'a [Profile],
    scout: &'a Scouted,
    job: &Job,
) -> Result<(&'a Profile, &'a Lens, &'a Batch), String> {
    let p = profile(profiles, &job.profile).ok_or_else(|| no_profile(&job.profile))?;
    let l = p.lens(&job.lens).ok_or_else(|| {
        format!(
            "this craft's profile `{}` has no lens `{}`",
            job.profile, job.lens
        )
    })?;
    let b = batch(scout, job).ok_or_else(|| {
        format!(
            "the run's scout holds no batch {} of `{}`",
            job.batch + 1,
            job.profile
        )
    })?;
    Ok((p, l, b))
}

//! A native driver's steps that save the run's state, held under the run's lock (realm
//! @nick/craft, node #841).

use std::path::Path;

use anyhow::{Context, Result};
use craft_review::filing::Writer;
use craft_step::claude::lock::Held;

use super::refiled::{Refusal, refiled};
use crate::observed::fence;
use crate::unfinished::Kind;

/// `step` on `run` under the run's lock, as the Claude Code driver's submit holds it
/// ([`crate::observed::submit`]; realm @nick/craft, node #841): a recovery run by hand on the run
/// marks its stop in the state this step saves, so each waits for the other rather than one save
/// drop the other's. Held over the kind's step alone, never over its agents' work; a lock not had
/// within its bound fails the step, as any step's failure.
///
/// # Errors
/// When the run's lock cannot be had, or as `step`.
pub(crate) fn locked<T>(run: &Path, step: impl FnOnce() -> Result<T>) -> Result<T> {
    holding(run, |_| step())
}

/// A submit's `step` on `run` under the run's lock ([`locked`]), refused before it takes anything
/// on a run a recovery marked stopped unless it is a `resume`, as the Claude Code driver's submit
/// is ([`crate::observed::fence`]): the recovery filed the run's stop, so a plain submit going on
/// would file a finished record beside it. A refused submit files that stop again as the `kind`'s
/// own, through `w`, under the same hold ([`super::refiled`]): in case the recovery's own filing
/// did not land, and with no window for a resume to move the run on between the two.
///
/// # Errors
/// When the run's lock cannot be had, [`Refusal`] on a marked run, or as `step`.
pub(crate) fn submitting<T>(
    run: &Path,
    resume: bool,
    (kind, w): (Kind, &dyn Writer),
    step: impl FnOnce() -> Result<T>,
) -> Result<T> {
    holding(run, |held| {
        if let Err(refused) = fence::refused(held, run, resume) {
            let filed = refiled(held, kind, run, w);
            return Err(Refusal { refused, filed }.into());
        }
        step()
    })
}

fn holding<T>(run: &Path, step: impl FnOnce(&Held) -> Result<T>) -> Result<T> {
    let held = craft_step::claude::lock::hold(run)
        .with_context(|| format!("taking the run's lock in {}", run.display()))?;
    #[cfg(test)]
    super::locked_tests::seen(run);
    let stepped = step(&held);
    #[cfg(test)]
    super::locked_tests::seen(run);
    drop(held);
    stepped
}

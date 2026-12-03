//! A native driver's steps that save the run's state, held under the run's lock (realm
//! @nick/craft, node #841).

use std::path::Path;

use anyhow::{Context, Result};
use craft_step::claude::lock::Held;

use crate::observed::fence;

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
/// would file a finished record beside it.
///
/// # Errors
/// When the run's lock cannot be had, [`fence::Refused`] on a marked run, or as `step`.
pub(crate) fn submitting<T>(
    run: &Path,
    resume: bool,
    step: impl FnOnce() -> Result<T>,
) -> Result<T> {
    holding(run, |held| {
        fence::refused(held, run, resume)?;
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

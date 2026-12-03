//! The stop `craft <kind> recover` marks in the state of a run it ended stopped
//! ([`craft_step::recovered`]): the run's lock excludes only a submit already holding it, so a
//! submit of the lost step that takes the lock after the recovery let it go would go on past the
//! stop and file a finished record beside its INCOMPLETE one. The recovery marks the state before
//! its filing, so a recovery that dies after filing leaves no stop unmarked, and a save that
//! filing makes keeps the mark (a review's note reloads the state); every submit the Claude Code
//! driver runs reads it under that lock — a plain one is refused while it stands, and a
//! `--resume`, which opens a new segment as the stop's answer tells, goes on. The kind's step that
//! moves the run on, whichever driver runs it, clears the mark in the save that commits it.

use std::path::Path;

use anyhow::{Context, Result};
use craft_step::claude::lock::Held;

/// Marks the stop in the state of the run in `run`, under its lock (`_held`): the mark alone added
/// to the state's bytes as they stand, whole or not at all ([`craft_step::recovered::mark`]), so
/// the stop an INCOMPLETE record names is the same before and after it, whatever binary wrote the
/// state. A run that holds no state is left as it is: no submit goes on from it.
///
/// # Errors
/// When the state cannot be read, marked or written.
pub(crate) fn mark(_held: &Held, run: &Path) -> Result<()> {
    craft_step::recovered::mark(run)
        .with_context(|| format!("marking the stop in {}", run.display()))
}

/// Refuses a plain submit of `kind` on a `run` whose state carries a recovery's stop mark, under
/// its lock (`_held`); a `resume` goes on.
///
/// # Errors
/// When the run is marked and the submit is no `resume`.
pub(crate) fn check(_held: &Held, run: &Path, kind: &str, resume: bool) -> Result<()> {
    if resume || !craft_step::recovered::marked(run) {
        return Ok(());
    }
    anyhow::bail!(
        "the run in {} was recovered as stopped after its driver lost a step: a plain submit would go on past that stop, so nothing was taken; continue it with `{}`",
        run.display(),
        craft_step::stop::resume(kind, run)
    )
}

#[cfg(test)]
mod tests;

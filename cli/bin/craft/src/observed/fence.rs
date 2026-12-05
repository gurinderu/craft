//! The stop `craft <kind> recover` marks in the state of a run it ended stopped
//! ([`craft_step::recovered`]): the run's lock excludes only a submit already holding it, so a
//! submit of the lost step that takes the lock after the recovery let it go would go on past the
//! stop and file a finished record beside its INCOMPLETE one. The recovery marks the state before
//! its filing, so a recovery that dies after filing leaves no stop unmarked, and a save that
//! filing makes keeps the mark (a review's note reloads the state); every submit, the Claude Code
//! driver's and the native drivers', reads it under that lock — a plain one is refused while it
//! stands, and a `--resume`, which opens a new segment as the stop's answer tells, goes on. The
//! kind's step that moves the run on, whichever driver runs it, clears the mark in the save that
//! commits it.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use craft_review::filing::StopCause;
use craft_step::claude::lock::Held;

/// Marks the stop the recovery files for `cause` in the state of the run in `run`, under its lock
/// (`_held`): the mark alone, naming that cause, added to the state's bytes as they stand, whole or
/// not at all ([`craft_step::recovered::mark`]), so the stop an INCOMPLETE record names is the
/// same before and after it, whatever binary wrote the state, and a native driver's refused submit
/// files it again for the same cause ([`crate::run::lock::submitting`]); the Claude Code driver's
/// refused submit files nothing. A run that holds no state is left as it is: no submit goes on
/// from it.
///
/// # Errors
/// When the state cannot be read, marked or written.
pub(crate) fn mark(_held: &Held, run: &Path, cause: StopCause) -> Result<()> {
    craft_step::recovered::mark(run, crate::unfinished::cause::key(cause))
        .with_context(|| format!("marking the stop in {}", run.display()))
}

/// A plain submit refused on the run in its directory, which a recovery marked stopped: nothing
/// was taken. Each driver says how to go on from it in its own words.
#[derive(Debug)]
pub(crate) struct Refused(pub(crate) PathBuf);

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "a recovery marked the run in {} stopped: a plain submit would go on past that stop, so nothing was taken",
            self.0.display()
        )
    }
}

impl std::error::Error for Refused {}

/// Refuses a plain submit on a `run` whose state carries a recovery's stop mark, under its lock
/// (`_held`); a `resume` goes on. The native drivers' submit asks it too
/// ([`crate::run::lock::submitting`]).
///
/// # Errors
/// When the run is marked and the submit is no `resume`.
pub(crate) fn refused(_held: &Held, run: &Path, resume: bool) -> Result<(), Refused> {
    if resume || !craft_step::recovered::marked(run) {
        return Ok(());
    }
    Err(Refused(run.to_owned()))
}

/// [`refused`] for the Claude Code driver's submit of `kind`, saying the binary's own resume.
///
/// # Errors
/// When the run is marked and the submit is no `resume`.
pub(crate) fn check(held: &Held, run: &Path, kind: &str, resume: bool) -> Result<()> {
    refused(held, run, resume).map_err(|refused| {
        anyhow::anyhow!(
            "{refused}; continue it with `{}`",
            craft_step::stop::resume_of(kind, run, None)
        )
    })
}

#[cfg(test)]
mod tests;

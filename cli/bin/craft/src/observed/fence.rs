//! The stop `craft <kind> recover` marks in the state of a run it ended stopped
//! ([`craft_step::recovered`]): the run's lock excludes only a submit already holding it, so a
//! submit of the lost step that takes the lock after the recovery let it go would go on past the
//! stop and file a finished record beside its INCOMPLETE one. The recovery marks the state once
//! its filing is done, so no save of that filing drops the mark; every submit the Claude Code
//! driver runs reads it under that lock — a plain one is refused while it stands, and a
//! `--resume`, which opens a new segment as the stop's answer tells, goes on. The kind's step that
//! moves the run on, whichever driver runs it, clears the mark in the save that commits it.

use std::path::Path;

use anyhow::{Context, Result};
use craft_step::claude::lock::Held;

use crate::unfinished::Kind;

/// Marks the stop in the state of the `kind` run in `run`, under its lock (`_held`), in the
/// state's own whole-or-nothing save. A run that holds no state is left as it is: no submit goes
/// on from it.
///
/// # Errors
/// When the state cannot be read or written.
pub(crate) fn mark(_held: &Held, kind: Kind, run: &Path) -> Result<()> {
    if !run.join("state.json").exists() {
        return Ok(());
    }
    let marked: Result<()> = match kind {
        Kind::Review => craft_review::state::load(run)
            .and_then(|mut s| {
                s.recovered_stop = true;
                craft_review::state::save(run, &s)
            })
            .map_err(Into::into),
        Kind::Triage => craft_triage::state::load(run)
            .and_then(|mut s| {
                s.recovered_stop = true;
                craft_triage::state::save(run, &s)
            })
            .map_err(Into::into),
        Kind::Audit => craft_audit::state::load(run)
            .and_then(|mut s| {
                s.recovered_stop = true;
                craft_audit::state::save(run, &s)
            })
            .map_err(Into::into),
    };
    marked.with_context(|| format!("marking the stop in {}", run.display()))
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

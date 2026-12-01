//! The step commands as the Claude Code Workflow driver runs them (`craft_step::claude`, realm
//! @nick/craft, node #841): every step `craft <kind> start | submit` prints hands each pending
//! task its launch plan, and a submit takes what the driver saw of the round (`--observed`) before
//! the run takes its answers. The commands on the command line are that driver's — the native host
//! drivers (`craft <kind> run`) call the steps in this process and plan for themselves — so no
//! flag says which host prints.

use std::path::Path;

use anyhow::{Context, Result};
use craft_step::claude::{self, Taken};
use serde_json::Value;

/// What the driver's `observed` come to for the run in `run`, before its submit; observations it
/// cannot read only add a note saying so.
///
/// # Errors
/// When what they come to cannot be kept in the run.
pub(crate) fn taken(run: &Path, observed: Option<&str>) -> Result<Taken> {
    claude::submitting(run, observed)
        .with_context(|| format!("taking the driver's observations in {}", run.display()))
}

/// The submit's `step` with its observations forgotten, its tasks planned and `log` said.
///
/// # Errors
/// As [`planned`].
pub(crate) fn submitted(run: &Path, step: Value, log: Vec<String>) -> Result<Value> {
    claude::submitted(run);
    planned(step, false, log)
}

/// `step` with each pending task's plan, and `log` for the driver to say (`hostLog`); `fresh`, the
/// run's first step.
///
/// # Errors
/// When the run's memo cannot be written.
pub(crate) fn planned(mut step: Value, fresh: bool, log: Vec<String>) -> Result<Value> {
    let Some(run) = step.get("run").and_then(Value::as_str).map(str::to_owned) else {
        return Ok(step);
    };
    claude::planned(Path::new(&run), &mut step, fresh, log)
        .with_context(|| format!("planning the tasks of {run}"))?;
    Ok(step)
}

//! The step commands as the Claude Code Workflow driver runs them (`craft_step::claude`, realm
//! @nick/craft, node #841): every step `craft <kind> start | submit` prints hands each pending
//! task its launch plan, and a submit takes what the driver saw of the round (`--observed`) before
//! the run takes its answers. The commands on the command line are that driver's — the native host
//! drivers (`craft <kind> run`) call the steps in this process and plan for themselves — so no
//! flag says which host prints.

use std::io::Write as _;
use std::path::Path;

use anyhow::{Context, Result};
use craft_step::claude;
use serde_json::Value;

/// A kind's submit as the Claude Code driver runs it: what it saw of the round taken (`resume`, in
/// another Workflow session — observations it cannot read only add a note saying so), the kind's
/// `commit` given the tasks abandoned at their deadline, the observations forgotten and the next
/// step's tasks planned. The run's lock is held throughout: a note step landing meanwhile waits,
/// rather than write notes the kind's step takes nothing of and then forgets. A plain submit on a
/// run whose recovery marked its stop is refused; a `resume` goes on ([`fence`]).
///
/// # Errors
/// When the run's lock or the observations cannot be taken — `crate::run::lock::Busy` when
/// another holds it past the wait —, a plain submit of `kind` on a run marked stopped, or as
/// `commit`.
pub(crate) fn submit(
    run: &Path,
    kind: &str,
    observed: Option<&str>,
    resume: bool,
    commit: impl FnOnce(&[String]) -> Result<Value>,
) -> Result<Value> {
    submit_then(run, kind, observed, resume, commit, claude::submitted)
}

/// [`submit`] with `forget` forgetting the observations once the kind's step committed.
fn submit_then(
    run: &Path,
    kind: &str,
    observed: Option<&str>,
    resume: bool,
    commit: impl FnOnce(&[String]) -> Result<Value>,
    forget: impl FnOnce(&Path),
) -> Result<Value> {
    // Another process holding the run past the wait is told apart: its driver tries again rather
    // than recover a step that never ran (`crate::run::busy_printed`).
    let held = claude::lock::hold_within(run, crate::run::wait())
        .map_err(|e| crate::run::not_held(run, e))?;
    fence::check(&held, run, kind, resume)?;
    let taken = claude::submitting(&held, run, observed, resume)
        .with_context(|| format!("taking the driver's observations in {}", run.display()))?;
    let step = commit(&taken.abandoned)?;
    forget(run);
    let step = planned(step, false, taken.log);
    drop(held);
    Ok(step)
}

pub(crate) mod fence;
#[cfg(test)]
mod tests;

/// `step` with each pending task's plan, and `log` for the driver to say (`hostLog`); `fresh`, the
/// run's first step. The step is in the run already: a launch-plan memo that cannot be saved is
/// said, on stderr and to the driver, and the step printed all the same.
pub(crate) fn planned(mut step: Value, fresh: bool, log: Vec<String>) -> Value {
    let Some(run) = step.get("run").and_then(Value::as_str).map(str::to_owned) else {
        return step;
    };
    if let Some(unsaved) = claude::planned(Path::new(&run), &mut step, fresh, log) {
        // A stderr that cannot be written leaves the driver's own line to say it.
        let _unheard = writeln!(
            std::io::stderr().lock(),
            "craft: {}",
            craft_review::plain::escaped_lines(&unsaved)
        );
    }
    step
}

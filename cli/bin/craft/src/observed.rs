//! The step commands as the Claude Code Workflow driver runs them (`craft_step::claude`, realm
//! @nick/craft, node #841): every step `craft <kind> start | submit` prints hands each pending
//! task its launch plan, and a submit takes what the driver saw of the round (`--observed`) before
//! the run takes its answers. The commands on the command line are that driver's — the native host
//! drivers (`craft <kind> run`) call the steps in this process and plan for themselves — so no
//! flag says which host prints.

use std::io::Write as _;
use std::path::Path;

use anyhow::{Context, Result};
use craft_step::claude::{self, Taken};
use serde_json::Value;

/// What the driver's `observed` come to for the run in `run`, before its submit (a `resume`, in
/// another Workflow session); observations it cannot read only add a note saying so.
///
/// # Errors
/// When what they come to cannot be kept in the run.
pub(crate) fn taken(run: &Path, observed: Option<&str>, resume: bool) -> Result<Taken> {
    claude::submitting(run, observed, resume)
        .with_context(|| format!("taking the driver's observations in {}", run.display()))
}

/// The submit's `step` with its observations forgotten, its tasks planned and `log` said.
pub(crate) fn submitted(run: &Path, step: Value, log: Vec<String>) -> Value {
    claude::submitted(run);
    planned(step, false, log)
}

/// `step` with each pending task's plan, and `log` for the driver to say (`hostLog`); `fresh`, the
/// run's first step. The step is in the run already: a launch-plan memo that cannot be saved is
/// said, on stderr and to the driver, and the step printed all the same.
pub(crate) fn planned(mut step: Value, fresh: bool, log: Vec<String>) -> Value {
    let Some(run) = step.get("run").and_then(Value::as_str).map(str::to_owned) else {
        return step;
    };
    if let Some(unsaved) = claude::planned(Path::new(&run), &mut step, fresh, log) {
        // A stderr that cannot be written leaves the driver's own line to say it.
        let _unheard = writeln!(std::io::stderr().lock(), "craft: {unsaved}");
    }
    step
}

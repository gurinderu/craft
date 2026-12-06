//! `craft review | triage | audit recover`: how a run ended whose step the Claude Code driver lost
//! — a submit or a resume it could not read, a start whose first page named its run — decided by
//! the binary, whose sandboxed driver runs no process (realm @nick/craft, nodes #638, #731); the
//! binary's own drivers (`craft <kind> run`) call the same code in their process, under the hold
//! of the run's lock their failed step took, so no other process moves the run on between that
//! step and its recovery (#893). It holds the run's step lock, which a submit still running on the lost step holds across its whole
//! step (#841), and reads the run's status in this process; a run the binary ended ends as it says,
//! its record filed again when it did not land — a refile that fails said in the step's telemetry
//! (`filing.lost`); one it did not stops where it stands, filed INCOMPLETE here with the cause
//! chosen from what the driver saw of the lost step and its stop marked in its state against a
//! plain submit of that step still on its way (`crate::observed::fence`); a lock another process
//! holds past its wait is busy — the busy line a step prints, exit 75, nothing read or filed, for
//! its caller to try again —; a lock that fails otherwise or a status that cannot be read leaves
//! the run's completion unknown, and nothing is filed. It prints the ending as one JSON object: `{run, ending, …}`, `ending` one of `finished`
//! (`step`), `unread` (a review's `brief` status), `unrecorded` (`verdict`, `report`; a triage's or
//! an audit's `why` too), `stopped` (`cause`, `standing`, `phase`, `gateCut`, `filed` as
//! `unfinished` prints it) and `unknown` (`cause`, `failed` — `lock` or `status`, what could not be
//! had —, `failure`). A `stopped` ending's `cause` is the
//! cause this call files, or would have filed: when an earlier recovery filed the stop, that record
//! stands (`filed.filed` false) and keeps its own cause. Held in step with the JavaScript reader
//! and drivers by `content/parity/recover-endings.json`.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result};
use craft_review::filing::Writer;
use craft_step::claude::lock::Held;
use serde_json::Value;

use crate::filing_worker::BoundedWriter;
use crate::unfinished::Kind;

mod args;
mod ending;
mod filing;
mod lock;
pub(crate) mod review;
mod reviewed;
pub(crate) mod stepped;
mod stepped_run;

pub use args::{AuditRecoverArgs, RecoverArgs, ReviewRecoverArgs};

/// `craft review recover`.
///
/// # Errors
/// When the run directory cannot be resolved, or the ending cannot be printed.
pub fn review(a: &ReviewRecoverArgs) -> Result<ExitCode> {
    crate::paged::print(&review_ending(a, &BoundedWriter, None)?, &a.paging)
}

/// How a review whose step was lost ended, decided in this process, what it files filed through
/// `w`: the ending `craft review recover` prints, which `craft review run` acts on too. Under
/// `held`, the run's lock its caller holds already — a native driver's failed step's, so no other
/// process moves the run on between that step and this recovery (realm @nick/craft, node #893) —;
/// `None`, the recovery takes the lock itself, as `craft review recover` does (#731).
///
/// # Errors
/// When the run directory cannot be resolved, or [`crate::run::Busy`] when the recovery takes the
/// lock and another process holds it past the wait.
pub(crate) fn review_ending(
    a: &ReviewRecoverArgs,
    w: &dyn Writer,
    held: Option<Held>,
) -> Result<Value> {
    reviewed::ended(a, &reviewed::InProcess(a, w), w, held)
}

/// `craft triage recover`.
///
/// # Errors
/// As [`review`].
pub fn triage(a: &RecoverArgs) -> Result<ExitCode> {
    crate::steps::print(&triage_ending(a, &BoundedWriter, None)?)
}

/// [`review_ending`] for a triage, which `craft triage run` acts on too.
///
/// # Errors
/// As [`review_ending`].
pub(crate) fn triage_ending(a: &RecoverArgs, w: &dyn Writer, held: Option<Held>) -> Result<Value> {
    let steps = stepped_run::Steps {
        kind: Kind::Triage,
        status: &crate::triage::status,
        refiles: crate::run::unfiled,
        refile: &stepped_run::triage_refile,
        hold: &lock::hold,
    };
    stepped_run::ended(a, &steps, w, held)
}

/// `craft audit recover`.
///
/// # Errors
/// As [`review`].
pub fn audit(a: &AuditRecoverArgs) -> Result<ExitCode> {
    crate::steps::print(&audit_ending(a, &BoundedWriter, None)?)
}

/// [`review_ending`] for an audit, which `craft audit run` acts on too.
///
/// # Errors
/// As [`review_ending`].
pub(crate) fn audit_ending(
    a: &AuditRecoverArgs,
    w: &dyn Writer,
    held: Option<Held>,
) -> Result<Value> {
    let steps = stepped_run::Steps {
        kind: Kind::Audit,
        status: &crate::audit::status,
        refiles: crate::run::audit::refiles,
        refile: &|run| stepped_run::audit_refile(run, a.craft_root.as_deref()),
        hold: &lock::hold,
    };
    stepped_run::ended(&a.lost, &steps, w, held)
}

/// The run directory made absolute, as the steps name it.
fn absolute(run: &Path) -> Result<PathBuf> {
    std::path::absolute(run).with_context(|| format!("resolving {}", run.display()))
}

#[cfg(test)]
mod tests;

//! A triage's or an audit's recovery (`craft triage | audit recover`): its status read, its record
//! filed again through `submit --resume` when a finished run's did not land, and a run the binary
//! did not finish filed INCOMPLETE as one record of its stop, as `craft <kind> unfinished` files
//! it.

use std::path::Path;

use anyhow::Result;
use craft_review::filing::{StopCause, Writer};
use serde_json::{Value, json};

use super::stepped::{Ended, by_status};
use super::{RecoverArgs, Stop, absolute, cause, ending, stopped, unknown};
use crate::unfinished::Kind;

/// The kind's side of a recovery: its status, whether a finished run's `--resume` files its
/// record again, and that `--resume`.
pub(super) struct Steps<'a> {
    pub(super) kind: Kind,
    pub(super) status: &'a dyn Fn(&Path) -> Result<Value>,
    pub(super) refiles: fn(&Value) -> bool,
    pub(super) refile: &'a dyn Fn(&Path) -> Option<Value>,
}

/// How the run ended, as `recover` prints it.
///
/// # Errors
/// When the run directory cannot be resolved.
pub(super) fn ended(a: &RecoverArgs, k: &Steps<'_>, w: &dyn Writer) -> Result<Value> {
    let run = absolute(&a.run)?;
    let lost = cause(a);
    let status = match (k.status)(&run) {
        Ok(s) => s,
        Err(e) => return Ok(unknown(&run, lost, &e)),
    };
    Ok(match by_status(status, k.refiles, || (k.refile)(&run)) {
        Ended::Finished(step) => ending(&run, "finished", json!({ "step": step })),
        Ended::Standing { phase, gate_cut } => {
            // A start cut short during its gate stops on that, whatever lost the step.
            let cause = if gate_cut { StopCause::Step } else { lost };
            let stop = Stop {
                cause,
                standing: "",
                phase: &phase,
                gate_cut,
            };
            stopped(k.kind, &run, &stop, a.output_tokens, w)
        }
    })
}

/// A triage's `submit --resume`, its step if it printed one.
pub(super) fn triage_refile(run: &Path) -> Option<Value> {
    crate::triage::submit(&crate::triage::SubmitArgs {
        run: run.to_path_buf(),
        answers: None,
        degraded: Vec::new(),
        limit: None,
        resume: true,
        abandoned: Vec::new(),
        observed: None,
    })
    .ok()
}

/// An audit's `submit --resume` bound against `craft_root` when given, its step if it printed one.
pub(super) fn audit_refile(run: &Path, craft_root: Option<&Path>) -> Option<Value> {
    crate::audit::submit(&crate::audit::SubmitArgs {
        run: run.to_path_buf(),
        answers: None,
        degraded: Vec::new(),
        limit: None,
        resume: true,
        abandoned: Vec::new(),
        observed: None,
        craft_root: craft_root.map(Path::to_path_buf),
    })
    .ok()
}

//! A review's recovery (`craft review recover`): its status read, full or brief, its record filed
//! again through `submit --resume` when a finished run's did not land, and a run the binary did
//! not finish filed INCOMPLETE into its segment's checkpoints, as `craft review unfinished` files
//! it.

use std::path::Path;

use anyhow::Result;
use craft_review::filing::Writer;
use craft_step::claude::lock::Held;
use serde_json::{Value, json};

use super::ending::{Stop, Unhad, cause, ending, stopped, unknown};
use super::review::{Ended, by_brief, by_status};
use super::{ReviewRecoverArgs, absolute};
use crate::unfinished::Kind;

/// The binary's side of a review's recovery.
pub(super) trait Binary {
    /// The run's full status.
    fn status(&self, run: &Path) -> Result<Value>;
    /// The run's brief status.
    fn brief(&self, run: &Path) -> Result<Value>;
    /// The run's record filed again (`submit --resume`): the step it printed.
    fn refile(&self, run: &Path) -> Result<Value>;
    /// The run's step lock ([`super::lock::hold`]).
    fn hold(&self, run: &Path) -> Result<Held>;
}

/// The binary's commands in this process, a refile filed through the writer the recovery files
/// its stop through.
pub(super) struct InProcess<'a>(pub(super) &'a ReviewRecoverArgs, pub(super) &'a dyn Writer);

impl Binary for InProcess<'_> {
    fn status(&self, run: &Path) -> Result<Value> {
        crate::steps::status_step(run)
    }

    fn brief(&self, run: &Path) -> Result<Value> {
        Ok(craft_review::status::brief(run)?)
    }

    fn refile(&self, run: &Path) -> Result<Value> {
        let args = crate::steps::SubmitArgs {
            run: run.to_path_buf(),
            answers: None,
            degraded: Vec::new(),
            limit: None,
            resume: true,
            abandoned: Vec::new(),
            host_errors: Vec::new(),
            died: Vec::new(),
            observed: None,
            agents: self.0.agents,
            output_tokens: self.0.lost.output_tokens,
            output_tokens_scope: self.0.output_tokens_scope.clone(),
            record_root: self.0.record_root.clone(),
            paging: crate::paged::Paging::default(),
        };
        crate::steps::submit_step_with(&args, self.1)
    }

    fn hold(&self, run: &Path) -> Result<Held> {
        super::lock::hold(run)
    }
}

/// How the review ended, as `recover` prints it: under `held`, the run's lock its caller holds
/// already, or one this recovery takes (`None`). Its refile (`submit --resume`) runs under that
/// hold and takes no lock of its own.
///
/// # Errors
/// When the run directory cannot be resolved, or [`crate::run::Busy`] when the recovery takes the
/// lock and another process holds it past the wait.
pub(super) fn ended(
    a: &ReviewRecoverArgs,
    b: &dyn Binary,
    w: &dyn Writer,
    held: Option<Held>,
) -> Result<Value> {
    let run = absolute(&a.lost.run)?;
    let cause = cause(&a.lost);
    // Held to the end: the status read, the refile and the INCOMPLETE record decided as one step.
    let held = match held.map_or_else(|| b.hold(&run), Ok) {
        Ok(h) => h,
        Err(e) if super::lock::busy(&e) => return Err(e),
        Err(e) => return Ok(unknown(&run, cause, Unhad::Lock, &e)),
    };
    let read = if a.brief {
        b.brief(&run)
    } else {
        b.status(&run)
    };
    let status = match read {
        Ok(s) => s,
        Err(e) => return Ok(unknown(&run, cause, Unhad::Status, &e)),
    };
    let ended = if a.brief {
        by_brief(&status, || b.refile(&run), || b.brief(&run).ok())
    } else {
        by_status(&status, || b.refile(&run))
    };
    Ok(match ended {
        Ended::Finished(brief) if a.brief => ending(&run, "unread", json!({ "brief": brief })),
        Ended::Finished(step) => ending(
            &run,
            "finished",
            json!({ "step": crate::printed::for_host(step) }),
        ),
        Ended::Unrecorded { verdict, report } => ending(
            &run,
            "unrecorded",
            json!({ "verdict": verdict, "report": report }),
        ),
        Ended::Standing(standing) => {
            let phase = status.get("phase").and_then(Value::as_str);
            let stop = Stop {
                cause,
                standing: &standing,
                phase: phase.unwrap_or_default(),
                gate_cut: false,
            };
            stopped(Kind::Review, &run, &stop, a.lost.output_tokens, w, &held)
        }
    })
}

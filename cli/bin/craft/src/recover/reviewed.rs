//! A review's recovery (`craft review recover`): its status read, full or brief, its record filed
//! again through `submit --resume` when a finished run's did not land, and a run the binary did
//! not finish filed INCOMPLETE into its segment's checkpoints, as `craft review unfinished` files
//! it.

use std::path::Path;

use anyhow::Result;
use craft_review::filing::Writer;
use serde_json::{Value, json};

use super::review::{Ended, by_brief, by_status};
use super::{ReviewRecoverArgs, Stop, absolute, cause, ending, stopped, unknown};
use crate::unfinished::Kind;

/// The binary's side of a review's recovery.
pub(super) trait Binary {
    /// The run's full status.
    fn status(&self, run: &Path) -> Result<Value>;
    /// The run's brief status.
    fn brief(&self, run: &Path) -> Result<Value>;
    /// The run's record filed again (`submit --resume`): the step it printed, if any.
    fn refile(&self, run: &Path) -> Option<Value>;
}

/// The binary's commands in this process.
pub(super) struct InProcess<'a>(pub(super) &'a ReviewRecoverArgs);

impl Binary for InProcess<'_> {
    fn status(&self, run: &Path) -> Result<Value> {
        crate::steps::status_step(run)
    }

    fn brief(&self, run: &Path) -> Result<Value> {
        Ok(craft_review::status::brief(run)?)
    }

    fn refile(&self, run: &Path) -> Option<Value> {
        crate::steps::submit_step(&crate::steps::SubmitArgs {
            run: run.to_path_buf(),
            answers: None,
            degraded: Vec::new(),
            limit: None,
            resume: true,
            abandoned: Vec::new(),
            died: Vec::new(),
            observed: None,
            agents: self.0.agents,
            output_tokens: self.0.lost.output_tokens,
            output_tokens_scope: self.0.output_tokens_scope.clone(),
            record_root: None,
            paging: crate::paged::Paging::default(),
        })
        .ok()
    }
}

/// How the review ended, as `recover` prints it.
///
/// # Errors
/// When the run directory cannot be resolved.
pub(super) fn ended(a: &ReviewRecoverArgs, b: &dyn Binary, w: &dyn Writer) -> Result<Value> {
    let run = absolute(&a.lost.run)?;
    let cause = cause(&a.lost);
    let read = if a.brief {
        b.brief(&run)
    } else {
        b.status(&run)
    };
    let status = match read {
        Ok(s) => s,
        Err(e) => return Ok(unknown(&run, cause, &e)),
    };
    let ended = if a.brief {
        by_brief(&status, || drop(b.refile(&run)), || b.brief(&run).ok())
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
            stopped(Kind::Review, &run, &stop, a.lost.output_tokens, w)
        }
    })
}

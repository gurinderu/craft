//! A triage's or an audit's recovery (`craft triage | audit recover`): its status read, its record
//! filed again through `submit --resume` when a finished run's did not land, and a run the binary
//! did not finish filed INCOMPLETE as one record of its stop, as `craft <kind> unfinished` files
//! it.

use std::path::Path;

use anyhow::Result;
use craft_review::filing::{StopCause, Writer};
use craft_step::claude::lock::Held;
use serde_json::{Value, json};

use super::ending::{Stop, Unhad, cause, ending, stopped, unknown};
use super::stepped::{Ended, by_status};
use super::{RecoverArgs, absolute};
use crate::unfinished::Kind;

/// The kind's side of a recovery: its status, whether a finished run's `--resume` files its
/// record again, that `--resume`, and the run's step lock.
pub(super) struct Steps<'a> {
    pub(super) kind: Kind,
    pub(super) status: &'a dyn Fn(&Path) -> Result<Value>,
    pub(super) refiles: fn(&Value) -> bool,
    pub(super) refile: &'a dyn Fn(&Path) -> Result<Value>,
    pub(super) hold: &'a dyn Fn(&Path) -> Result<Held>,
}

/// How the run ended, as `recover` prints it: under `held`, the run's lock its caller holds
/// already, or one this recovery takes (`None`).
///
/// # Errors
/// When the run directory cannot be resolved, or [`crate::run::Busy`] when the recovery takes the
/// lock and another process holds it past the wait.
pub(super) fn ended(
    a: &RecoverArgs,
    k: &Steps<'_>,
    w: &dyn Writer,
    held: Option<Held>,
) -> Result<Value> {
    let run = absolute(&a.run)?;
    let lost = cause(a);
    // Held to the end: the status read, the refile and the INCOMPLETE record decided as one step.
    let held = match held.map_or_else(|| (k.hold)(&run), Ok) {
        Ok(h) => h,
        Err(e) if super::lock::busy(&e) => return Err(e),
        Err(e) => return Ok(unknown(&run, lost, Unhad::Lock, &e)),
    };
    let status = match (k.status)(&run) {
        Ok(s) => s,
        Err(e) => return Ok(unknown(&run, lost, Unhad::Status, &e)),
    };
    let verdict = |s: &Value, key: &str| {
        s.get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let (said, report) = (verdict(&status, "verdict"), report_of(&status));
    Ok(
        match by_status(status, k.refiles, crate::run::terminal, || (k.refile)(&run)) {
            Ended::Finished(mut step) => {
                // A stop on the limit the run holds, filed again under this hold in case the
                // submit that kept it died before it filed it: its one record (node #946).
                if let (Some(filed), Some(o)) = (
                    crate::unfinished::stop::filed_held(k.kind, &run, w),
                    step.as_object_mut(),
                ) {
                    o.insert(crate::unfinished::stop::FILING.into(), filed);
                }
                ending(&run, "finished", json!({ "step": worded(k.kind, step) }))
            }
            Ended::Unrecorded(why) => ending(
                &run,
                "unrecorded",
                json!({ "verdict": said, "report": report, "why": why }),
            ),
            Ended::Standing { phase, gate_cut } => {
                // A start cut short during its gate stops on that, whatever lost the step.
                let cause = if gate_cut { StopCause::Step } else { lost };
                let stop = Stop {
                    cause,
                    standing: "",
                    phase: &phase,
                    gate_cut,
                };
                stopped(k.kind, &run, &stop, a.output_tokens, w, &held)
            }
        },
    )
}

/// A triage's step with the Workflow's answer worded again from it as it ends the run, so a
/// refile's failure added to its telemetry is in the answer too; an audit's as it is.
fn worded(kind: Kind, step: Value) -> Value {
    if kind == Kind::Triage {
        craft_triage::step::with_answer(step)
    } else {
        step
    }
}

/// The finished run's report: the triage's plan, or the audit's report.
fn report_of(status: &Value) -> String {
    ["planFile", "report"]
        .iter()
        .find_map(|k| status.get(*k).and_then(Value::as_str))
        .unwrap_or_default()
        .to_owned()
}

/// A triage's `submit --resume`: the step it printed.
pub(super) fn triage_refile(run: &Path) -> Result<Value> {
    crate::triage::submit(&crate::triage::SubmitArgs {
        run: run.to_path_buf(),
        answers: None,
        degraded: Vec::new(),
        limit: None,
        resume: true,
        abandoned: Vec::new(),
        host_errors: Vec::new(),
        observed: None,
    })
}

/// An audit's `submit --resume` bound against `craft_root` when given: the step it printed.
pub(super) fn audit_refile(run: &Path, craft_root: Option<&Path>) -> Result<Value> {
    crate::audit::submit(&crate::audit::SubmitArgs {
        run: run.to_path_buf(),
        answers: None,
        degraded: Vec::new(),
        limit: None,
        resume: true,
        abandoned: Vec::new(),
        host_errors: Vec::new(),
        observed: None,
        craft_root: craft_root.map(Path::to_path_buf),
    })
}

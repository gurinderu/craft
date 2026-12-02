//! `craft review | triage | audit recover`: how a run ended whose step the Claude Code driver lost
//! — a submit or a resume it could not read, a start whose first page named its run — decided by
//! the binary, whose sandboxed driver runs no process (realm @nick/craft, nodes #638, #731). It
//! holds the run's step lock, which a submit still running on the lost step holds across its whole
//! step (#841), and reads the run's status in this process; a run the binary ended ends as it says,
//! its record filed again when it did not land — a refile that fails said in the step's telemetry
//! (`filing.lost`); one it did not stops where it stands, filed INCOMPLETE here with the cause
//! chosen from what the driver saw of the lost step; a lock not had within its wait or a status
//! that cannot be read leaves the run's completion unknown, and nothing is filed. It prints the
//! ending as one JSON object: `{run, ending, …}`, `ending` one of `finished` (`step`), `unread` (a
//! review's `brief` status), `unrecorded` (`verdict`, `report`; a triage's or an audit's `why`
//! too), `stopped` (`cause`, `standing`, `phase`, `gateCut`, `filed` as `unfinished` prints it) and
//! `unknown` (`cause`, `failure`). A `stopped` ending's `cause` is the cause this call files, or
//! would have filed: when an earlier recovery filed the stop, that record stands (`filed.filed`
//! false) and keeps its own cause. Held in step with the JavaScript reader by
//! `content/parity/recover-endings.json`.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result};
use craft_review::filing::{StopCause, Writer};
use craft_step::claude::lock::Held;
use serde_json::{Map, Value, json};

use crate::unfinished::{Kind, Lost, cause_of, stopped_lines};

mod args;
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
    let out = reviewed::ended(
        a,
        &reviewed::InProcess(a),
        &crate::filing_worker::BoundedWriter,
    )?;
    crate::paged::print(&out, &a.paging)
}

/// `craft triage recover`.
///
/// # Errors
/// As [`review`].
pub fn triage(a: &RecoverArgs) -> Result<ExitCode> {
    let steps = stepped_run::Steps {
        kind: Kind::Triage,
        status: &crate::triage::status,
        refiles: crate::run::unfiled,
        refile: &stepped_run::triage_refile,
        hold: &hold,
    };
    crate::steps::print(&stepped_run::ended(
        a,
        &steps,
        &crate::filing_worker::BoundedWriter,
    )?)
}

/// `craft audit recover`.
///
/// # Errors
/// As [`review`].
pub fn audit(a: &AuditRecoverArgs) -> Result<ExitCode> {
    let steps = stepped_run::Steps {
        kind: Kind::Audit,
        status: &crate::audit::status,
        refiles: crate::run::audit::refiles,
        refile: &|run| stepped_run::audit_refile(run, a.craft_root.as_deref()),
        hold: &hold,
    };
    crate::steps::print(&stepped_run::ended(
        &a.lost,
        &steps,
        &crate::filing_worker::BoundedWriter,
    )?)
}

/// The run directory made absolute, as the steps name it.
fn absolute(run: &Path) -> Result<PathBuf> {
    std::path::absolute(run).with_context(|| format!("resolving {}", run.display()))
}

/// The run's step lock (`<run>/host-observed.lock`, realm @nick/craft, node #841), held by a submit
/// across its whole step, its record filing included: the recovery waits for a submit still
/// running on the lost step as a note step does, and a lock not had within that wait leaves the
/// run's completion unknown — nothing read, nothing filed (#731).
fn hold(run: &Path) -> Result<Held> {
    craft_step::claude::lock::hold(run)
        .with_context(|| format!("taking the run's lock in {}", run.display()))
}

/// `step` with a refile of its record that did not land said in its telemetry (`filing.lost`), as
/// the host driver notes it: the answer says why the record did not land.
pub(crate) fn refile_lost(mut step: Value, e: &anyhow::Error) -> Value {
    let line = json!(format!("the record's refiling — {e:#}"));
    let Some(obj) = step.as_object_mut() else {
        return step;
    };
    let filing = obj.entry("filing").or_insert_with(|| json!({}));
    if !filing.is_object() {
        *filing = json!({});
    }
    if let Some(f) = filing.as_object_mut() {
        let lost = f.entry("lost").or_insert_with(|| json!([]));
        match lost.as_array_mut() {
            Some(lines) => lines.push(line),
            None => *lost = json!([line]),
        }
    }
    step
}

/// The cause of a stop on the lost step, as `a` says the driver saw it.
fn cause(a: &RecoverArgs) -> StopCause {
    cause_of(Lost::Step, a.harness, a.limit.as_deref())
}

/// The cause as `craft <kind> unfinished --cause` names it.
const fn cause_key(c: StopCause) -> &'static str {
    match c {
        StopCause::Start => "start",
        StopCause::Limit => "limit",
        StopCause::Harness => "harness",
        StopCause::Host => "host",
        StopCause::Step => "step",
        StopCause::Rounds => "rounds",
    }
}

/// The ending `ending` of the run in `run`, with `fields`.
fn ending(run: &Path, ending: &str, fields: Value) -> Value {
    let mut o = Map::new();
    o.insert("run".into(), json!(run.display().to_string()));
    o.insert("ending".into(), json!(ending));
    if let Value::Object(more) = fields {
        o.extend(more);
    }
    Value::Object(o)
}

/// A run whose status could not be read: its completion unknown, nothing filed (realm
/// @nick/craft, node #731).
fn unknown(run: &Path, cause: StopCause, failure: &anyhow::Error) -> Value {
    ending(
        run,
        "unknown",
        json!({"cause": cause_key(cause), "failure": format!("{failure:#}")}),
    )
}

/// Where a run the binary did not end stands, and how it stopped.
struct Stop<'a> {
    cause: StopCause,
    standing: &'a str,
    phase: &'a str,
    gate_cut: bool,
}

/// A run the binary did not end, stopped where it stands and filed INCOMPLETE for `stop.cause` —
/// the cause this call files, or would have filed when an earlier recovery's record stands.
fn stopped(kind: Kind, run: &Path, stop: &Stop<'_>, tokens: Option<u64>, w: &dyn Writer) -> Value {
    let lines = stopped_lines(stop.cause);
    let filed = crate::unfinished::run::filed(kind, run, &lines, tokens, w).unwrap_or_else(|e| {
        crate::unfinished::send::said(false, "", &[format!("the run record — {e:#}")], "")
    });
    ending(
        run,
        "stopped",
        json!({"cause": cause_key(stop.cause), "standing": stop.standing, "phase": stop.phase,
               "gateCut": stop.gate_cut, "filed": filed}),
    )
}

#[cfg(test)]
mod tests;

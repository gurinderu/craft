//! `craft review | triage | audit recover`: how a run ended whose step the Claude Code driver lost
//! — a submit or a resume it could not read, a start whose first page named its run — decided by
//! the binary, whose sandboxed driver runs no process (realm @nick/craft, nodes #638, #731). It
//! reads the run's status in this process; a run the binary ended ends as it says, its record
//! filed again when it did not land; one it did not stops where it stands, filed INCOMPLETE here
//! with the cause chosen from what the driver saw of the lost step; a status that cannot be read
//! leaves the run's completion unknown, and nothing is filed. It prints the ending as one JSON
//! object: `{run, ending, …}`, `ending` one of `finished` (`step`), `unread` (a review's `brief`
//! status), `unrecorded` (`verdict`, `report`), `stopped` (`cause`, `standing`, `phase`, `gateCut`,
//! `filed` as `unfinished` prints it) and `unknown` (`cause`, `failure`).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result};
use craft_review::filing::{StopCause, Writer};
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

/// A run the binary did not end, stopped where it stands and filed INCOMPLETE for `stop.cause`.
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

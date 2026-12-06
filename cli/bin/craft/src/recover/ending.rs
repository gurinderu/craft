//! The ending `craft <kind> recover` prints, and the INCOMPLETE record of a run it stops where it
//! stands.

use std::path::Path;

use craft_review::filing::{StopCause, Writer};
use craft_step::claude::lock::Held;
use serde_json::{Map, Value, json};

use super::RecoverArgs;
use crate::unfinished::cause::key as cause_key;
use crate::unfinished::{Kind, Lost, cause_of, stopped_lines};

/// The cause of a stop on the lost step, as `a` says the driver saw it.
pub(super) fn cause(a: &RecoverArgs) -> StopCause {
    cause_of(Lost::Step, a.harness, a.limit.as_deref())
}

/// The ending `ending` of the run in `run`, with `fields`.
pub(super) fn ending(run: &Path, ending: &str, fields: Value) -> Value {
    let mut o = Map::new();
    o.insert("run".into(), json!(run.display().to_string()));
    o.insert("ending".into(), json!(ending));
    if let Value::Object(more) = fields {
        o.extend(more);
    }
    Value::Object(o)
}

/// What a recovery could not have of the run, which leaves its completion unknown.
#[derive(Debug, Clone, Copy)]
pub(super) enum Unhad {
    /// The run's lock, within its wait.
    Lock,
    /// The run's status.
    Status,
}

/// A run whose lock or status could not be had (`failed`): its completion unknown, nothing filed
/// (realm @nick/craft, node #731).
pub(super) fn unknown(
    run: &Path,
    cause: StopCause,
    failed: Unhad,
    failure: &anyhow::Error,
) -> Value {
    let failed = match failed {
        Unhad::Lock => "lock",
        Unhad::Status => "status",
    };
    ending(
        run,
        "unknown",
        json!({"cause": cause_key(cause), "failed": failed, "failure": format!("{failure:#}")}),
    )
}

/// Where a run the binary did not end stands, and how it stopped.
pub(super) struct Stop<'a> {
    pub(super) cause: StopCause,
    pub(super) standing: &'a str,
    pub(super) phase: &'a str,
    pub(super) gate_cut: bool,
}

/// A run the binary did not end, stopped where it stands and filed INCOMPLETE for `stop.cause` —
/// the cause this call files, or would have filed when an earlier recovery's record stands —, the
/// stop marked in the run's state first, naming that cause (`held`, [`crate::observed::fence`]), so
/// a submit still on its way to the lost step does not go on past it and one a native driver
/// refused files the same stop again. A mark that cannot be set is said in the filing's `lost`.
pub(super) fn stopped(
    kind: Kind,
    run: &Path,
    stop: &Stop<'_>,
    tokens: Option<u64>,
    w: &dyn Writer,
    held: &Held,
) -> Value {
    let lines = stopped_lines(stop.cause);
    // Marked before the filing: a recovery that dies between the two leaves the run marked, never
    // a filed stop a late plain submit could go on past. The filing's own save keeps the mark (a
    // review's note reloads the state), and its stop is the state's without it.
    let fenced = crate::observed::fence::mark(held, run, stop.cause);
    let mut filed =
        crate::unfinished::run::filed(kind, run, &lines, tokens, w).unwrap_or_else(|e| {
            crate::unfinished::send::said(false, "", &[format!("the run record — {e:#}")], "")
        });
    if let (Err(e), Some(said)) = (fenced, filed.as_object_mut()) {
        super::filing::lost(said, &format!("the run's stop mark — {e:#}"));
    }
    ending(
        run,
        "stopped",
        json!({"cause": cause_key(stop.cause), "standing": stop.standing, "phase": stop.phase,
               "gateCut": stop.gate_cut, "filed": filed}),
    )
}

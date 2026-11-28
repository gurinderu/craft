//! What the kinds that end in files the session reads — the triage's plan, the audit's report —
//! share around the loop (realm @nick/craft, nodes #588, #616): a stop on disk ends the loop as
//! the binary's last word, a stop says to resume with this command, and a step whose response was
//! lost is recovered from the binary's `status`, never answered by review's fallback writer.
use std::path::Path;

use serde_json::Value;

use super::drive::{Driver, Running, is_done};
use super::ending::Ending;
use super::protocol::{Lifecycle, Protocol, Said};
use super::report::text;

const LOST: &str = "the step whose response was lost";

/// A finished step, or the stop the binary keeps — which a held run's `status` says beside
/// `done: false`.
pub(crate) fn terminal(step: &Value) -> bool {
    is_done(step) || step.get("stopped").is_some_and(Value::is_object)
}

/// How a stop says to resume the run: this command on it.
pub(crate) fn hint(again: &str) -> String {
    format!("To resume it: {again}.")
}

/// Recovers the authoritative terminal state of the run in `run` after a lost in-process response
/// for `error`; `refiles` says of a finished `status` whether a `--resume` files again a record
/// that did not land, and nothing more.
pub(crate) fn recovered<P: Protocol>(
    d: &Driver<'_, P>,
    run: &Path,
    error: &str,
    refiles: fn(&Value) -> bool,
    r: &mut Running,
) -> Ending {
    let status = match d.proto.status(run) {
        Ok(s) => s,
        Err(e) => return unavailable::<P>(error, &format!("status unavailable: {e:#}"), r),
    };
    // status of a held run says done=false: the stop still wins over every file. The stop on
    // disk need not explain the step that failed, so that failure is named beside it.
    if status.get("stopped").is_some_and(Value::is_object) {
        r.lost.note(LOST, error, &|l| d.log(l));
        return Ending::Finished(status);
    }
    if !is_done(&status) {
        return unavailable::<P>(
            error,
            &format!("the binary reports phase {}", text(&status, "phase")),
            r,
        );
    }
    // A refile that lands answers for the lost step; one that does not names both failures.
    let again = if refiles(&status) {
        let said = Said {
            resume: true,
            ..Said::default()
        };
        let log = |l: &str| d.log(l);
        match d.proto.submit(run, &said) {
            Ok(s) if P::Life::terminal(&s) => Some(s),
            Ok(_) => {
                r.lost.note(LOST, error, &log);
                None
            }
            Err(e) => {
                r.lost.note(LOST, error, &log);
                r.lost
                    .note("the record's refiling", &format!("{e:#}"), &log);
                None
            }
        }
    } else {
        None
    };
    let last = again.unwrap_or(status);
    r.lost.heard(&last, &|l| d.log(l));
    Ending::Finished(last)
}

/// Whether a finished run's record did not land.
pub(crate) fn unfiled(status: &Value) -> bool {
    status
        .get("filing")
        .is_some_and(|f| text(f, "record") != "filed")
}

fn unavailable<P: Protocol>(error: &str, state: &str, r: &Running) -> Ending {
    let reason = r.limit.as_ref().map_or_else(
        || error.to_owned(),
        |l| format!("usage limit reached: {l}; {error}"),
    );
    Ending::Unrecorded(format!(
        "{reason}; {state}. The {}'s completion could not be established; no fallback record was filed",
        P::Life::NAME
    ))
}

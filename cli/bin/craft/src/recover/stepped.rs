//! How a triage or an audit whose step was lost ended, as its status says it (realm @nick/craft,
//! nodes #588, #616) — for `craft triage | audit recover` and for the native drivers, which call
//! it in their process (`run/recovered.rs`): a run the binary held on the usage limit ends on that
//! stop; a finished one as its status says, its record filed again when it did not land and the
//! kind's `--resume` would file it rather than hand out work — a refile that ends the run, or
//! holds it stopped, answers for it, one that fails is said in the status's telemetry, and one
//! that hands out work instead leaves the run unrecorded; an unfinished one stops where it stands
//! — a start a stop cut short during its gate, which no resume goes on with, said apart.

use serde_json::Value;

/// How the run ended, as its status says it.
#[derive(Debug, PartialEq)]
pub(crate) enum Ended {
    /// The binary ended the run, or holds it stopped: the step it ended with.
    Finished(Value),
    /// The binary finished the run, but filing its record again handed out new work instead: why.
    Unrecorded(String),
    /// The binary has not ended the run: its phase, and whether its start was cut short during
    /// the gate.
    Standing { phase: String, gate_cut: bool },
}

/// What a refile that handed out work instead of ending the run leaves.
pub(crate) const HANDED_OUT: &str = "filing the finished run's record again handed out new work instead, so the run is not finished";

fn is_done(v: &Value) -> bool {
    v.get("done").and_then(Value::as_bool) == Some(true)
}

/// The ending by `status`: `refile` (`--resume`) asked of a finished run whose `refiles` says its
/// record is to be filed again; `terminal` whether the step it brings back ends the run.
pub(crate) fn by_status(
    status: Value,
    refiles: fn(&Value) -> bool,
    terminal: fn(&Value) -> bool,
    refile: impl FnOnce() -> anyhow::Result<Value>,
) -> Ended {
    let held = status.get("stopped").is_some_and(Value::is_object);
    if held {
        return Ended::Finished(status);
    }
    if !is_done(&status) {
        return Ended::Standing {
            phase: status
                .get("phase")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            gate_cut: status.get("gateCut") == Some(&Value::Bool(true)),
        };
    }
    if !refiles(&status) {
        return Ended::Finished(status);
    }
    match refile() {
        Ok(again) if terminal(&again) => Ended::Finished(again),
        Ok(_) => Ended::Unrecorded(HANDED_OUT.to_owned()),
        Err(e) => Ended::Finished(super::filing::refile_lost(status, &e)),
    }
}

//! How a triage or an audit whose step was lost ended, as its status says it (realm @nick/craft,
//! nodes #588, #616): a run the binary held on the usage limit ends on that stop; a finished one
//! as its status says, its record filed again when it did not land and the kind's `--resume`
//! would file it rather than hand out work; an unfinished one stops where it stands — a start a
//! stop cut short during its gate, which no resume goes on with, said apart.

use serde_json::Value;

/// How the run ended, as its status says it.
#[derive(Debug, PartialEq)]
pub(crate) enum Ended {
    /// The binary ended the run, or holds it stopped: the step it ended with.
    Finished(Value),
    /// The binary has not ended the run: its phase, and whether its start was cut short during
    /// the gate.
    Standing { phase: String, gate_cut: bool },
}

fn is_done(v: &Value) -> bool {
    v.get("done").and_then(Value::as_bool) == Some(true)
}

/// The ending by `status`: `refile` (`--resume`) asked of a finished run whose `refiles` says its
/// record is to be filed again, its step kept when it brings a finished one back.
pub(crate) fn by_status(
    status: Value,
    refiles: fn(&Value) -> bool,
    refile: impl FnOnce() -> Option<Value>,
) -> Ended {
    let held = status.get("stopped").is_some_and(Value::is_object);
    if held && !is_done(&status) {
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
    let again = (!held && refiles(&status))
        .then(refile)
        .flatten()
        .filter(is_done);
    Ended::Finished(again.unwrap_or(status))
}

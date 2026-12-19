//! A step whose response was lost, recovered as `craft <kind> recover` recovers it — the same code,
//! in this process ([`super::protocol::Protocol::recover`]; realm @nick/craft, node #731), under
//! the hold of the run's lock the failed step took (#893) — and its
//! ending read for the loop: a run the binary ended ends as it says, its record filed again when it
//! did not land; one it did not end is stopped where it stands, filed INCOMPLETE once for the cause
//! the loop saw and marked against a plain submit; one whose lock another process held is busy,
//! one whose lock or status could not be had otherwise is of unknown completion, nothing filed.

use std::path::Path;

use craft_step::claude::lock::Held;
use serde_json::Value;

use super::drive::{Driver, Running};
use super::protocol::Protocol;
use super::refiled::{self, Refiled};
use crate::recover::RecoverArgs;

/// What the loop saw of the run, which a recovery is told: the account's usage limit a round met,
/// the cause of a stop it files, and the task agents dispatched so far, for a re-filed record.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Seen<'a> {
    pub(crate) limit: Option<&'a str>,
    pub(crate) agents: u64,
}

impl Seen<'_> {
    /// What `craft <kind> recover --run <run>` is told of it: no harness refused the lost step,
    /// and no output tokens are known.
    pub(crate) fn told(&self, run: &Path) -> RecoverArgs {
        RecoverArgs {
            run: run.to_path_buf(),
            harness: false,
            limit: self.limit.map(str::to_owned),
            output_tokens: None,
        }
    }
}

/// How the recovery says the run ended.
#[derive(Debug, PartialEq)]
pub(crate) enum Recovered {
    /// The binary ended the run, or holds it stopped: the step it ended with.
    Finished(Value),
    /// The binary finished the run, but its record could not be filed from it: its verdict and
    /// report, and — for a triage or an audit — why.
    Unrecorded {
        verdict: String,
        report: String,
        why: String,
    },
    /// The binary had not ended the run: the recovery stopped it there, filed and marked — where
    /// it stood (`round N, phase P`, a review's), its phase, whether its start was cut short during
    /// its gate (an audit's), as the recovery read it under the run's lock, and what that filing
    /// did.
    Stopped {
        standing: String,
        phase: String,
        gate_cut: bool,
        filed: Refiled,
    },
    /// The run's lock or status could not be had: its completion unknown, nothing filed — what
    /// could not be had, and why.
    Unknown(String),
    /// Another process held the run's lock past the wait: the recovery never ran, nothing read,
    /// filed or marked — why.
    Busy(String),
}

/// The run in `run` recovered by `d`'s protocol after a step whose response was lost, as `r` saw
/// it, under `held`, the run's lock the failed step held — `None`, the recovery takes it — so no
/// other process moves the run on between the failed step and its recovery (realm @nick/craft,
/// node #893).
pub(crate) fn recover<P: Protocol>(
    d: &Driver<'_, P>,
    run: &Path,
    held: Option<Held>,
    r: &Running,
) -> Recovered {
    let seen = Seen {
        limit: r.limit.as_deref(),
        agents: r.agents,
    };
    match d.proto.recover(run, &seen, held) {
        Ok(ending) => read(&ending),
        Err(e) if e.is::<super::Busy>() => Recovered::Busy(format!("{e:#}")),
        Err(e) => Recovered::Unknown(format!("{e:#}")),
    }
}

/// The ending `recover` printed, read.
fn read(ending: &Value) -> Recovered {
    let text = |key: &str| {
        ending
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    match text("ending").as_str() {
        "finished" => Recovered::Finished(ending.get("step").cloned().unwrap_or_default()),
        "unrecorded" => Recovered::Unrecorded {
            verdict: text("verdict"),
            report: text("report"),
            why: text("why"),
        },
        "stopped" => Recovered::Stopped {
            standing: text("standing"),
            phase: text("phase"),
            gate_cut: ending.get("gateCut") == Some(&Value::Bool(true)),
            filed: refiled::read(ending.get("filed").unwrap_or(&Value::Null)),
        },
        // Said by what could not be had, as the recovery names it.
        "unknown" if text("failed") == "lock" => {
            Recovered::Unknown(format!("lock unavailable: {}", text("failure")))
        }
        "unknown" => Recovered::Unknown(format!("status unavailable: {}", text("failure"))),
        other => Recovered::Unknown(format!(
            "the recovery answered an ending this driver does not know: `{other}`"
        )),
    }
}

/// The lines of what a recovery's filing of its stop did not land, noted in `r`.
pub(crate) fn note_lost<P>(d: &Driver<'_, P>, filed: &Refiled, r: &mut Running) {
    for line in &filed.lost {
        r.note_filed(line.clone(), &|l| d.log(l));
    }
    if let Some(line) = &filed.unlinked {
        r.note_filed(line.clone(), &|l| d.log(l));
    }
}

#[cfg(test)]
#[path = "recovered_tests.rs"]
pub(crate) mod tests;

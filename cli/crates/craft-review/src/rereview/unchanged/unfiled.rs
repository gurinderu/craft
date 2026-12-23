//! Whether a run whose outcome no link of the chain holds came to one on the very commit a round
//! read since that round started, whatever part of the branch it was asked for: one a red gate
//! ended, since a build broken in a part is broken in the whole, or one that finished out of the
//! chain, inside another workflow (`--nested`) or on no branch (a detached `HEAD`), which may have
//! found what the round did not. A plain red run files nothing for the next round, a `fresh` one a
//! marker a `fresh` delta steps past, and a run out of the chain nothing either, so the runs' own
//! states are read. A run with nothing changed files nothing too, but is of a branch and of its
//! chain, so it never counts (realm @nick/craft, node #1054).

use std::path::Path;

use serde::Deserialize;

use super::beside::{self, Said};
use crate::gate::Status;
use crate::rereview::{Chain, PriorRun};
use crate::state::{STATE_VERSION, state_path};

/// Why the verdict of `prior` no longer stands for `chain`: a run beside it that a red gate ended,
/// or that finished out of the chain, on its commit since it started, or one whose state cannot be
/// read and may be such a run. Only the states written since are read; so each counts until the
/// round read for it, which is newer.
pub(super) fn since(chain: &Chain, prior: &PriorRun) -> Option<String> {
    let n = prior.round;
    let said = |run: &Path, started| {
        beside::since((run, &state_path(run)), started, |text| {
            told(text, chain, &prior.head)
        })
    };
    beside::find(prior, said, |said, at| match said {
        Said::Nothing => None,
        Said::Ended(how) => Some(format!(
            "a run on this very commit {how} since round {n} started (run {at})"
        )),
        Said::Unreadable => Some(format!(
            "the state of a run since round {n} started cannot be read by this craft, so what it came to on this commit is not known (run {at})"
        )),
    })
}

/// What of a run's state tells whose it is and how its gate came out, whatever craft wrote it; an
/// audit's and a triage's have no chain and no diff.
#[derive(Deserialize)]
struct Only {
    version: u32,
    chain: Option<OnlyChain>,
    diff: Option<OnlyDiff>,
    #[serde(default)]
    gate: OnlyGate,
    /// Where it stands, whatever another craft writes there.
    #[serde(default)]
    phase: serde_json::Value,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct OnlyChain {
    repo: String,
    branch: Option<String>,
    nested: bool,
}

#[derive(Deserialize)]
struct OnlyDiff {
    head: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct OnlyGate {
    tracks: Vec<OnlyTrack>,
}

#[derive(Deserialize)]
struct OnlyTrack {
    status: Status,
}

/// What the state `text` says of a run of `chain`'s branch on `head`; one on no named branch (a
/// detached `HEAD`) may be of it.
fn told(text: &str, chain: &Chain, head: &str) -> Said {
    if let Some(said) = beside::unnamed(text, head) {
        return said;
    }
    let Ok(run) = serde_json::from_str::<Only>(text) else {
        return Said::Unreadable;
    };
    let (Some(of), Some(diff)) = (&run.chain, &run.diff) else {
        // Another kind's run, or a review older than the chains.
        return Said::Nothing;
    };
    let branch = of.branch.is_none() || of.branch == chain.branch;
    if diff.head != head || of.repo != chain.repo || !branch {
        Said::Nothing
    } else if run.version != STATE_VERSION {
        Said::Unreadable
    } else if run.gate.tracks.iter().any(|t| t.status == Status::Fail) {
        Said::Ended("was ended by a red gate")
    } else if run.phase == "done" && (of.nested || of.branch.is_none()) {
        Said::Ended("finished outside the branch's chain of rounds")
    } else {
        Said::Nothing
    }
}

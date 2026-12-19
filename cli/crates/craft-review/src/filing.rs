//! The run's own telemetry (realm @nick/craft, node #456): when the host asks for it at start
//! (`--record`), the binary files a checkpoint as each of its phases ends and the run record when
//! the run finishes, through its own store writer (`craft-store`, node #539), which writes them byte
//! for byte as the retired JavaScript writer did (`content/parity/store-cases.json`). What it needs between steps is kept in `filing.json` ([`Filing`]). A write that
//! does not land never fails a step: it is said in the step's `filing`, and a finished run whose
//! record failed files it again on `--resume` ([`refile`]), marked a retry so the store answers
//! `already filed` for an attempt that did land. A stopped segment whose record did not land —
//! the binary's own end or its driver's stop — is kept whole among the run's pending ones; every
//! `--resume`, before anything else it does — even one refused for a moved checkout —, and a plain
//! submit that goes on past a driver's stop, files each pending record again the same way
//! ([`resuming`]), and the step names any still pending.

mod again;
#[cfg(test)]
mod again_tests;
#[cfg(test)]
mod driven_tests;
mod kept;
#[cfg(test)]
mod named_tests;
#[cfg(test)]
mod old_format_tests;
mod resume;
mod root;
#[cfg(test)]
mod root_tests;
mod said;
#[cfg(test)]
mod state_fixture;
#[cfg(test)]
mod stop_edge_tests;
#[cfg(test)]
mod stop_kept_tests;
mod store;
#[cfg(test)]
mod tests;
mod unfiled;
#[cfg(test)]
mod unfiled_tests;
mod unfinished;
mod wire;
mod write;

use std::path::Path;

use serde_json::Value;

pub use again::{Again, unfinished_again, unfinished_again_apart};
pub use kept::{Ctx, Filing, Record, Told, state_path};
use kept::{load, save};
pub use resume::{Host, resuming};
pub use root::{adopt, found_root};
use said::outcome;
pub use said::{brief, summary, with_filing};
pub use store::StoreWriter;
pub use unfinished::{
    SET_ASIDE, StopCause, UNFINISHED, Unfinished, stands_aside, unfinished, unfinished_apart,
};
pub use wire::{Call, WriteError, Writer};

/// Opens the run's telemetry after `start` printed `step`: the start checkpoint, and the record when
/// the run ended at once. Says what the writes did.
pub fn open(run: &Path, ctx: Ctx, session: &str, step: &Value, w: &dyn Writer) -> Value {
    let filing = Filing {
        ctx,
        session: session.into(),
        segment: craft_store::identity::new_run_id(run),
        ..Filing::default()
    };
    record_step(run, filing, step, 0, Vec::new(), w)
}

/// Files what the submit that printed `step` closed, when the run files its telemetry; `None` when
/// it does not. `earlier` are the lines [`resuming`] said. A resume opens a new segment; a segment
/// that ended — a stopped run submitted on — files nothing more.
pub fn submitted(
    run: &Path,
    step: &Value,
    host: &Host,
    mut earlier: Vec<String>,
    w: &dyn Writer,
) -> Option<Value> {
    let mut filing = load(run)?;
    if host.resume {
        let mut pending = std::mem::take(&mut filing.pending);
        // A stopped segment [`resuming`] set aside but could not keep, its save lost, is set aside
        // here rather than dropped with the segment it ended, and filed again at once: an attempt
        // of that resume's that landed is found by the store's proof of a retry seconds old, so
        // the binary's own end, filed under no identity, is not filed twice (realm @nick/craft,
        // node #883).
        let unsaved = resume::unlanded(&filing).is_some();
        if unsaved {
            pending.push(filing.clone());
        }
        filing = Filing {
            ctx: filing.ctx,
            session: host.session.clone(),
            pending,
            segment: craft_store::identity::new_run_id(run),
            ..Filing::default()
        };
        if unsaved {
            resume::file_pending(run, &mut filing, &mut earlier, w);
            // Kept at once, as a refile keeps what it filed, before anything else of the step.
            save(run, &filing, &mut earlier);
        }
    } else if filing.finished.is_some() {
        return Some(outcome(run, &filing, &earlier, true));
    } else {
        // Before this submit's figures are kept: the stop it goes on past is sent as it was.
        resume::passing(run, &mut filing, &mut earlier, w);
    }
    // A nested run's figure would be its parent's and siblings' shared pool: the parent's record covers it.
    if host.output_tokens.is_some() && filing.ctx.via.is_empty() {
        filing.output_tokens = host.output_tokens;
        filing
            .output_tokens_scope
            .clone_from(&host.output_tokens_scope);
    }
    let agents = host.agents.unwrap_or(0);
    Some(record_step(run, filing, step, agents, earlier, w))
}

/// Files what publishing a finished run after the fact (`craft review comment`, its finished
/// `step`) changed: the record learns the sorting and what was posted, amended in the store. A record
/// not yet filed is first filed again exactly as first sent — the payload the store's retry proof is
/// keyed by, so an earlier attempt that did land is recognised rather than filed twice — then
/// amended; one that still does not land keeps that payload for a later re-file and the publication
/// is said lost. Says what the writes did; `None` when the run files no telemetry.
pub fn republished(run: &Path, step: &Value, w: &dyn Writer) -> Option<Value> {
    let mut filing = load(run)?;
    let mut lost = Vec::new();
    // The record holds the review's work, not this command's: no later cost is enriched into it.
    filing.refiled = true;
    if let Some(first) = unfiled(&filing) {
        file_record(run, &mut filing, (&first, ""), &mut lost, w);
    }
    if filing.record == Record::Filed && !filing.record_file.is_empty() {
        filing.finished = Some(step.clone());
        write::publication(run, &filing, step, &mut lost, w);
    } else {
        lost.push(format!(
            "the publication in the run record — the record itself is not filed: publish again once `{}` has filed it",
            crate::stop::resume_in(run)
        ));
    }
    keep(run, &mut filing, &mut lost);
    Some(outcome(run, &filing, &lost, true))
}

/// The finished step of the segment whose record is not in the store, `None` when it is or the
/// segment has not ended.
pub(super) fn unfiled(filing: &Filing) -> Option<Value> {
    filing
        .finished
        .clone()
        .filter(|_| filing.record != Record::Filed)
}

/// A finished run whose record is not in the store, filed again: its finished step with what the
/// write did; `None` when the run files no telemetry, is not finished — a stopped run is resumed,
/// not re-filed — or its record is filed.
pub fn refile(run: &Path, earlier: Vec<String>, w: &dyn Writer) -> Option<Value> {
    // Read whatever the state's format: an earlier binary's run is filed before it is refused; a
    // newer craft's is that craft's to file.
    let done =
        !crate::state::newer(run) && crate::state::phase_of(run) == Some(crate::state::Phase::Done);
    if done {
        file_again(run, earlier, w)
    } else {
        None
    }
}

/// [`refile`] of a run known to be finished.
fn file_again(run: &Path, mut lost: Vec<String>, w: &dyn Writer) -> Option<Value> {
    let mut filing = load(run)?;
    let step = unfiled(&filing)?;
    filing.refiled = true;
    file_record(run, &mut filing, (&step, ""), &mut lost, w);
    keep(run, &mut filing, &mut lost);
    Some(with_filing(step, outcome(run, &filing, &lost, true)))
}

/// Keeps `filing` with what its writes lost, for `status` to say why, and the run's state saying
/// whether its record is filed ([`unfiled`]).
fn keep(run: &Path, filing: &mut Filing, lost: &mut Vec<String>) {
    unfiled::keep(run, unfiled::note(run, filing, lost).as_deref(), lost);
    filing.lost.clone_from(lost);
    save(run, filing, lost);
}

/// Keeps `step`, asks for the checkpoint it may call for — the start's on a segment's first step,
/// else the one of a phase it ended, which the adapter decides — and the record when it finished
/// the run.
fn record_step(
    run: &Path,
    mut filing: Filing,
    step: &Value,
    agents: u64,
    mut lost: Vec<String>,
    w: &dyn Writer,
) -> Value {
    filing.steps.push(Told::of(step, agents));
    moved_on(run, &mut filing);
    let start = filing.steps.len() == 1;
    write::checkpoint(run, &mut filing, start, &mut lost, w);
    let done = is_done(step);
    if done {
        filing.finished = Some(step.clone());
        file_record(run, &mut filing, (step, ""), &mut lost, w);
    }
    keep(run, &mut filing, &mut lost);
    outcome(run, &filing, &lost, done)
}

/// The segment moved on past any stop it filed: that stop's record is not this segment's from
/// here — one that did not land was set aside among the pending ones before
/// ([`resume::passing`]) —, so its next stop or finished record is filed anew, as a first attempt;
/// a segment opened before segments were named names one now, so that next stop is named by it.
fn moved_on(run: &Path, filing: &mut Filing) {
    filing.stop = None;
    filing.identity.clear();
    filing.record = Record::None;
    filing.record_file.clear();
    filing.refiled = false;
    filing.attempts = 0;
    if filing.segment.is_empty() {
        filing.segment = craft_store::identity::new_run_id(run);
    }
}

/// One attempt at the record, counted and kept before it is made, filed under `identity` (a stop's
/// only; `""` none); whether the store found it filed already ([`write::record`]).
fn file_record(
    run: &Path,
    filing: &mut Filing,
    (step, identity): (&Value, &str),
    lost: &mut Vec<String>,
    w: &dyn Writer,
) -> bool {
    let retry = filing.attempts > 0;
    filing.attempts += 1;
    save(run, filing, lost);
    write::record(run, filing, (step, identity), retry, lost, w)
}

/// Whether `step` is the run's last: finished, or stopped to be resumed.
pub(super) fn is_done(step: &Value) -> bool {
    step.get("done").and_then(Value::as_bool).unwrap_or(false)
}

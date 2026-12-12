//! What a resume does before anything else, and what the host says on a submit.

use std::path::Path;

use serde_json::Value;

use super::kept::{load, save};
use super::{Filing, Record, Writer, unfiled, write};

/// What the host says on a submit beside its answers.
#[derive(Debug, Clone, Default)]
pub struct Host {
    /// The task agents it has dispatched so far, and the output tokens it reports (what they count:
    /// `output_tokens_scope`).
    pub agents: Option<u64>,
    pub output_tokens: Option<u64>,
    /// What `output_tokens` counts (`turn-delta`), kept with it.
    pub output_tokens_scope: Option<String>,
    /// It resumes the run (`--resume`): a new segment, filed apart, as a new host run files its own.
    pub resume: bool,
    pub session: String,
}

/// Before a resume does anything else: a stopped segment whose record did not land — the
/// binary's own end or its driver's stop — joins the pending ones, and each pending record is
/// filed again, as a retry, kept until it lands. Says what did not land, and how to file what is
/// still pending.
pub fn resuming(run: &Path, w: &dyn Writer) -> Vec<String> {
    // A run a newer craft wrote is that craft's to file.
    if crate::state::newer(run) {
        return Vec::new();
    }
    let Some(mut filing) = load(run) else {
        return Vec::new();
    };
    // Read whatever the state's format: an earlier binary's run is filed before it is refused.
    let done = crate::state::phase_of(run) == Some(crate::state::Phase::Done);
    let mut lost = Vec::new();
    // A finished run's own record is `refile`'s; a driver's stop on a run whose state reached its
    // end before its finished step was kept is set aside as any other stop is.
    if unlanded(&filing).is_some() && (!done || filing.finished.is_none()) {
        // The resume opens a segment of its own, kept below before anything of it is filed, the
        // run's state marked first as standing in it while the run does not move. A mark that
        // cannot be kept sets nothing aside: the stop stays where it stood, its record left to a
        // resume or the submit that goes on, never filed apart by a refused one.
        let segment = craft_store::identity::new_run_id(run);
        match super::unfinished::mark_aside(run, &segment) {
            Ok(()) => {
                let mut ended = std::mem::take(&mut filing);
                filing.ctx = ended.ctx.clone();
                filing.session.clone_from(&ended.session);
                filing.pending = std::mem::take(&mut ended.pending);
                filing.pending.push(ended);
                filing.segment = segment;
            }
            Err(why) => {
                lost.push(format!("{UNMARKED} — {why}"));
                again_in_place(run, &mut filing, &mut lost, w);
            }
        }
    }
    if kept_no_copy(&filing) {
        lost.push(EARLIER.to_owned());
    }
    file_pending(run, &mut filing, &mut lost, w);
    // The run's note that a record is not filed is retold from the segment it goes on in and the
    // parts still pending, so a resume refused from here leaves no stale one.
    let note = unfiled::note(run, &filing, &lost);
    unfiled::keep(run, note.as_deref(), &mut lost);
    save(run, &filing, &mut lost);
    lost
}

/// What a resume says when it could not mark the stop it was to set aside.
const UNMARKED: &str = "the record of a stopped part of this run (not set aside: its mark could not be kept, so it stays where it stood)";

/// The record the segment `filing` keeps that is not in the store, sent again as a retry where it
/// stands — under the identity its first attempt named, so one that landed is found —, kept as
/// [`resuming`] keeps its segment; what did not land said in `lost`.
fn again_in_place(run: &Path, filing: &mut Filing, lost: &mut Vec<String>, w: &dyn Writer) {
    let Some((step, identity)) = unlanded(filing) else {
        return;
    };
    filing.attempts += 1;
    write::record(run, filing, (&step, &identity), true, lost, w);
}

/// What a resume says of a stop an earlier craft attempted and kept no copy of: it goes on without it.
const EARLIER: &str = "the record of a stopped part of this run — an earlier craft attempted it and kept no copy of it, so it is not filed again";

/// Whether `filing`'s segment holds a stop record an earlier craft attempted, failed, and kept no
/// copy of to send again.
fn kept_no_copy(filing: &Filing) -> bool {
    filing.record == Record::Failed && filing.finished.is_none() && filing.stop.is_none()
}

/// A segment moving on past its driver's stop whose record did not land — a plain submit that
/// goes on after it — sets that stop aside among the pending ones, as it stood, and files them
/// again (realm @nick/craft, node #875); nothing when there is none. What did not land goes to
/// `lost`.
pub(super) fn passing(run: &Path, filing: &mut Filing, lost: &mut Vec<String>, w: &dyn Writer) {
    if filing.stop.is_none() || unlanded(filing).is_none() {
        return;
    }
    let part = Filing {
        pending: Vec::new(),
        ..filing.clone()
    };
    filing.pending.push(part);
    file_pending(run, filing, lost, w);
}

/// The record the segment `filing` keeps that is not in the store, with the identity it files
/// under: the binary's finished step, under none, or its driver's stop, under the stop's; `None`
/// when it is filed or none was kept.
pub(super) fn unlanded(filing: &Filing) -> Option<(Value, String)> {
    if filing.record == Record::Filed {
        return None;
    }
    match (&filing.finished, &filing.stop) {
        (Some(step), _) => Some((step.clone(), String::new())),
        (None, Some(step)) => Some((step.clone(), filing.identity.clone())),
        (None, None) => None,
    }
}

/// Each pending record filed again, as a retry, kept pending until it lands; how to file what is
/// still pending said in `lost` with what did not land.
pub(super) fn file_pending(
    run: &Path,
    filing: &mut Filing,
    lost: &mut Vec<String>,
    w: &dyn Writer,
) {
    for mut part in std::mem::take(&mut filing.pending) {
        let Some((step, identity)) = unlanded(&part) else {
            continue;
        };
        part.attempts += 1;
        let mut said = Vec::new();
        write::record(run, &mut part, (&step, &identity), true, &mut said, w);
        lost.extend(said.into_iter().map(|l| {
            l.replacen(
                "the run record",
                "the record of a stopped part of this run",
                1,
            )
        }));
        if part.record != Record::Filed {
            filing.pending.push(part);
        }
    }
    if !filing.pending.is_empty() {
        lost.push(format!(
            "{} stopped part(s) of this run still have no record — resume the run again (`{}`) to file them",
            filing.pending.len(),
            crate::stop::resume_in(run)
        ));
    }
}

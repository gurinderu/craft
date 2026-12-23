//! Which of a finished round's lens reads a narrowing round would have skipped: each file a lens
//! of this round read that the same lens of the prior round read completely, at the same blob,
//! under the same memory records, brief and model — unless it is in the zone never narrowed: the
//! security lens, a whole-change lens once the change moved, a new file, a file of a prior finding
//! that regressed or was reopened, and every read once fix commits came since the prior head.
//! Narrowing past fix commits by the callers of what they changed comes with the narrowing of a
//! scheduled full rescan (`fullEvery`), if ever (realm @nick/craft, node #89).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::{Found, Pair, PriorRead};
use crate::profile::Profile;
use crate::read::{Read, ReadEntry};
use crate::rereview::Fate;
use crate::state::RunState;

/// What the judgement of one file read knows of the round.
pub(super) struct Ground<'a> {
    pub prior: &'a PriorRead,
    pub before: &'a Read,
    pub now: &'a Read,
    pub delta: &'a [String],
    pub profiles: &'a [Profile],
    pub reopened: BTreeSet<&'a str>,
    /// Every id this round's recall names out of force: its `inactive` and `stale` lists, and
    /// what a record it holds supersedes or answers.
    pub out_of_force: BTreeSet<&'a str>,
}

/// Judges the finished `run`'s reads `now` against its prior round's, and prices what would have
/// been skipped from the task ledger in `dir`; nothing when the run chains onto no round, or
/// something held it full.
pub fn judge(dir: &Path, run: &mut RunState, now: &Read) {
    judge_with(dir, run, now, Profile::all());
}

/// [`judge`] over `profiles` as they loaded: when they did not, the round is held full — nothing
/// it read is known to be in or out of the zone never narrowed — and the run says so, degraded.
pub(super) fn judge_with(
    dir: &Path,
    run: &mut RunState,
    now: &Read,
    profiles: Result<Vec<Profile>, crate::content::ContentError>,
) {
    if run.read.shadow.prior.is_none() {
        return;
    }
    let profiles = match profiles {
        Ok(p) => p,
        Err(e) => {
            let why = format!("craft's profiles did not load ({e}), so no read is judged");
            craft_step::take::note(
                &mut run.degraded,
                &[format!("the shadow of narrowing holds every read: {why}")],
            );
            run.read.shadow.held.push(why);
            Vec::new()
        }
    };
    let Some(prior) = run.read.shadow.prior.as_ref() else {
        return;
    };
    let mut found = Found {
        narrowed: run.rounds.narrow.narrowed(),
        ..Found::default()
    };
    if let (Some(before), true) = (prior.read.as_ref(), run.read.shadow.held.is_empty()) {
        let ground = Ground {
            prior,
            before,
            now,
            delta: &run.read.shadow.delta,
            profiles: &profiles,
            reopened: reopened_files(&run.chain),
            out_of_force: out_of_force(&run.memory),
        };
        for e in &now.entries {
            judge_entry(&ground, e, &mut found);
        }
        let (usd, unknown) = super::saving::estimate(dir, &found.pairs, &now.entries);
        found.saving_usd = usd;
        found.saving_unknown = unknown;
    }
    run.read.shadow.found = Some(found);
}

/// Every id this round's recall `memory` names out of force: its `inactive` and `stale` lists, and
/// every id a record it holds supersedes or answers.
fn out_of_force(memory: &crate::memory::Memory) -> BTreeSet<&str> {
    memory
        .out_of_force
        .iter()
        .chain(memory.decisions.iter().flat_map(|d| &d.supersedes))
        .map(String::as_str)
        .collect()
}

/// The files of the prior findings that regressed or were reopened this round: their site changed
/// into another defect, they were handed to this round's verifiers, or their carry-check or red
/// team reopened them.
fn reopened_files(chain: &crate::rereview::Chain) -> BTreeSet<&str> {
    let reopened = chain.reopened.iter().filter_map(|i| chain.priors.get(*i));
    chain
        .priors
        .iter()
        .filter(|p| matches!(p.fate, Fate::Regressed | Fate::Reverify))
        .chain(reopened)
        .map(|p| p.row.file.as_str())
        .collect()
}

fn judge_entry(g: &Ground<'_>, e: &ReadEntry, found: &mut Found) {
    let mut skipped = Vec::new();
    for f in &e.files {
        match super::zone::verdict(g, e, f) {
            Some(Ok(())) => skipped.push(f.path.clone()),
            Some(Err(why)) => *found.kept.entry(why).or_default() += 1,
            None => {}
        }
    }
    if skipped.is_empty() {
        return;
    }
    found.pairs.push(Pair {
        profile: e.profile.clone(),
        lens: e.lens.clone(),
        task: e.task.clone(),
        files: skipped,
        round: g.prior.round,
        head: g.prior.head.clone(),
        reason: reason(g),
    });
}

/// Why a skipped read would have been skipped.
fn reason(g: &Ground<'_>) -> String {
    format!(
        "same head as round {}, read completely there",
        g.prior.round
    )
}

/// The skipped files of each of this round's tasks, by its id.
pub(super) fn skipped_by_task(pairs: &[Pair]) -> BTreeMap<&str, BTreeSet<&str>> {
    let mut out: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for p in pairs {
        out.entry(p.task.as_str())
            .or_default()
            .extend(p.files.iter().map(String::as_str));
    }
    out
}

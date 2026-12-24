//! The lens reads an incomplete round's link leaves for the round after it.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

use super::{LensRead, LensReads};
use crate::chain::Depth;
use crate::git;
use crate::profile::Profile;
use crate::read::Read;
use crate::report::Tier;
use crate::rounds::{Dispatch, key_of, planned};
use crate::state::RunState;

impl LensRead {
    /// The key of the dispatch it is a read of.
    pub(super) fn key(&self) -> String {
        let slice = Some(self.slice.as_str()).filter(|s| !s.is_empty());
        key_of(&self.profile, &self.lens, slice)
    }
}

/// What the lenses of the finished, INCOMPLETE `run` read completely, by the entries of its `read`:
/// a dispatch it finished, through its head; one it did not send, as nothing of it changed, through
/// its head too; any other as the rounds before left it. Each of the first two from this round's own
/// start, where its files and what they were renamed from are what they were where it was read from
/// ([`super::start`]): paired with an older start, this head would name renames no round read.
/// `None` for a run started before its ask was kept.
pub(crate) fn filed(run: &RunState, profiles: &[Profile], read: &Read) -> Option<LensReads> {
    let cwd = Path::new(&run.context.repo);
    let narrow = &run.rounds.narrow;
    let before = narrow.prior.iter().flat_map(|p| &p.reads);
    let mut reads: BTreeMap<String, LensRead> = before.map(|r| (r.key(), r.clone())).collect();
    for d in planned(run, profiles) {
        let dropped = narrow.start(&d.key()).filter(|s| s.files.is_empty());
        if dropped.is_none() && !complete(read, &d) {
            continue;
        }
        let one = LensRead {
            profile: d.profile.id.clone(),
            lens: d.lens.to_owned(),
            slice: d.slice.as_ref().map_or_default(|(_, s)| s.key.clone()),
            files: d.files().to_vec(),
            rules: d.plan.repo_rules.clone(),
            from: run.diff.merge_base.clone(),
            through: run.diff.head.clone(),
            round: dropped.map_or(run.chain.round, |s| s.round),
        };
        reads.insert(d.key(), one);
    }
    let beside = git::untracked(cwd).ok();
    Some(LensReads {
        depth: narrow.depth(Depth::reached(run)?),
        untracked: beside
            .filter(|now| *now == run.chain.untracked)
            .unwrap_or_default(),
        given: run.chain.given.clone(),
        held: lost(run, cwd).unwrap_or_default(),
        reads: reads.into_values().collect(),
    })
}

/// Whether every task of `d` this round sent finished its read, and at least one was sent.
fn complete(read: &Read, d: &Dispatch<'_>) -> bool {
    let slice = d.slice.as_ref().map_or("", |(_, s)| s.key.as_str());
    let mut own = read
        .entries
        .iter()
        .filter(|e| {
            e.round > 0 && e.profile == d.profile.id && e.lens == d.lens && e.slice == slice
        })
        .peekable();
    own.peek().is_some() && own.all(|e| e.complete)
}

/// Why the next round may lean on no read of `run`: its lenses read another tree than its head, or
/// something they said is in neither its findings nor its link, so only their reading again finds
/// it.
pub(super) fn lost(run: &RunState, cwd: &Path) -> Option<String> {
    let n = run.chain.round;
    let across = run.diff.across.as_ref();
    let why = if run.diff.dirty || crate::resume::unmoved_in(&run.diff, cwd).is_err() {
        "read uncommitted changes, or its tree moved while it ran"
    } else if !run.context.top.is_empty() {
        "was run from below the repository's top, where its lenses' globs reach only what is below it"
    } else if across.is_some_and(|a| !a.synthetic.is_empty()) {
        "read across a merge of the trunk, whose side of it no lens read"
    } else if run.settled.iter().any(thinned_out) {
        "refuted a finding on a panel some votes of which could not be read, and kept no row of it"
    } else if run.units.unanswered() {
        "left questions of its lenses about other units unanswered"
    } else {
        return None;
    };
    Some(format!("round {n} {why}"))
}

/// Whether `f` was refuted by a panel that lost a vote: named as not run, but in no ledger.
fn thinned_out(f: &Value) -> bool {
    let discarded = f.get("votesDiscarded").and_then(Value::as_u64);
    Tier::of(f) == Tier::Refuted && discarded.unwrap_or(0) > 0
}

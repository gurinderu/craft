//! Which of a finished round's lens reads a narrowing round would have skipped: each file a lens
//! of this round read that the same lens of the prior round read completely, at the same blob,
//! under the same memory records, brief and model — unless it is in the zone never narrowed: the
//! security lens, a whole-change lens once the change moved, a new file, a file of a prior finding
//! that regressed or was reopened, and, with fix commits since the prior head, any file whose
//! callers of the changed symbols no code graph named, or one of those callers.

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
    /// The files of the callers the code graph named; `None`, no whole list of them.
    pub callers: Option<BTreeSet<String>>,
}

/// Judges the finished `run`'s reads `now` against its prior round's, and prices what would have
/// been skipped from the task ledger in `dir`; nothing when the run chains onto no round, or
/// something held it full.
pub fn judge(dir: &Path, run: &mut RunState, now: &Read) {
    let Some(prior) = run.read.shadow.prior.as_ref() else {
        return;
    };
    let mut found = Found::default();
    if let (Some(before), true) = (prior.read.as_ref(), run.read.shadow.held.is_empty()) {
        let profiles = Profile::all().unwrap_or_default();
        let ground = Ground {
            prior,
            before,
            now,
            delta: &run.read.shadow.delta,
            profiles: &profiles,
            reopened: run
                .chain
                .priors
                .iter()
                .filter(|p| reopened(p))
                .map(|p| p.row.file.as_str())
                .collect(),
            callers: super::callers::of(&run.context.consumers),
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

/// Whether a prior finding regressed or was reopened: its site changed into another defect, set
/// aside and handed to this round's verifiers, or set aside by its author and reopened by its
/// carry-check.
fn reopened(p: &crate::rereview::PriorFinding) -> bool {
    let dismissed = matches!(p.row.disposition.as_str(), "rejected" | "justified");
    matches!(p.fate, Fate::Regressed | Fate::Reverify) || (p.fate == Fate::StillOpen && dismissed)
}

fn judge_entry(g: &Ground<'_>, e: &ReadEntry, found: &mut Found) {
    let mut skipped = Vec::new();
    for f in &e.files {
        match super::zone::verdict(g, e, f) {
            Some(Ok(())) => skipped.push(f.path.clone()),
            Some(Err(why)) => *found.kept.entry(why.to_owned()).or_default() += 1,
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
    let n = g.prior.round;
    if !g.delta.is_empty() {
        format!(
            "unchanged since round {n}'s head and no caller of a changed symbol, read completely there"
        )
    } else if g.now.head == g.prior.head {
        format!("same head as round {n}, read completely there")
    } else {
        format!("no file changed since round {n}'s head, read completely there")
    }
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

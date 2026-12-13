//! Which of a finished round's lens reads a narrowing round would have skipped: each file a lens
//! of this round read that the same lens of the prior round read completely, at the same blob,
//! under the same memory records, brief and model — unless it is in the zone never narrowed: the
//! security lens, a whole-change lens once the change moved, a new file, a file of a prior finding
//! that regressed or was reopened, and, with fix commits since the prior head, any file whose
//! callers of the changed symbols no code graph named, or one of those callers.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::{Found, Pair, PriorRead};
use crate::profile::{Profile, SECURITY};
use crate::read::{Read, ReadEntry, ReadFile};
use crate::rereview::Fate;
use crate::state::RunState;

/// What the judgement of one file read knows of the round.
struct Ground<'a> {
    prior: &'a PriorRead,
    before: &'a Read,
    now: &'a Read,
    delta: &'a [String],
    profiles: &'a [Profile],
    reopened: BTreeSet<&'a str>,
    /// The files of the callers the code graph named; `None`, no graph built the list.
    callers: Option<BTreeSet<String>>,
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
                .filter(|p| matches!(p.fate, Fate::Regressed | Fate::Reverify))
                .map(|p| p.row.file.as_str())
                .collect(),
            callers: graph_callers(run),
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

/// The files of the callers in the consumers list, when the code graph was one of its sources.
fn graph_callers(run: &RunState) -> Option<BTreeSet<String>> {
    let c = &run.context.consumers;
    c.sources
        .iter()
        .any(|s| s == crate::consumers::GRAPH)
        .then(|| {
            c.symbols
                .iter()
                .flat_map(|s| s.sites.iter().map(|x| x.file.clone()))
                .collect()
        })
}

fn judge_entry(g: &Ground<'_>, e: &ReadEntry, found: &mut Found) {
    let mut skipped = Vec::new();
    for f in &e.files {
        match verdict(g, e, f) {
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

/// `Ok` when the read of `f` by `e` would have been skipped, `Err` with why it would still run,
/// `None` when the prior round's lens never read the file — a read of its own, not a narrowing.
fn verdict(g: &Ground<'_>, e: &ReadEntry, f: &ReadFile) -> Option<Result<(), &'static str>> {
    let same_lens = |p: &&ReadEntry| p.profile == e.profile && p.lens == e.lens;
    let held: Vec<(&ReadEntry, &ReadFile)> = g
        .before
        .entries
        .iter()
        .filter(same_lens)
        .filter_map(|p| Some((p, p.files.iter().find(|x| x.path == f.path)?)))
        .collect();
    let (p, pf) = *held.iter().find(|(p, _)| p.complete).or(held.first())?;
    Some(never(g, e, f).map_or_else(|| matches(e, f, p, pf), Err))
}

/// Why a read is in the zone never narrowed, whatever the prior round read.
fn never(g: &Ground<'_>, e: &ReadEntry, f: &ReadFile) -> Option<&'static str> {
    let moved = !g.delta.is_empty() || g.before.merge_base != g.now.merge_base;
    let whole = g
        .profiles
        .iter()
        .find(|p| p.id == e.profile)
        .and_then(|p| p.lens(&e.lens))
        .is_some_and(|l| l.whole_diff || e.profile == "runbook");
    if e.lens == SECURITY {
        Some("the security lens is never narrowed")
    } else if whole && moved {
        Some("a whole-change lens once the change moved")
    } else if g.reopened.contains(f.path.as_str()) {
        Some("a prior finding there regressed or was reopened")
    } else if g.delta.is_empty() {
        None
    } else if g.callers.is_none() || e.profile != crate::consumers::PROFILE {
        Some("fix commits since the prior head and no code graph named their callers")
    } else if g.callers.as_ref().is_some_and(|c| c.contains(&f.path)) {
        Some("a caller of a changed symbol")
    } else {
        None
    }
}

/// Whether this round's read of `f` by `e` repeats the prior round's `p` of `pf` completely.
fn matches(e: &ReadEntry, f: &ReadFile, p: &ReadEntry, pf: &ReadFile) -> Result<(), &'static str> {
    if pf.blob.is_empty() {
        Err("a new file")
    } else if f.blob != pf.blob {
        Err("changed since the prior read")
    } else if f.memory != pf.memory {
        Err("the memory records over it changed")
    } else if !p.complete {
        Err("the prior read was incomplete")
    } else if p.brief.is_empty() || p.brief != e.brief {
        Err("the lens's brief or craft's version changed")
    } else if p.model != e.model {
        Err("the lens's model changed")
    } else {
        Ok(())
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

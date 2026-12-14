//! The judgement of one file read: the zone never narrowed, then whether this round's read repeats
//! the prior round's completely — the same range of the change, blob, memory records, brief and
//! model.

use super::judge::Ground;
use crate::read::{ReadEntry, ReadFile};

/// `Ok` when the read of `f` by `e` would have been skipped, `Err` with why it would still run,
/// `None` when the prior round's lens never read the file — a read of its own, not a narrowing.
pub(super) fn verdict(
    g: &Ground<'_>,
    e: &ReadEntry,
    f: &ReadFile,
) -> Option<Result<(), &'static str>> {
    let same_lens = |p: &&ReadEntry| p.profile == e.profile && p.lens == e.lens;
    let held: Vec<(&ReadEntry, &ReadFile)> = g
        .before
        .entries
        .iter()
        .filter(same_lens)
        .filter_map(|p| Some((p, p.files.iter().find(|x| x.path == f.path)?)))
        .collect();
    let (p, pf) = *held.iter().find(|(p, _)| p.complete).or(held.first())?;
    let range = if g.before.head == g.now.head {
        (g.before.since != g.now.since)
            .then_some("the prior round read another range of the change")
    } else {
        Some("the prior round read another head")
    };
    Some(
        never(g, e, f)
            .or(range)
            .map_or_else(|| matches(e, f, p, pf), Err),
    )
}

/// Why a read is in the zone never narrowed, whatever the prior round read.
fn never(g: &Ground<'_>, e: &ReadEntry, f: &ReadFile) -> Option<&'static str> {
    let moved = !g.delta.is_empty() || g.before.since != g.now.since;
    let Some(profile) = g.profiles.iter().find(|p| p.id == e.profile) else {
        return Some("its profile is not one craft knows");
    };
    let whole = profile.lens(&e.lens).is_some_and(|l| l.whole_diff);
    if profile.security_floor(&e.lens) {
        Some("the security floor (security and the profile's safety lens) is never narrowed")
    } else if whole && moved {
        Some("a whole-change lens once the change moved")
    } else if g.reopened.contains(f.path.as_str()) {
        Some("a prior finding there regressed or was reopened")
    } else if g.delta.is_empty() {
        None
    } else {
        Some("fix commits since the prior head")
    }
}

/// Whether this round's read of `f` by `e` repeats the prior round's `p` of `pf` completely.
fn matches(e: &ReadEntry, f: &ReadFile, p: &ReadEntry, pf: &ReadFile) -> Result<(), &'static str> {
    if pf.blob.is_empty() {
        Err("no blob at the prior head: a new file, or git named none")
    } else if f.blob.is_empty() {
        Err("no blob at this head: a deleted file, or git named none")
    } else if f.blob != pf.blob {
        Err("changed since the prior read")
    } else if f.memory != pf.memory {
        Err("the memory records over it changed")
    } else if !p.complete {
        Err("the prior read was incomplete")
    } else if p.brief.is_empty() || p.brief != e.brief {
        Err("the lens's brief changed: craft's version or an input of its prompt")
    } else if p.model != e.model {
        Err("the lens's model changed")
    } else if p.answered_by.is_empty() || e.answered_by.is_empty() {
        Err("the model that answered is not known")
    } else if p.answered_by != e.answered_by {
        Err("another model answered")
    } else {
        Ok(())
    }
}

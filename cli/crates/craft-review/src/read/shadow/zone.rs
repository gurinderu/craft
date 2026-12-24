//! The judgement of one file read: the zone never narrowed, then whether this round's read repeats
//! the prior round's completely — the same range of the change, blob, memory records, brief and
//! model.

use super::judge::Ground;
use crate::read::{ReadEntry, ReadFile};

/// `Ok` when the read of `f` by `e` would have been skipped, `Err` with why it would still run,
/// `None` when the prior round's lens never read the file — a read of its own, not a narrowing.
pub(super) fn verdict(g: &Ground<'_>, e: &ReadEntry, f: &ReadFile) -> Option<Result<(), String>> {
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
        (g.before.start_of(p) != g.now.start_of(e))
            .then_some("the prior round read another range of the change")
    } else {
        Some("the prior round read another head")
    };
    let kept = never(g, e, f).or(range).map(str::to_owned);
    Some(kept.map_or_else(|| matches(g, (e, f), (p, pf)), Err))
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
fn matches(
    g: &Ground<'_>,
    (e, f): (&ReadEntry, &ReadFile),
    (p, pf): (&ReadEntry, &ReadFile),
) -> Result<(), String> {
    let why = if pf.blob.is_empty() {
        "no blob at the prior head: a new file, or git named none"
    } else if f.blob.is_empty() {
        "no blob at this head: a deleted file, or git named none"
    } else if f.blob != pf.blob {
        "changed since the prior read"
    } else if !p.complete {
        "the prior read was incomplete"
    } else if p.brief.is_empty() || p.brief != e.brief {
        "the lens's brief changed: craft's version or an input of its prompt"
    } else if p.model != e.model {
        "the lens's model changed"
    } else {
        return answered(e, p).map_or_else(
            || {
                super::memory::moved((f, pf), (g.before, g.now), &g.out_of_force)
                    .map_or(Ok(()), Err)
            },
            |why| Err(why.to_owned()),
        );
    };
    Err(why.to_owned())
}

/// Why `e` was not answered as `p` was; `None` when it was.
fn answered(e: &ReadEntry, p: &ReadEntry) -> Option<&'static str> {
    match (&e.answered, &p.answered) {
        (Some(now), Some(prior)) => now.differs(prior),
        _ => Some("what answered it is not known"),
    }
}

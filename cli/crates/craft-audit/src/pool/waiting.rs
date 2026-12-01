//! The pooled findings a verifier must judge that none gave a verdict: those this craft can hand a
//! verifier out for, and those it cannot, their profile one it no longer ships (realm @nick/craft,
//! #714).

use serde_json::Value;

use super::{Pooled, same, verdict, verified};
use crate::state::Task;

/// Whether this craft can hand out a verifier of `p`: it ships the profile `p` is judged under.
#[must_use]
pub fn judgeable(p: &Pooled) -> bool {
    crate::scout::ships(&p.profile)
}

/// The pooled findings a verifier must judge — at Medium and above as their lens rated them, the
/// severity that routes them, before their harm caps it — that no verifier gave a verdict, less
/// those of `aside`, each with whether this craft can judge it.
fn waiting<'a>(
    pool: &'a [Pooled],
    tasks: &'a [Task],
    aside: &'a [Value],
) -> impl Iterator<Item = (usize, bool)> + 'a {
    pool.iter()
        .enumerate()
        .filter(|(i, p)| !p.superseded && verified(&p.finding) && verdict(tasks, *i).is_none())
        .filter(|(_, p)| !aside.iter().any(|a| same(a, &p.finding)))
        .map(|(i, p)| (i, judgeable(p)))
}

/// The findings waiting for a verdict this craft can judge: none was handed them yet, or theirs
/// died — less those of `aside`. The report, the finished step and the resume read it less what
/// the last memory sift set aside ([`super::set_aside`]), which need none as the run ended; a
/// pass's verifiers ([`super::batches`]) less none, as that pass's sift comes after them and
/// decides anew.
#[must_use]
pub fn unjudged(pool: &[Pooled], tasks: &[Task], aside: &[Value]) -> Vec<usize> {
    waiting(pool, tasks, aside)
        .filter(|(_, can)| *can)
        .map(|(i, _)| i)
        .collect()
}

/// The findings waiting for a verdict this craft cannot judge, less those of `aside`: no verifier
/// is handed them, no resume opens a pass for them, and the report names them, holding an Approve
/// at Warning.
#[must_use]
pub fn unverifiable(pool: &[Pooled], tasks: &[Task], aside: &[Value]) -> Vec<usize> {
    waiting(pool, tasks, aside)
        .filter(|(_, can)| !*can)
        .map(|(i, _)| i)
        .collect()
}

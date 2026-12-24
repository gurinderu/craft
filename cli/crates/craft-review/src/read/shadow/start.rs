//! What a run's start knows of its shadow: the prior round's read, and what holds the whole round
//! full.

use super::{PriorRead, Shadow};
use crate::prompts::ReScope;

/// What a run's start knows that holds a shadow full.
#[derive(Debug, Clone, Copy, Default)]
pub struct Start<'a> {
    pub release: bool,
    /// The round is a scheduled full rescan (`fullEvery`).
    pub periodic: bool,
    /// Tracked files differed from `HEAD` at the start.
    pub dirty: bool,
    /// The chain was carried over a rebase, whose new base changed files `delta` does not name.
    pub rebased: bool,
    /// The files changed since the prior round's head: what a re-review of fixes reads, empty when
    /// nothing changed since it.
    pub delta: &'a [String],
}

/// The shadow of a run whose chain builds on `prior` (none: no shadow), with what holds it full.
#[must_use]
pub fn begin(prior: Option<PriorRead>, at: &Start<'_>) -> Shadow {
    let Some(prior) = prior else {
        return Shadow::default();
    };
    let n = prior.round;
    let mut held = Vec::new();
    match &prior.read {
        None => held.push(format!(
            "round {n} filed no read ledger (an earlier craft, or it ended before any lens), so nothing it read is known"
        )),
        Some(r) if r.dirty => held.push(format!(
            "round {n} read uncommitted changes, so its blobs do not name what its lenses read"
        )),
        Some(_) => {}
    }
    if at.release {
        held.push("a release review is never narrowed".into());
    }
    if at.periodic {
        held.push("a scheduled full rescan (fullEvery) reads the whole change again".into());
    }
    if at.dirty {
        held.push("the working tree holds uncommitted changes".into());
    }
    if at.rebased {
        held.push("the chain was carried over a rebase, so the files the prior round read may stand on others now".into());
    }
    Shadow {
        prior: Some(prior),
        held,
        delta: at.delta.to_vec(),
        found: None,
    }
}

/// The shadow of narrowing a run chained onto a prior round keeps ([`crate::read::shadow`]): the
/// prior round's read taken from `chain`, held full by a release, a scheduled rescan (every
/// `full_every`-th round), a dirty tree or a rebase the chain was carried over, and the files
/// changed since the prior head — the fix commits' a re-review of them reads, none when nothing
/// changed since it.
pub fn of_chain(
    chain: &mut crate::rereview::Chain,
    full_every: u32,
    diff: &crate::git::Diff,
    re_review: ReScope,
) -> Shadow {
    let rebased = chain.prior.as_ref().is_some_and(|p| p.rebased.is_some());
    let prior = chain.prior.as_ref().map(|p| PriorRead {
        round: p.round,
        head: p.head.clone(),
        read: chain.prior_read.take(),
    });
    let delta: &[String] = if re_review == ReScope::Fixes {
        &diff.files
    } else {
        &[]
    };
    let at = Start {
        release: chain.release,
        periodic: prior.is_some() && crate::chain::periodic_rescan(chain.round, full_every),
        dirty: diff.dirty,
        rebased,
        delta,
    };
    begin(prior, &at)
}

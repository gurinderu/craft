//! A run built on the prior round found: its number, whether it re-scans, its findings, and where
//! its lenses start reading (realm @nick/craft, node #982).

use std::path::Path;

use super::{quiet_deferrals, take_ledger};
use crate::chain::{self, Prior, Rebased, RoundRecord};
use crate::git;
use crate::rereview::{CarryFrom, Chain, PriorRun};

/// Why the whole diff is read again after an incomplete round that read the whole branch.
const INCOMPLETE_WHOLE: &str =
    "the prior round ended INCOMPLETE over the whole branch, so the whole diff is read again";
/// Why the whole diff is read again when the two starts share no merge-base git could find.
const NO_MEETING: &str = "git found no merge-base of where the prior round read from and the base this delta asked for, so the whole diff is read again rather than leave either range out";

/// Where this run's lenses start when not at the prior round's head: an incomplete prior's own
/// start, so what it never finished is read again, and the base a `fresh` delta asked for, so
/// nothing it asked to read is left out — where the two meet when both stand, and never past a
/// finished prior's own head. `Ok("")` when neither does; why the whole diff is read again when no
/// start can be trusted.
pub(super) fn since(
    cwd: &Path,
    record: &RoundRecord,
    asked_from: Option<&str>,
) -> Result<String, &'static str> {
    let on = |c: &str| git::is_ancestor(cwd, c);
    let unfinished = if record.incomplete {
        if !on(&record.from) {
            return Err(INCOMPLETE_WHOLE);
        }
        Some(record.from.as_str())
    } else {
        None
    };
    let asked = asked_from.filter(|a| on(a));
    match (unfinished, asked) {
        (Some(a), Some(b)) => git::merge_base(cwd, a, b).or(Err(NO_MEETING)),
        (Some(c), None) => Ok(c.to_owned()),
        (None, Some(b)) => git::merge_base(cwd, &record.head, b).or(Err(NO_MEETING)),
        (None, None) => Ok(String::new()),
    }
}

/// Resolves the carry-check base for `record` and the resolved `since`: a finished round's head, or
/// the commit its unanswered carry-check was asked of; whenever an incomplete
/// round lacks a single checkable commit covering the unreviewed range (empty `since` with no
/// preserved `carry_from`, lost `carry_from`, lost/unmergeable `from`, or unmergeable
/// `(since, carry_from)`), or that commit is off `HEAD`'s history, returns [`CarryFrom::Uncheckable`] so both covered and dismissed rows
/// fail closed identically.
fn resolve_carry_from(cwd: &Path, record: &RoundRecord, since: &str) -> CarryFrom {
    if record.carry_from.is_empty() {
        return if record.incomplete && since.is_empty() {
            CarryFrom::Uncheckable
        } else {
            CarryFrom::FollowRead
        };
    }
    if !git::is_ancestor(cwd, &record.carry_from) {
        return CarryFrom::Uncheckable;
    }
    if !since.is_empty() {
        return git::merge_base(cwd, since, &record.carry_from)
            .map_or(CarryFrom::Uncheckable, CarryFrom::Commit);
    }
    if !record.from.is_empty() {
        return CarryFrom::Uncheckable;
    }
    CarryFrom::Commit(record.carry_from.clone())
}

/// The base commit `covered::quiet` diffs against: the prior's head on a finished round, or the
/// resolved carry-check base on an incomplete round (empty when `carry_from` is uncheckable).
fn covered_base(record: &RoundRecord, since: &str, carry_from: &CarryFrom) -> String {
    if !record.incomplete {
        return record.head.clone();
    }
    match carry_from {
        CarryFrom::Uncheckable => String::new(),
        CarryFrom::FollowRead => since.to_owned(),
        CarryFrom::Commit(c) => c.clone(),
    }
}

/// Builds `chain` on `prior`.
pub(super) fn join(cwd: &Path, chain: &mut Chain, prior: Prior, full_every: u32) {
    let Prior {
        dir,
        record,
        joined,
        asked_from,
    } = prior;
    chain.round = record.round.saturating_add(1);
    // Whether the period reads the whole diff again, and at what depth, is settled with the scope
    // (`super::scope`, realm @nick/craft, node #1057); one an earlier round left owed falls now.
    chain.owed = record.owed;
    if chain::periodic_rescan(chain.round, full_every) || (chain.owed && full_every > 0) {
        chain.period = full_every;
    }
    let since = since(cwd, &record, asked_from.as_deref()).unwrap_or_else(|why| {
        chain.rescan.get_or_insert_with(|| why.into());
        String::new()
    });
    let carry_from = resolve_carry_from(cwd, &record, &since);
    let base = covered_base(&record, &since, &carry_from);
    let mut quiet = quiet_deferrals(cwd, &record.ledger);
    quiet.extend(super::super::covered::quiet(cwd, &base, &record.ledger));
    let edited = record
        .covered
        .as_ref()
        .is_some_and(|c| c.ledger != chain::cover::digest(&record.ledger));
    chain.prior_read = record.read;
    chain.prior_lens_reads = record.lens_reads;
    chain.prior = Some(PriorRun {
        dir: dir.display().to_string(),
        round: record.round,
        head: record.head,
        joined,
        incomplete: record.incomplete,
        since,
        rebased: None,
        carry_from,
        covered: record.covered,
        edited,
    });
    take_ledger(chain, record.ledger, &quiet);
}

/// Moves the round `chain` was just built on over the rebase it was carried over: its commits are
/// read from `rebased.to` on, and stand on the new base, while carry-checks still compare with the
/// head that round read, or an earlier commit it left them, so what the new base changed counts as changed (realm @nick/craft, node
/// #1059).
pub(super) fn over(chain: &mut Chain, rebased: Rebased) {
    let Some(prior) = chain.prior.as_mut() else {
        return;
    };
    prior.since.clone_from(&rebased.to);
    // An earlier commit, still on the history, that an unanswered check was asked of stands: what
    // changed since it takes in what changed since that head.
    if !matches!(prior.carry_from, CarryFrom::Commit(_)) {
        prior.carry_from = CarryFrom::Commit(rebased.from.clone());
    }
    if let Some(covered) = prior.covered.as_mut() {
        covered.merge_base.clone_from(&rebased.onto);
    }
    prior.rebased = Some(rebased);
}

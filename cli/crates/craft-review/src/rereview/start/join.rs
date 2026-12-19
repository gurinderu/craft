//! A run built on the prior round found: its number, whether it re-scans, its findings, and where
//! its lenses start reading (realm @nick/craft, node #982).

use std::path::Path;

use super::{quiet_deferrals, take_ledger};
use crate::chain::{self, Prior, RoundRecord};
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

/// Resolves the carry-check base for `record`: [`CarryFrom::Uncheckable`] whenever an incomplete
/// round recorded a `carry_from` (or non-empty `from`) that is no longer an ancestor of `HEAD`.
fn resolve_carry_from(cwd: &Path, record: &RoundRecord) -> CarryFrom {
    if !record.incomplete {
        return CarryFrom::FollowRead;
    }
    if !record.carry_from.is_empty() {
        return if git::is_ancestor(cwd, &record.carry_from) {
            CarryFrom::Commit(record.carry_from.clone())
        } else {
            CarryFrom::Uncheckable
        };
    }
    if !record.from.is_empty() && !git::is_ancestor(cwd, &record.from) {
        return CarryFrom::Uncheckable;
    }
    CarryFrom::FollowRead
}

/// The base commit `covered::quiet` diffs against: the prior's head on a finished round, or the
/// earliest of `since` and `carry_from` on an incomplete round (empty when `carry_from` is
/// uncheckable or git finds no merge-base).
fn covered_base(cwd: &Path, record: &RoundRecord, since: &str, carry_from: &CarryFrom) -> String {
    if !record.incomplete {
        return record.head.clone();
    }
    match carry_from {
        CarryFrom::Uncheckable => String::new(),
        CarryFrom::FollowRead => since.to_owned(),
        CarryFrom::Commit(c) if since.is_empty() => c.clone(),
        CarryFrom::Commit(c) => git::merge_base(cwd, since, c).unwrap_or_default(),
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
    if chain::periodic_rescan(chain.round, full_every) {
        chain.rescan = Some(format!(
            "every {full_every}th round (fullEvery={full_every}) reviews the whole diff again, so a defect an earlier round missed in code no fix touched is found"
        ));
    }
    let since = since(cwd, &record, asked_from.as_deref()).unwrap_or_else(|why| {
        chain.rescan.get_or_insert_with(|| why.into());
        String::new()
    });
    let carry_from = resolve_carry_from(cwd, &record);
    let base = covered_base(cwd, &record, &since, &carry_from);
    let mut quiet = quiet_deferrals(cwd, &record.ledger);
    quiet.extend(super::super::covered::quiet(cwd, &base, &record.ledger));
    chain.prior_read = record.read;
    chain.prior = Some(PriorRun {
        dir: dir.display().to_string(),
        round: record.round,
        head: record.head,
        joined,
        incomplete: record.incomplete,
        since,
        carry_from,
    });
    take_ledger(chain, record.ledger, &quiet);
}

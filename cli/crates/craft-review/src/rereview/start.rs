//! Where a run joins its branch's chain: the prior round it builds on and what its lenses review.

use std::collections::BTreeSet;
use std::path::Path;

use super::branch::{self, Lookup};
use super::{Chain, Fate, PriorFinding, dropped};
use crate::chain;
use crate::error::Error;
use crate::git::{self, Diff, GitError};
use crate::ledger::LedgerRow;
use crate::memory;
use crate::prompts::ReScope;
use crate::step::StepError;

/// The prior round's rows: tombstones apart, every other row a prior finding with its starting fate.
/// `quiet` names, by their place in `ledger`, the `deferred` rows whose deferral may be carried
/// without an adjudicator ([`quiet_deferrals`]) and the `covered` rows whose cover may be
/// ([`super::covered::quiet`]).
pub(super) fn take_ledger(chain: &mut Chain, ledger: Vec<LedgerRow>, quiet: &BTreeSet<usize>) {
    let carry_checkable = chain
        .prior
        .as_ref()
        .is_none_or(|p| !p.carry_from.is_uncheckable());
    for (i, row) in ledger.into_iter().enumerate() {
        let fate = match row.disposition.as_str() {
            "closed" => {
                chain.tombstones.push(row);
                continue;
            }
            // The unverified tier is taken out first, whatever the row's disposition, as
            // `carryUnverifiedPriors` does: nothing checked it, so there is nothing to adjudicate or
            // carry-check, and it is carried forward unverified.
            _ if row.tier == "unverified" => Fate::Unverified,
            // Only the author's dismissals are carry-checked, as `isSettledPrior` settles them —
            // unless the prior carry-check base was lost, in which case they fail closed and are
            // adjudicated rather than silently retired against a newer head.
            "rejected" | "justified" if carry_checkable => Fate::Carried,
            // A `deferred` row whose deferral is quiet — it names its question, it is not Critical or
            // High, and the code of its question's scope is unchanged since its anchor — is carried as
            // Known and deferred, as the engine's carry-check carries it; whether its question still
            // holds is settled once the memory is recalled (`hold_deferrals`).
            "deferred" if quiet.contains(&i) => Fate::Deferred,
            // A `covered` row whose rule's verdict may be reused ([`super::covered::quiet`]) waits
            // for the recall, with no adjudicator (realm @nick/craft, node #847).
            "covered" if quiet.contains(&i) => Fate::Covered,
            // Everything else is adjudicated and counted by its answer: `open`; a `deferred` row with
            // no deferral, Critical or High, whose code changed since its question's anchor or whose
            // anchor git cannot find (the engine adjudicates it once its carry-check sees the
            // change); a disposition this CLI does not know.
            _ => Fate::Pending,
        };
        chain.priors.push(PriorFinding {
            row,
            fate,
            located: false,
            contradicts: None,
            downgraded_from: None,
        });
    }
}

/// The places in `ledger` of the `deferred` rows that may be carried without an adjudicator: each
/// carries a deferral, it is not Critical or High, and the memory's scope check finds its
/// question's scope — in a row written before the deferral carried one, its file, the whole tree
/// when it names none — unchanged since the deferral's anchor, the working tree
/// included: its commit, else the merge of a pull request it links, else its date, as the memory
/// sets a finding aside by (realm @nick/craft, node #680). One check over all of them.
fn quiet_deferrals(cwd: &Path, ledger: &[LedgerRow]) -> BTreeSet<usize> {
    let mut places = Vec::new();
    let mut rows = Vec::new();
    for (i, row) in ledger.iter().enumerate() {
        let severe = matches!(row.severity.to_lowercase().as_str(), "critical" | "high");
        let Some(d) = row
            .deferral
            .as_ref()
            .filter(|_| row.disposition == "deferred" && !severe)
        else {
            continue;
        };
        let file = if row.file.is_empty() {
            "."
        } else {
            row.file.as_str()
        };
        places.push(i);
        rows.push((d, file));
    }
    let unchanged = memory::unchanged_deferrals(cwd, &rows);
    places
        .into_iter()
        .zip(unchanged)
        .filter_map(|(i, quiet)| quiet.then_some(i))
        .collect()
}

/// How a run asks to join its branch's chain.
#[derive(Debug, Clone, Copy, Default)]
pub struct Asked {
    /// A new chain (`fresh`) — unless a `delta` from a round's head continues that round's.
    pub fresh: bool,
    /// Only the commits since `base` (`delta`).
    pub delta: bool,
    /// A parent engine launched the run, which stays out of the chain.
    pub nested: bool,
}

/// The chain of the run about to start in `cwd`: its key, its round and the prior round it builds
/// on under `runs`, unless `fresh` asks for a new chain or the run is `nested` (a parent engine
/// launched it, so it stays out of the chain). `base` is the branch's own base, `scope` the
/// directory of the change the run reviews (`None`, the whole change); on a detached `HEAD`,
/// `lookup` asks gh for the pull request whose branch keys the chain ([`branch::resolve`]). With
/// the chain comes a note for the report when a given pull request's head went unchecked. A
/// `fresh` delta whose base is a round's head continues the branch's chain from its newest round,
/// and a `fresh` run that starts its own names the open findings of the newest round it leaves
/// behind (realm @nick/craft, node #982); a run, `fresh` or not, whose branch has no round on
/// `HEAD`'s history, or a restart marker whose run could not see one off it, names those of the
/// newest round off it, unless the rewrite only moved that round's commits, when the run builds on it
/// ([`chain::rebase`]), and a run past a marker, a `fresh` delta that joins an older round included,
/// or building on an INCOMPLETE link names again what that record kept named ([`unjudged`],
/// [`dropped::beside`]; node #1059).
///
/// # Errors
/// When `cwd`'s git directory cannot be read, or a given pull request's head is not `HEAD`
/// ([`StepError::PrHead`]).
pub fn begin(
    cwd: &Path,
    runs: &Path,
    asked: Asked,
    full_every: u32,
    base: &str,
    scope: Option<&str>,
    lookup: Lookup<'_>,
) -> Result<(Chain, Option<String>), Error> {
    let Asked {
        fresh,
        delta,
        nested,
    } = asked;
    // A nested run stays out of the chain, so gh is not asked for one.
    let gh = lookup.gh.filter(|_| !nested);
    let mut resolved = branch::resolve(cwd, &Lookup { gh, ..lookup }).map_err(StepError::PrHead)?;
    let mut chain = Chain {
        repo: git::common_dir(cwd)?,
        branch: resolved.name.clone(),
        branch_from: resolved.from.clone(),
        pr: resolved.pr,
        release: resolved.release,
        scope: scope.unwrap_or_default().to_owned(),
        round: 1,
        base: base.to_owned(),
        nested,
        started_at_ms: chain::now_ms(),
        ..Chain::default()
    };
    let key = (
        chain.repo.as_str(),
        chain.branch.as_deref(),
        chain.scope.as_str(),
    );
    let found = if nested {
        Err(chain::Unchained::Nested)
    } else {
        let from = delta.then(|| git::commit_of(cwd, base)).flatten();
        chain::locate(runs, cwd, key, fresh, from.as_deref())
    };
    let named = key.1.map(|branch| chain::Key {
        repo: key.0,
        branch,
        scope: key.2,
    });
    let (found, carried) = match (found, named) {
        (Err(why @ chain::Unchained::OffHistory), Some(key)) => {
            match chain::rebase::carry(runs, cwd, key, (base, delta)) {
                Ok((prior, rebased)) => (Ok(prior), Some(Ok(rebased))),
                Err(refused) => (Err(why), Some(Err(refused))),
            }
        }
        (found, _) => (found, None),
    };
    match found {
        Err(why) => {
            if let Some(key) = named {
                (chain.not_carried, chain.dropped) = unjudged(runs, cwd, key, why);
                if why == chain::Unchained::Restarted {
                    chain.uncarried = chain::rebase::set_aside(runs, key).map(|r| r.to_string());
                }
            }
            let mut reason = branch::unchained(why, &resolved);
            if let Some(Err(refused)) = carried {
                let refused = refused.to_string();
                reason.push_str(&format!(
                    "; the chain was not carried over the rewrite: {refused}"
                ));
                chain.uncarried = Some(refused);
            }
            chain.unchained = Some(reason);
        }
        Ok(prior) => {
            chain.not_carried = named.and_then(|key| dropped::beside(runs, cwd, key, &prior));
            join::join(cwd, &mut chain, prior, full_every);
            if let Some(Ok(rebased)) = carried {
                join::over(&mut chain, rebased);
            }
        }
    }
    Ok((chain, resolved.note.take()))
}

/// What an unchained run of `key` names without judging, and the rows it keeps of it
/// ([`super::dropped::of`]): the open findings of the round on `HEAD`'s history a `fresh` run sets
/// aside, with their rows for a link it leaves INCOMPLETE; or, `fresh` or not, those of a round off
/// it, the names a restart marker kept, or both, with no rows — carrying them is not decided (realm
/// @nick/craft, nodes #982, #1059).
fn unjudged(
    runs: &Path,
    cwd: &Path,
    key: chain::Key<'_>,
    why: chain::Unchained,
) -> (Option<super::NotCarried>, Vec<LedgerRow>) {
    match why {
        chain::Unchained::Fresh | chain::Unchained::OffHistory | chain::Unchained::Restarted => {
            dropped::of(runs, cwd, key)
                .map_or_else(|| (None, Vec::new()), |(named, rows)| (Some(named), rows))
        }
        chain::Unchained::NoBranch | chain::Unchained::NoPriorRound | chain::Unchained::Nested => {
            (None, Vec::new())
        }
    }
}

/// Folds `other` into `acc` via `git::merge_base`, so a fallback base never advances past an
/// earlier commit. Propagates real git errors; returns `Ok(None)` when `acc` and `other` share no
/// common ancestor (`git merge-base` exits with empty stderr).
fn fold_base(cwd: &Path, acc: &str, other: &str) -> Result<Option<String>, GitError> {
    if other.is_empty() || other == acc {
        return Ok(Some(acc.to_owned()));
    }
    if acc.is_empty() {
        return Ok(Some(other.to_owned()));
    }
    match git::merge_base(cwd, acc, other) {
        Ok(mb) => Ok(Some(mb)),
        Err(GitError::Failed { stderr, .. }) if stderr.is_empty() => Ok(None),
        Err(e) => Err(e),
    }
}

/// Folds `prior.read_from()` and any checkable `prior.carry_from()` into `start` for a no-trunk
/// rescan fallback, returning `(fallback, unfolded)` where `unfolded` names any earlier commit
/// that shared no common ancestor with `fallback`.
fn fold_prior_bases(
    cwd: &Path,
    start: &str,
    prior: Option<&super::PriorRun>,
) -> Result<(String, Vec<String>), GitError> {
    let mut fallback = start.to_owned();
    let mut unfolded = Vec::new();
    let Some(prior) = prior else {
        return Ok((fallback, unfolded));
    };
    for candidate in [Some(prior.read_from()), prior.carry_from()]
        .into_iter()
        .flatten()
    {
        match fold_base(cwd, &fallback, candidate)? {
            Some(mb) => fallback = mb,
            None if !unfolded.iter().any(|c| c == candidate) => {
                unfolded.push(candidate.to_owned());
            }
            None => {}
        }
    }
    Ok((fallback, unfolded))
}

/// Reads the whole-branch diff for a re-scan: when the caller passed `--base <commit> --delta`,
/// `branch` only holds that delta range, so the true branch diff is read against origin's default
/// branch; if trunk cannot be resolved, falls back to `ReScope::Fixes` from the earliest of
/// `branch.merge_base`, `prior.read_from()`, and `prior.carry_from()` with a note rather than
/// falsely claiming the whole branch was read or dropping earlier unfinished commits.
fn rescan_diff(
    cwd: &Path,
    chain: &mut Chain,
    branch: Diff,
    delta_base: bool,
    cancel: &crate::cancel::Cancel,
) -> Result<(Diff, ReScope, Option<String>), GitError> {
    if !delta_base {
        return Ok((branch, ReScope::Rescan, None));
    }
    let scope = Some(chain.scope.as_str()).filter(|s| !s.is_empty());
    if let Some((trunk, _)) = git::trunk_point(cwd) {
        let whole = git::warm::read_diff(cwd, Some(&trunk), scope, cancel)?;
        chain.base.clone_from(&whole.base);
        return Ok((whole, ReScope::Rescan, None));
    }
    let why = chain.rescan.take().unwrap_or_default();
    let (fallback, unfolded) = fold_prior_bases(cwd, &branch.merge_base, chain.prior.as_ref())?;
    let diff = if !fallback.is_empty() && fallback != branch.merge_base {
        git::warm::read_diff(cwd, Some(&fallback), scope, cancel)?
    } else {
        branch
    };
    chain.base.clone_from(&diff.base);
    if let Some(prior) = chain.prior.as_mut() {
        if prior.carry_from.is_default() {
            let prev_carry = prior.read_from().to_owned();
            if !prev_carry.is_empty() && prev_carry != diff.merge_base {
                prior.carry_from = super::CarryFrom::Commit(prev_carry);
            }
        }
        prior.since.clone_from(&diff.merge_base);
    }
    let extra = if unfolded.is_empty() {
        String::new()
    } else {
        format!(
            "; earlier base(s) {} share no common ancestor with `{}` and could not be folded",
            unfolded.join(", "),
            diff.base
        )
    };
    let note = format!(
        "a whole-branch re-scan was called for ({why}), but origin has no default branch, so the lenses read from `{}` instead{extra}",
        diff.base
    );
    Ok((diff, ReScope::Fixes, Some(note)))
}

/// What the run's lenses review: the branch's diff on a first review or a re-scan, else the fix
/// commits since the prior round's head — none when nothing changed since it and the branch's rounds
/// covered what the run asks, which the chain then names ([`super::unchanged`]): the run hands out
/// no task and that round's verdict stands. Nothing changed but not all of it covered is a re-scan;
/// under a red gate handed to the run, one of the change it judged, which ends there. Nothing after
/// a rebase the chain was carried over is an empty delta — no lens reads and no verdict is inherited
/// —, or a re-scan when the run asks for a closer reading than the branch's rounds gave
/// ([`super::unchanged::asks_more`]; realm @nick/craft, node #1059).
/// `fullEvery` of 1 reads the whole diff whatever changed; of 2 or more, its period waits for a
/// round with something new, owed from round to round when this one files its number
/// ([`Chain::still_owes`]).
/// When `delta_base` is true (`--delta` with an explicit `--base`), a re-scan reads the true whole
/// branch against origin's default branch rather than the delta range.
///
/// # Errors
/// When the diff from the prior head or trunk cannot be read.
pub fn scope(
    cwd: &Path,
    chain: &mut Chain,
    branch: Diff,
    delta_base: bool,
    cancel: &crate::cancel::Cancel,
) -> Result<(Diff, ReScope, Option<String>), GitError> {
    let Some(prior) = chain.prior.as_ref() else {
        return Ok((branch, ReScope::First, None));
    };
    if chain.rescan.is_some() {
        return rescan_diff(cwd, chain, branch, delta_base, cancel);
    }
    if chain.period == 1 {
        chain.rescan = Some(period_why(1, prior, false));
        return rescan_diff(cwd, chain, branch, delta_base, cancel);
    }
    let scope = Some(chain.scope.as_str()).filter(|s| !s.is_empty());
    let delta = git::read_diff(cwd, Some(prior.read_from()), scope)?;
    if delta.files.is_empty() {
        if let Some(red) = super::unchanged::red_handed(chain, &branch) {
            chain.rescan = Some(red);
            return Ok((branch, ReScope::Rescan, None));
        }
        if prior.rebased.is_some() {
            if let Some(why) = super::unchanged::asks_more(chain, prior) {
                chain.rescan = Some(why);
                return rescan_diff(cwd, chain, branch, delta_base, cancel);
            }
            // The round files its number, so the period's re-read is owed to a later one.
            chain.owed |= chain.period > 0;
            return Ok((delta, ReScope::Fixes, None));
        }
        match super::unchanged::of(cwd, chain, prior, (&branch, delta_base)) {
            Ok(unchanged) => chain.unchanged = Some(unchanged),
            Err(why) => {
                chain.rescan = Some(why);
                return rescan_diff(cwd, chain, branch, delta_base, cancel);
            }
        }
    } else if chain.period > 0 {
        // The heads, not the delta: uncommitted edits, or a start before the prior's head, fill the
        // delta on an unchanged head.
        chain.periodic = delta.head != prior.head;
        let mut why = period_why(chain.period, prior, chain.periodic);
        if chain.owed {
            why.push_str(
                "; it was due on an earlier round, which had nothing but a rebase to read",
            );
        }
        chain.rescan = Some(why);
        return rescan_diff(cwd, chain, branch, delta_base, cancel);
    }
    Ok((delta, ReScope::Fixes, None))
}

/// Why the period (`fullEvery` = `every`) reads the whole diff again after `prior`: `fullEvery: 1`
/// asks it of every round, and a round after an unfinished one, or with `HEAD` not `moved` from
/// `prior`'s head, keeps the depth asked (realm @nick/craft, node #1057).
fn period_why(every: u32, prior: &super::PriorRun, moved: bool) -> String {
    let why = format!(
        "every {every}th round (fullEvery={every}) reviews the whole diff again, so a defect an earlier round missed in code no fix touched is found"
    );
    if every == 1 {
        "fullEvery=1 asks every round to review the whole diff again, at the depth asked".into()
    } else if prior.incomplete {
        format!(
            "{why}; round {} ended INCOMPLETE, so this round reads at the depth asked",
            prior.round
        )
    } else if !moved {
        format!(
            "{why}; HEAD is still round {}'s head, so this round reads at the depth asked",
            prior.round
        )
    } else {
        why
    }
}

mod join;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod unjudged_tests;
